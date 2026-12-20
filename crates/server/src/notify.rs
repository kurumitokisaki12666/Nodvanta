use crate::{record_audit, AppState, PeerIp};
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use base64::Engine;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::time::Duration;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
};

const MAX_RETRY_ATTEMPTS: i64 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationMessage {
    pub event_type: String,
    pub rule_name: String,
    pub metric: String,
    pub target: String,
    pub status: String,
    pub message: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelRecord {
    pub failed: bool,
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub config: serde_json::Value,
    pub enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertChannel {
    pub name: String,
    pub kind: String,
    pub config: serde_json::Value,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliveryRecord {
    pub id: i64,
    pub channel_id: i64,
    pub event_id: Option<i64>,
    pub status: String,
    pub attempts: i64,
    pub last_error: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestChannelResult {
    pub ok: bool,
    pub error: Option<String>,
}

fn validate_channel(input: &UpsertChannel) -> Result<(), &'static str> {
    if input.name.trim().is_empty()
        || input.name.len() > 120
        || input.name.chars().any(char::is_control)
    {
        return Err("name");
    }
    match input.kind.as_str() {
        "telegram" => {
            let token = input
                .config
                .get("bot_token")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let chat_id = input
                .config
                .get("chat_id")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if token.is_empty() || chat_id.is_empty() {
                return Err("telegram_config");
            }
        }
        "webhook" => {
            let url = input
                .config
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let parsed = url::Url::parse(url).map_err(|_| "webhook_url")?;
            if parsed.scheme() != "http" && parsed.scheme() != "https" {
                return Err("webhook_scheme");
            }
        }
        "email" => {
            let host = input
                .config
                .get("smtp_host")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let from = input
                .config
                .get("from")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let to = input
                .config
                .get("to")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if host.is_empty() || from.is_empty() || to.is_empty() {
                return Err("email_config");
            }
        }
        kind if crate::providers::KINDS.contains(&kind)
            && crate::providers::valid(&input.config) => {}
        _ => return Err("kind"),
    }
    Ok(())
}

fn redact_channel_config(kind: &str, mut config: serde_json::Value) -> serde_json::Value {
    if crate::providers::KINDS.contains(&kind) {
        return serde_json::json!({"url":"********","token":"********"});
    }
    if kind == "webhook" {
        config["url"] = serde_json::json!("********");
    }
    let secret_key = match kind {
        "telegram" => Some("bot_token"),
        "email" => Some("password"),
        "webhook" => Some("secret_value"),
        _ => None,
    };
    if let (Some(key), Some(obj)) = (secret_key, config.as_object_mut()) {
        if obj
            .get(key)
            .and_then(|v| v.as_str())
            .is_some_and(|s| !s.is_empty())
        {
            obj.insert(key.into(), serde_json::Value::String("********".into()));
        }
    }
    config
}

pub async fn send_via_channel(
    kind: &str,
    config: &serde_json::Value,
    msg: &NotificationMessage,
) -> Result<(), String> {
    match kind {
        "telegram" => send_telegram(config, msg).await,
        "webhook" => send_webhook(config, msg).await,
        "email" => send_email(config, msg).await,
        kind if crate::providers::KINDS.contains(&kind) => {
            crate::providers::send(kind, config, msg).await
        }
        other => Err(format!("unsupported channel kind: {other}")),
    }
}

async fn send_telegram(
    config: &serde_json::Value,
    msg: &NotificationMessage,
) -> Result<(), String> {
    let token = config
        .get("bot_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing bot_token".to_owned())?;
    let chat_id = config
        .get("chat_id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing chat_id".to_owned())?;
    let base_url = config
        .get("api_base")
        .and_then(|v| v.as_str())
        .unwrap_or("https://api.telegram.org");
    let url = format!(
        "{}/bot{}/sendMessage",
        base_url.trim_end_matches('/'),
        token
    );
    let text = format!(
        "[Nodvanta {}] {}\nTarget: {}\nMetric: {}\n{}",
        msg.status.to_uppercase(),
        msg.rule_name,
        msg.target,
        msg.metric,
        msg.message
    );
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("http client error: {e}"))?;
    let resp = client
        .post(&url)
        .json(&serde_json::json!({
            "chat_id": chat_id,
            "text": text,
        }))
        .send()
        .await
        .map_err(|_| "telegram request failed".to_owned())?;
    if !resp.status().is_success() {
        return Err(format!("telegram HTTP {}", resp.status().as_u16()));
    }
    Ok(())
}

async fn send_webhook(config: &serde_json::Value, msg: &NotificationMessage) -> Result<(), String> {
    let url = config
        .get("url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing webhook url".to_owned())?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("http client error: {e}"))?;
    let mut req = client.post(url).json(msg);
    if let (Some(h), Some(v)) = (
        config.get("secret_header").and_then(|x| x.as_str()),
        config.get("secret_value").and_then(|x| x.as_str()),
    ) {
        if !h.is_empty() && !v.is_empty() {
            req = req.header(h, v);
        }
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("webhook request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("webhook HTTP {}", resp.status().as_u16()));
    }
    Ok(())
}

async fn send_email(config: &serde_json::Value, msg: &NotificationMessage) -> Result<(), String> {
    let host = config
        .get("smtp_host")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing smtp_host".to_owned())?;
    let port = config
        .get("smtp_port")
        .and_then(|v| v.as_u64())
        .unwrap_or(25) as u16;
    let from = config
        .get("from")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing from".to_owned())?;
    let to = config
        .get("to")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing to".to_owned())?;
    let username = config
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let password = config
        .get("password")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let stream = tokio::time::timeout(Duration::from_secs(10), TcpStream::connect((host, port)))
        .await
        .map_err(|_| "smtp connect timeout".to_owned())?
        .map_err(|e| format!("smtp connect failed: {e}"))?;

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    async fn read_reply(
        reader: &mut BufReader<TcpStream>,
        buf: &mut String,
    ) -> Result<u16, String> {
        let mut last_code = 0u16;
        loop {
            buf.clear();
            let n = tokio::time::timeout(Duration::from_secs(10), reader.read_line(buf))
                .await
                .map_err(|_| "smtp read timeout".to_owned())?
                .map_err(|e| format!("smtp read error: {e}"))?;
            if n == 0 {
                return Err("smtp connection closed unexpectedly".to_owned());
            }
            if buf.len() >= 3 {
                last_code = buf[..3].parse().unwrap_or(0);
            }
            if buf.as_bytes().get(3) != Some(&b'-') {
                return Ok(last_code);
            }
        }
    }

    let code = read_reply(&mut reader, &mut line).await?;
    if code != 220 {
        return Err(format!("smtp greeting failed ({code})"));
    }

    reader
        .get_mut()
        .write_all(b"EHLO nodvanta.local\r\n")
        .await
        .map_err(|e| format!("smtp write error: {e}"))?;
    let code = read_reply(&mut reader, &mut line).await?;
    if code != 250 {
        return Err(format!("smtp EHLO failed ({code})"));
    }

    if !username.is_empty() {
        let auth_raw = format!("\0{username}\0{password}");
        let encoded = base64::engine::general_purpose::STANDARD.encode(auth_raw);
        let cmd = format!("AUTH PLAIN {encoded}\r\n");
        reader
            .get_mut()
            .write_all(cmd.as_bytes())
            .await
            .map_err(|e| format!("smtp write error: {e}"))?;
        let code = read_reply(&mut reader, &mut line).await?;
        if code != 235 {
            return Err(format!("smtp AUTH failed ({code})"));
        }
    }

    for (cmd, expected) in [
        (format!("MAIL FROM:<{from}>\r\n"), 250u16),
        (format!("RCPT TO:<{to}>\r\n"), 250u16),
        ("DATA\r\n".to_owned(), 354u16),
    ] {
        reader
            .get_mut()
            .write_all(cmd.as_bytes())
            .await
            .map_err(|e| format!("smtp write error: {e}"))?;
        let code = read_reply(&mut reader, &mut line).await?;
        if code != expected && !(expected == 250 && code == 251) {
            return Err(format!("smtp command failed ({code})"));
        }
    }

    let subject = format!(
        "[Nodvanta {}] {} ({})",
        msg.status.to_uppercase(),
        msg.rule_name,
        msg.target
    );
    let body = format!(
        "From: {from}\r\nTo: {to}\r\nSubject: {subject}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nRule: {}\r\nTarget: {}\r\nMetric: {}\r\nStatus: {}\r\nTime: {}\r\n\r\n{}\r\n.\r\n",
        msg.rule_name, msg.target, msg.metric, msg.status, msg.timestamp, msg.message
    );
    reader
        .get_mut()
        .write_all(body.as_bytes())
        .await
        .map_err(|e| format!("smtp body write error: {e}"))?;
    let code = read_reply(&mut reader, &mut line).await?;
    if code != 250 {
        return Err(format!("smtp DATA rejected ({code})"));
    }

    let _ = reader.get_mut().write_all(b"QUIT\r\n").await;
    Ok(())
}

async fn audited_send(
    db: &SqlitePool,
    id: i64,
    kind: &str,
    config: &serde_json::Value,
    msg: &NotificationMessage,
) -> Result<(), String> {
    let result = send_via_channel(kind, config, msg).await;
    let _ = sqlx::query("UPDATE notification_channels SET failed=? WHERE id=?")
        .bind(result.is_err())
        .bind(id)
        .execute(db)
        .await;
    if result.is_err() {
        let _ = record_audit(
            db,
            "system",
            "notification.failed",
            &id.to_string(),
            "",
            kind,
        )
        .await;
    }
    result.map_err(|_| format!("{kind} delivery failed"))
}

pub async fn dispatch_to_all_enabled_channels(
    db: &SqlitePool,
    event_id: Option<i64>,
    msg: &NotificationMessage,
) -> anyhow::Result<()> {
    let _ = crate::push::deliver(db, msg).await;
    let channels = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, kind, config_json FROM notification_channels WHERE enabled = 1 ORDER BY id",
    )
    .fetch_all(db)
    .await?;

    let payload_json = serde_json::to_string(msg)?;
    let now = Utc::now();
    let now_str = now.to_rfc3339();

    for (channel_id, kind, config_json) in channels {
        let config: serde_json::Value =
            crate::vault::decode(&config_json).unwrap_or(serde_json::Value::Null);
        match audited_send(db, channel_id, &kind, &config, msg).await {
            Ok(()) => {
                sqlx::query(
                    "INSERT INTO notification_deliveries(
                        channel_id, event_id, payload_json, status, attempts, last_error, next_retry_at, created_at, updated_at
                     ) VALUES(?, ?, ?, 'sent', 1, '', NULL, ?, ?)",
                )
                .bind(channel_id)
                .bind(event_id)
                .bind(&payload_json)
                .bind(&now_str)
                .bind(&now_str)
                .execute(db)
                .await?;
            }
            Err(err) => {
                let next_retry = now.timestamp() + 30;
                sqlx::query(
                    "INSERT INTO notification_deliveries(
                        channel_id, event_id, payload_json, status, attempts, last_error, next_retry_at, created_at, updated_at
                     ) VALUES(?, ?, ?, 'retrying', 1, ?, ?, ?, ?)",
                )
                .bind(channel_id)
                .bind(event_id)
                .bind(&payload_json)
                .bind(&err)
                .bind(next_retry)
                .bind(&now_str)
                .bind(&now_str)
                .execute(db)
                .await?;
            }
        }
    }
    Ok(())
}

pub async fn retry_failed_deliveries(db: &SqlitePool) -> anyhow::Result<usize> {
    let now = Utc::now();
    let now_ts = now.timestamp();
    let pending = sqlx::query_as::<_, (i64, i64, String, i64)>(
        "SELECT id, channel_id, payload_json, attempts
         FROM notification_deliveries
         WHERE status = 'retrying' AND next_retry_at <= ?
         ORDER BY id ASC
         LIMIT 20",
    )
    .bind(now_ts)
    .fetch_all(db)
    .await?;

    let mut retried = 0usize;
    for (delivery_id, channel_id, payload_json, attempts) in pending {
        retried += 1;
        let channel: Option<(String, String)> = sqlx::query_as(
            "SELECT kind, config_json FROM notification_channels WHERE id = ? AND enabled = 1",
        )
        .bind(channel_id)
        .fetch_optional(db)
        .await?;

        let Some((kind, config_json)) = channel else {
            let _ = sqlx::query(
                "UPDATE notification_deliveries SET status = 'failed', last_error = 'channel deleted or disabled', next_retry_at = NULL, updated_at = ? WHERE id = ?",
            )
            .bind(now.to_rfc3339())
            .bind(delivery_id)
            .execute(db)
            .await;
            continue;
        };

        let config: serde_json::Value =
            crate::vault::decode(&config_json).unwrap_or(serde_json::Value::Null);
        let msg: NotificationMessage = match serde_json::from_str(&payload_json) {
            Ok(m) => m,
            Err(_) => continue,
        };

        let next_attempts = attempts + 1;
        match audited_send(db, channel_id, &kind, &config, &msg).await {
            Ok(()) => {
                let _ = sqlx::query(
                    "UPDATE notification_deliveries SET status = 'sent', attempts = ?, last_error = '', next_retry_at = NULL, updated_at = ? WHERE id = ?",
                )
                .bind(next_attempts)
                .bind(now.to_rfc3339())
                .bind(delivery_id)
                .execute(db)
                .await;
            }
            Err(err) => {
                let (status, next_retry) = if next_attempts >= MAX_RETRY_ATTEMPTS {
                    ("failed", None)
                } else {
                    ("retrying", Some(now_ts + 60 * next_attempts))
                };
                let _ = sqlx::query(
                    "UPDATE notification_deliveries SET status = ?, attempts = ?, last_error = ?, next_retry_at = ?, updated_at = ? WHERE id = ?",
                )
                .bind(status)
                .bind(next_attempts)
                .bind(err)
                .bind(next_retry)
                .bind(now.to_rfc3339())
                .bind(delivery_id)
                .execute(db)
                .await;
            }
        }
    }
    Ok(retried)
}

pub async fn list_channels(
    State(state): State<AppState>,
) -> Result<Json<Vec<ChannelRecord>>, StatusCode> {
    let rows = sqlx::query_as::<_, (i64, String, String, String, i64, String, String, bool)>(
        "SELECT id, name, kind, config_json, enabled, created_at, updated_at,failed
         FROM notification_channels ORDER BY id ASC",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let list = rows
        .into_iter()
        .map(
            |(id, name, kind, config_json, enabled, created_at, updated_at, failed)| {
                let parsed = crate::vault::decode(&config_json).unwrap_or(serde_json::Value::Null);
                ChannelRecord {
                    failed,
                    id,
                    name,
                    config: redact_channel_config(&kind, parsed),
                    kind,
                    enabled: enabled != 0,
                    created_at,
                    updated_at,
                }
            },
        )
        .collect();
    Ok(Json(list))
}

pub async fn create_channel(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<UpsertChannel>,
) -> Result<(StatusCode, Json<ChannelRecord>), StatusCode> {
    if validate_channel(&input).is_err() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now().to_rfc3339();
    let config_json = crate::vault::encode(&input.config).map_err(|_| StatusCode::BAD_REQUEST)?;
    let res = sqlx::query(
        "INSERT INTO notification_channels(name, kind, config_json, enabled, created_at, updated_at)
         VALUES(?, ?, ?, ?, ?, ?)",
    )
    .bind(&input.name)
    .bind(&input.kind)
    .bind(&config_json)
    .bind(if input.enabled { 1 } else { 0 })
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let id = res.last_insert_rowid();
    let _ = record_audit(
        &state.db,
        "admin",
        "channel.create",
        &id.to_string(),
        &peer.0,
        &format!("{} ({})", input.name, input.kind),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(ChannelRecord {
            failed: false,
            id,
            name: input.name,
            config: redact_channel_config(&input.kind, input.config),
            kind: input.kind,
            enabled: input.enabled,
            created_at: now.clone(),
            updated_at: now,
        }),
    ))
}

pub async fn update_channel(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<i64>,
    Json(mut input): Json<UpsertChannel>,
) -> Result<StatusCode, StatusCode> {
    // Preserve existing secrets if UI submitted masked placeholder "********"
    if let Some((existing_json,)) =
        sqlx::query_as::<_, (String,)>("SELECT config_json FROM notification_channels WHERE id = ?")
            .bind(id)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    {
        if let (Ok(serde_json::Value::Object(old_obj)), Some(new_obj)) = (
            crate::vault::decode(&existing_json),
            input.config.as_object_mut(),
        ) {
            for secret_key in ["bot_token", "password", "secret_value", "url", "token"] {
                if new_obj.get(secret_key).and_then(|v| v.as_str()) == Some("********") {
                    if let Some(old_val) = old_obj.get(secret_key) {
                        new_obj.insert(secret_key.into(), old_val.clone());
                    }
                }
            }
        }
    } else {
        return Err(StatusCode::NOT_FOUND);
    }

    if validate_channel(&input).is_err() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now().to_rfc3339();
    let config_json = crate::vault::encode(&input.config).map_err(|_| StatusCode::BAD_REQUEST)?;
    sqlx::query(
        "UPDATE notification_channels SET name = ?, kind = ?, config_json = ?, enabled = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&input.name)
    .bind(&input.kind)
    .bind(&config_json)
    .bind(if input.enabled { 1 } else { 0 })
    .bind(&now)
    .bind(id)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = record_audit(
        &state.db,
        "admin",
        "channel.update",
        &id.to_string(),
        &peer.0,
        &input.name,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_channel(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let res = sqlx::query("DELETE FROM notification_channels WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    let _ = record_audit(
        &state.db,
        "admin",
        "channel.delete",
        &id.to_string(),
        &peer.0,
        "deleted",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn test_channel(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<TestChannelResult>, StatusCode> {
    let row = sqlx::query_as::<_, (String, String)>(
        "SELECT kind, config_json FROM notification_channels WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    let config: serde_json::Value =
        crate::vault::decode(&row.1).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let msg = NotificationMessage {
        event_type: "test".into(),
        rule_name: "Nodvanta Test Notification".into(),
        metric: "test".into(),
        target: "panel".into(),
        status: "test".into(),
        message: "This is a test notification from Nodvanta.".into(),
        timestamp: Utc::now().to_rfc3339(),
    };

    match audited_send(&state.db, id, &row.0, &config, &msg).await {
        Ok(()) => Ok(Json(TestChannelResult {
            ok: true,
            error: None,
        })),
        Err(err) => Ok(Json(TestChannelResult {
            ok: false,
            error: Some(err),
        })),
    }
}

pub async fn list_deliveries(
    State(state): State<AppState>,
) -> Result<Json<Vec<DeliveryRecord>>, StatusCode> {
    let rows = sqlx::query_as::<_, (i64, i64, Option<i64>, String, i64, String, String)>(
        "SELECT id, channel_id, event_id, status, attempts, last_error, updated_at
         FROM notification_deliveries
         ORDER BY id DESC
         LIMIT 100",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(
        rows.into_iter()
            .map(
                |(id, channel_id, event_id, status, attempts, last_error, updated_at)| {
                    DeliveryRecord {
                        id,
                        channel_id,
                        event_id,
                        status,
                        attempts,
                        last_error,
                        updated_at,
                    }
                },
            )
            .collect(),
    ))
}
