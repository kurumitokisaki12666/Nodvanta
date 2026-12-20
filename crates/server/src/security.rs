use crate::{record_audit, AppState, CurrentSession, PeerIp};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
    #[serde(default = "default_true")]
    pub revoke_other_sessions: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub ip_address: String,
    pub user_agent: String,
    pub current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: i64,
    pub created_at: String,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub ip_address: String,
    pub detail: String,
}

#[derive(Deserialize)]
pub struct AuditQuery {
    pub limit: Option<i64>,
}

pub async fn change_password(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Extension(current): Extension<CurrentSession>,
    Json(input): Json<ChangePasswordRequest>,
) -> Result<StatusCode, StatusCode> {
    if input.current_password.len() > 1024
        || input.new_password.len() < 12
        || input.new_password.len() > 1024
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }

    let row =
        sqlx::query_as::<_, (String,)>("SELECT password_hash FROM admins WHERE username = 'admin'")
            .fetch_optional(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;

    let parsed = PasswordHash::new(&row.0).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if Argon2::default()
        .verify_password(input.current_password.as_bytes(), &parsed)
        .is_err()
    {
        let _ = record_audit(
            &state.db,
            "admin",
            "auth.password_change_failed",
            "admin",
            &peer.0,
            "invalid current password",
        )
        .await;
        return Err(StatusCode::UNAUTHORIZED);
    }

    let salt = SaltString::generate(&mut OsRng);
    let new_hash = Argon2::default()
        .hash_password(input.new_password.as_bytes(), &salt)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .to_string();

    sqlx::query("UPDATE admins SET password_hash = ? WHERE username = 'admin'")
        .bind(new_hash)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let revoked = if input.revoke_other_sessions {
        sqlx::query("DELETE FROM sessions WHERE token_hash != ?")
            .bind(&current.token_hash)
            .execute(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .rows_affected()
    } else {
        0
    };

    let _ = record_audit(
        &state.db,
        "admin",
        "auth.password_change",
        "admin",
        &peer.0,
        &format!("revoked_other_sessions={revoked}"),
    )
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_sessions(
    State(state): State<AppState>,
    Extension(current): Extension<CurrentSession>,
) -> Result<Json<Vec<SessionInfo>>, StatusCode> {
    let now = Utc::now().timestamp();
    let _ = sqlx::query("DELETE FROM sessions WHERE expires_at <= ?")
        .bind(now)
        .execute(&state.db)
        .await;

    let rows = sqlx::query_as::<_, (String, String, i64, i64, String, String)>(
        "SELECT id, token_hash, created_at, expires_at, ip_address, user_agent
         FROM sessions
         WHERE expires_at > ?
         ORDER BY created_at DESC",
    )
    .bind(now)
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let sessions = rows
        .into_iter()
        .map(
            |(id, token_hash, created_at, expires_at, ip_address, user_agent)| SessionInfo {
                id,
                created_at: DateTime::from_timestamp(created_at, 0).unwrap_or_else(Utc::now),
                expires_at: DateTime::from_timestamp(expires_at, 0).unwrap_or_else(Utc::now),
                ip_address,
                user_agent,
                current: token_hash == current.token_hash,
            },
        )
        .collect();

    Ok(Json(sessions))
}

pub async fn revoke_session(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    if id.is_empty() || id.len() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let result = sqlx::query("DELETE FROM sessions WHERE id = ?")
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    let _ = record_audit(
        &state.db,
        "admin",
        "auth.session_revoke",
        &id,
        &peer.0,
        "revoked by admin",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_audit_logs(
    State(state): State<AppState>,
    Query(query): Query<AuditQuery>,
) -> Result<Json<Vec<AuditLogEntry>>, StatusCode> {
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let rows = sqlx::query_as::<_, (i64, String, String, String, String, String, String)>(
        "SELECT id, created_at, actor, action, target, ip_address, detail
         FROM audit_logs
         ORDER BY id DESC
         LIMIT ?",
    )
    .bind(limit)
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let entries = rows
        .into_iter()
        .map(
            |(id, created_at, actor, action, target, ip_address, detail)| AuditLogEntry {
                id,
                created_at,
                actor,
                action,
                target,
                ip_address,
                detail,
            },
        )
        .collect();

    Ok(Json(entries))
}
