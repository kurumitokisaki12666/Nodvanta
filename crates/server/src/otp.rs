use crate::{consume_bucket, record_audit, vault, AppState, PeerIp};
use argon2::{Argon2, PasswordHash, PasswordVerifier};
use axum::{
    extract::{Extension, State},
    http::StatusCode as Code,
    Json,
};
use sqlx::{Sqlite, Transaction};
use totp_rs::{Algorithm, Secret, TOTP};

#[derive(serde::Deserialize)]
pub struct Binding {
    password: String,
    secret: String,
    code: String,
}

fn verify(secret: &str, code: &str) -> Result<i64, Code> {
    if secret.len() != 32 || code.len() != 6 {
        return Err(Code::UNAUTHORIZED);
    }
    let raw = Secret::Encoded(secret.into())
        .to_bytes()
        .map_err(|_| Code::BAD_REQUEST)?;
    let otp = TOTP::new(Algorithm::SHA1, 6, 0, 30, raw).map_err(|_| Code::BAD_REQUEST)?;
    let time = chrono::Utc::now().timestamp();
    if !otp.check(code, time as u64) {
        return Err(Code::UNAUTHORIZED);
    }
    Ok(time / 30)
}
pub async fn enabled(State(s): State<AppState>) -> Result<Json<bool>, Code> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM admin_otp)")
        .fetch_one(&s.db)
        .await
        .map(Json)
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)
}
pub async fn bind(
    State(s): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<Binding>,
) -> Result<Code, Code> {
    if !consume_bucket(&s, &format!("otp:{}", peer.0), 5.0, 0.1) {
        return Err(Code::TOO_MANY_REQUESTS);
    }
    let hash: String = sqlx::query_scalar("SELECT password_hash FROM admins WHERE id=1")
        .fetch_one(&s.db)
        .await
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    let parsed = PasswordHash::new(&hash).map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed)
        .map_err(|_| Code::UNAUTHORIZED)?;
    let step = verify(&input.secret, &input.code)?;
    let sealed = vault::encode(&serde_json::Value::String(input.secret))
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    let mut tx =
        s.db.begin()
            .await
            .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    let n=sqlx::query("INSERT OR IGNORE INTO admin_otp(id,secret,last_step) SELECT 1,?,? FROM admins WHERE id=1 AND password_hash=?").bind(sealed).bind(step).bind(hash).execute(&mut *tx).await.map_err(|_|Code::INTERNAL_SERVER_ERROR)?;
    if n.rows_affected() != 1 {
        return Err(Code::CONFLICT);
    }
    sqlx::query("DELETE FROM sessions")
        .execute(&mut *tx)
        .await
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    tx.commit().await.map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    record_audit(
        &s.db,
        "admin",
        "auth.totp_bound",
        "admin",
        &peer.0,
        "sessions revoked",
    )
    .await
    .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    Ok(Code::NO_CONTENT)
}
pub async fn check(tx: &mut Transaction<'_, Sqlite>, code: &str) -> Result<(), Code> {
    let Some(sealed) = sqlx::query_scalar::<_, String>("SELECT secret FROM admin_otp WHERE id=1")
        .fetch_optional(&mut **tx)
        .await
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)?
    else {
        return Ok(());
    };
    let val = vault::decode(&sealed).map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    let step = verify(val.as_str().ok_or(Code::INTERNAL_SERVER_ERROR)?, code)?;
    let n = sqlx::query("UPDATE admin_otp SET last_step=? WHERE id=1 AND last_step<?")
        .bind(step)
        .bind(step)
        .execute(&mut **tx)
        .await
        .map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
    if n.rows_affected() != 1 {
        return Err(Code::UNAUTHORIZED);
    }
    Ok(())
}

#[tokio::test]
async fn binding_revokes_sessions_and_rejects_replay() -> anyhow::Result<()> {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    let password = crate::random_secret(28);
    crate::bootstrap_admin(&db, &password).await?;
    sqlx::query("INSERT INTO sessions(token_hash,csrf_token,created_at,expires_at,id,ip_address,user_agent) VALUES ('a','b',0,1,'id','','')").execute(&db).await?;
    let state = AppState {
        db: db.clone(),
        secure_cookie: true,
        limiter: Default::default(),
    };
    let raw = rand::random::<[u8; 20]>().to_vec();
    let secret = Secret::Raw(raw.clone()).to_encoded().to_string();
    while chrono::Utc::now().timestamp() % 30 >= 26 {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    let code = TOTP::new(Algorithm::SHA1, 6, 0, 30, raw)?.generate_current()?;
    let binding = Binding {
        password,
        secret,
        code: code.clone(),
    };
    assert_eq!(
        bind(
            State(state),
            Extension(PeerIp("local".into())),
            Json(binding)
        )
        .await,
        Ok(Code::NO_CONTENT)
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM sessions")
            .fetch_one(&db)
            .await?,
        0
    );
    let mut tx = db.begin().await?;
    assert_eq!(check(&mut tx, &code).await, Err(Code::UNAUTHORIZED));
    assert_eq!(check(&mut tx, "").await, Err(Code::UNAUTHORIZED));
    Ok(())
}
