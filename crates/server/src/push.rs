use crate::{notify::NotificationMessage, vault, AppState};
use axum::{extract::State, http::StatusCode, Json};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde_json::Value;
use sqlx::SqlitePool;
use web_push_native::jwt_simple::algorithms::ECDSAP256PublicKeyLike;
use web_push_native::{jwt_simple::algorithms::ES256KeyPair, WebPushBuilder};

fn credentials() -> Option<(ES256KeyPair, String)> {
    let raw = std::env::var("NODVANTA_VAPID_PRIVATE").ok()?;
    let pair = ES256KeyPair::from_bytes(&URL_SAFE_NO_PAD.decode(raw).ok()?).ok()?;
    let contact = std::env::var("NODVANTA_VAPID_CONTACT").ok()?;
    if !contact.starts_with("mailto:") && !contact.starts_with("https://") {
        return None;
    }
    Some((pair, contact))
}
pub async fn public_key() -> Result<Json<String>, StatusCode> {
    let (pair, _) = credentials().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Json(URL_SAFE_NO_PAD.encode(
        pair.public_key().public_key().to_bytes_uncompressed(),
    )))
}
pub async fn subscribe(
    State(state): State<AppState>,
    Json(mut input): Json<Value>,
) -> Result<StatusCode, StatusCode> {
    credentials().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let endpoint = input["endpoint"].as_str().ok_or(StatusCode::BAD_REQUEST)?;
    let url = url::Url::parse(endpoint).map_err(|_| StatusCode::BAD_REQUEST)?;
    let host = url.host_str().unwrap_or_default();
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || !(matches!(
            host,
            "fcm.googleapis.com" | "updates.push.services.mozilla.com" | "web.push.apple.com"
        ) || host.ends_with(".notify.windows.com")
            || host.ends_with(".push.apple.com"))
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let id = crate::hash_secret(endpoint);
    input["expirationTime"] = Value::Null;
    serde_json::from_value::<WebPushBuilder>(input.clone()).map_err(|_| StatusCode::BAD_REQUEST)?;
    let encrypted = vault::encode(&input).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sqlx::query("INSERT OR REPLACE INTO push_subscriptions(id,config) VALUES(?,?)")
        .bind(id)
        .bind(encrypted)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn remove(
    State(state): State<AppState>,
    Json(endpoint): Json<String>,
) -> Result<StatusCode, StatusCode> {
    sqlx::query("DELETE FROM push_subscriptions WHERE id=?")
        .bind(crate::hash_secret(&endpoint))
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn deliver(db: &SqlitePool, msg: &NotificationMessage) -> anyhow::Result<()> {
    let Some((key, contact)) = credentials() else {
        return Ok(());
    };
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let rows = sqlx::query_as::<_, (String, String)>("SELECT id,config FROM push_subscriptions")
        .fetch_all(db)
        .await?;
    for (id, raw) in rows {
        let attempt = async {
            let builder: WebPushBuilder = serde_json::from_value(vault::decode(&raw)?)?;
            let request = builder
                .with_vapid(&key, &contact)
                .build(serde_json::to_vec(msg)?)?;
            let (head, body) = request.into_parts();
            let response = client
                .post(head.uri.to_string())
                .headers(head.headers)
                .body(body)
                .send()
                .await?;
            if matches!(response.status().as_u16(), 404 | 410) {
                sqlx::query("DELETE FROM push_subscriptions WHERE id=?")
                    .bind(&id)
                    .execute(db)
                    .await?;
            }
            response.error_for_status()?;
            Ok::<_, anyhow::Error>(())
        }
        .await;
        if attempt.is_err() {
            crate::record_audit(db, "system", "push.failed", &id, "", "Web Push failed").await?;
        }
    }
    Ok(())
}

#[test]
fn browser_subscription_builds_encrypted_request() -> anyhow::Result<()> {
    let client = ES256KeyPair::generate();
    let public = URL_SAFE_NO_PAD.encode(client.public_key().public_key().to_bytes_uncompressed());
    let auth = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 16]>());
    let data = serde_json::json!({"endpoint":"https://fcm.googleapis.com/example","expirationTime":null,"keys":{"p256dh":public,"auth":auth}});
    let builder: WebPushBuilder = serde_json::from_value(data)?;
    let pair = ES256KeyPair::generate();
    let req = builder
        .with_vapid(&pair, "mailto:admin@example.com")
        .build(b"panel alert".to_vec())?;
    assert!(req.headers().contains_key("authorization"));
    assert_eq!(req.headers()["content-encoding"], "aes128gcm");
    assert!(!req.body().windows(11).any(|v| v == b"panel alert"));
    Ok(())
}
