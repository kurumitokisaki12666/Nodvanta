pub mod alerts;
pub mod appearance;
pub mod backup;
pub mod diag;
mod locations;
pub mod metrics;
pub mod monitors;
pub mod notify;
mod otp;
pub mod p2;
mod providers;
mod push;
pub mod security;
pub mod status;
pub mod vault;

use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    body::Body,
    extract::{ConnectInfo, DefaultBodyLimit, Extension, Path, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use chrono::{DateTime, Duration, Utc};
use include_dir::{include_dir, Dir};
use nodvanta_common::{valid_node_id, NodeMetadata, NodeSnapshot, Telemetry};
use rand::{distributions::Alphanumeric, rngs::OsRng, Rng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Instant,
};

const SESSION_TTL_SECONDS: i64 = 12 * 60 * 60;
const TOKEN_BUCKET_CAPACITY: f64 = 5.0;
const TOKEN_BUCKET_REFILL_PER_SECOND: f64 = 1.0 / 60.0;
const REQUEST_BUCKET_CAPACITY: f64 = 120.0;
const REQUEST_BUCKET_REFILL_PER_SECOND: f64 = 2.0;
const MAX_RATE_LIMIT_KEYS: usize = 8192;
static WEB_DIST: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../../web/dist");

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub secure_cookie: bool,
    pub limiter: Arc<Mutex<HashMap<String, Bucket>>>,
}

#[derive(Clone)]
pub struct Bucket {
    tokens: f64,
    at: Instant,
}

#[derive(Clone)]
pub struct PeerIp(pub String);

#[derive(Clone)]
pub struct CurrentSession {
    pub id: String,
    pub token_hash: String,
    pub csrf_token: String,
    pub expires_at: i64,
}

#[derive(Deserialize)]
struct LoginRequest {
    #[serde(default)]
    otp: String,
    username: String,
    password: String,
}

#[derive(Serialize, Deserialize)]
struct LoginResponse {
    csrf_token: String,
    expires_at: DateTime<Utc>,
}

#[derive(Serialize, Deserialize)]
pub struct CreatedNode {
    pub id: String,
    pub metadata: NodeMetadata,
    pub token: String,
}

#[derive(Serialize, Deserialize)]
pub struct CreateNode {
    pub id: String,
    pub metadata: NodeMetadata,
}

#[derive(Serialize, Deserialize)]
struct BootstrapStatus {
    initialized: bool,
    server_version: String,
}

pub async fn connect_and_migrate(database_url: &str) -> anyhow::Result<SqlitePool> {
    let db = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    Ok(db)
}

pub async fn bootstrap_admin(db: &SqlitePool, password: &str) -> anyhow::Result<()> {
    if password.len() < 12 || password.len() > 1024 {
        anyhow::bail!("NODVANTA_ADMIN_PASSWORD must be 12..=1024 bytes");
    }
    let existing: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admins")
        .fetch_one(db)
        .await?;
    if existing == 0 {
        let salt = SaltString::generate(&mut OsRng);
        let hash = Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map_err(|error| anyhow::anyhow!(error.to_string()))?
            .to_string();
        sqlx::query(
            "INSERT INTO admins(id, username, password_hash, created_at) VALUES(1, 'admin', ?, ?)",
        )
        .bind(hash)
        .bind(Utc::now().to_rfc3339())
        .execute(db)
        .await?;
    }
    Ok(())
}

pub async fn reset_admin_password(db: &SqlitePool, password: &str) -> anyhow::Result<()> {
    if password.len() < 12 || password.len() > 1024 {
        anyhow::bail!("NODVANTA_ADMIN_PASSWORD must be 12..=1024 bytes");
    }
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|error| anyhow::anyhow!(error.to_string()))?
        .to_string();
    let existing: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admins")
        .fetch_one(db)
        .await?;
    if existing == 0 {
        sqlx::query(
            "INSERT INTO admins(id, username, password_hash, created_at) VALUES(1, 'admin', ?, ?)",
        )
        .bind(hash)
        .bind(Utc::now().to_rfc3339())
        .execute(db)
        .await?;
    } else {
        sqlx::query("UPDATE admins SET password_hash = ? WHERE username = 'admin'")
            .bind(hash)
            .execute(db)
            .await?;
    }
    sqlx::query("DELETE FROM sessions").execute(db).await?;
    let _ = record_audit(
        db,
        "cli",
        "auth.password_reset_cli",
        "admin",
        "local",
        "admin password reset via CLI and all sessions revoked",
    )
    .await;
    Ok(())
}

pub async fn record_audit(
    db: &SqlitePool,
    actor: &str,
    action: &str,
    target: &str,
    ip_address: &str,
    detail: &str,
) -> anyhow::Result<()> {
    let truncate = |s: &str, max: usize| -> String {
        s.chars().filter(|c| !c.is_control()).take(max).collect()
    };
    sqlx::query(
        "INSERT INTO audit_logs(created_at, actor, action, target, ip_address, detail)
         VALUES(?, ?, ?, ?, ?, ?)",
    )
    .bind(Utc::now().to_rfc3339())
    .bind(truncate(actor, 64))
    .bind(truncate(action, 64))
    .bind(truncate(target, 128))
    .bind(truncate(ip_address, 64))
    .bind(truncate(detail, 512))
    .execute(db)
    .await?;
    Ok(())
}

pub fn router(state: AppState) -> Router {
    let public = Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .route("/api/v1/bootstrap", get(bootstrap_status))
        .route("/api/v1/public/themes", get(status::themes))
        .route(
            "/api/v1/public/appearance",
            get(appearance::get_public_appearance),
        )
        .route(
            "/api/v1/public/appearance/background",
            get(appearance::serve_background),
        )
        .route("/api/v1/wallpapers", get(appearance::list_wallpapers))
        .route(
            "/api/v1/wallpapers/local/{filename}",
            get(appearance::serve_local_wallpaper),
        )
        .route("/api/v1/public/status", get(status::get_public_status))
        .route(
            "/api/v1/public/nodes/{id}/sparkline",
            get(status::get_public_node_sparkline),
        )
        .route(
            "/api/v1/public/nodes/{id}/sanwang",
            get(status::get_public_node_sanwang),
        )
        .route(
            "/api/v1/public/nodes/{id}/metrics",
            get(status::public_metrics),
        )
        .route("/api/v1/auth/login", post(login));
    let authenticated = Router::new()
        .route("/api/v1/push/key", get(push::public_key))
        .route(
            "/api/v1/push/subscription",
            post(push::subscribe).delete(push::remove),
        )
        .route("/api/v1/auth/totp", get(otp::enabled).post(otp::bind))
        .route("/api/v1/auth/logout", post(logout))
        .route("/api/v1/auth/me", get(me))
        .route("/api/v1/auth/password", post(security::change_password))
        .route("/api/v1/auth/sessions", get(security::list_sessions))
        .route(
            "/api/v1/auth/sessions/{id}",
            delete(security::revoke_session),
        )
        .route("/api/v1/audit-logs", get(security::list_audit_logs))
        .route("/api/v1/backup/export", get(backup::export_backup))
        .route(
            "/api/v1/backup/import",
            post(backup::import_backup).layer(DefaultBodyLimit::max(2 * 1024 * 1024)),
        )
        .route("/api/v1/nodes", get(list_nodes).post(create_node))
        .route("/api/v1/nodes/batch-delete", post(batch_delete_nodes))
        .route("/api/v1/nodes/{id}", put(update_node).delete(delete_node))
        .route("/api/v1/nodes/{id}/metrics", get(metrics::get_node_metrics))
        .route("/api/v1/nodes/{id}/sanwang", get(metrics::get_node_sanwang))
        .route(
            "/api/v1/nodes/{id}/traffic-calibration",
            put(metrics::upsert_traffic_calibration),
        )
        .route(
            "/api/v1/sanwang/history",
            delete(metrics::clear_sanwang_history),
        )
        .route("/api/v1/nodes/{id}/token/rotate", post(rotate_token))
        .route(
            "/api/v1/alerts/rules",
            get(alerts::list_rules).post(alerts::create_rule),
        )
        .route(
            "/api/v1/alerts/rules/{id}",
            put(alerts::update_rule).delete(alerts::delete_rule),
        )
        .route("/api/v1/alerts/events", get(alerts::list_events))
        .route("/api/v1/alerts/summary", get(alerts::alert_summary))
        .route("/api/v1/alerts/events/{id}/ack", post(alerts::ack_event))
        .route(
            "/api/v1/alerts/events/{id}/silence",
            post(alerts::silence_event),
        )
        .route(
            "/api/v1/notification-channels",
            get(notify::list_channels).post(notify::create_channel),
        )
        .route(
            "/api/v1/notification-channels/{id}",
            put(notify::update_channel).delete(notify::delete_channel),
        )
        .route(
            "/api/v1/notification-channels/{id}/test",
            post(notify::test_channel),
        )
        .route(
            "/api/v1/notification-deliveries",
            get(notify::list_deliveries),
        )
        .route(
            "/api/v1/checks",
            get(monitors::list_checks).post(monitors::create_check),
        )
        .route(
            "/api/v1/checks/{id}",
            put(monitors::update_check).delete(monitors::delete_check),
        )
        .route(
            "/api/v1/checks/{id}/locations",
            get(locations::list).put(locations::assign),
        )
        .route("/api/v1/checks/{id}/run", post(monitors::run_check_now))
        .route("/api/v1/checks/{id}/history", get(monitors::check_history))
        .route(
            "/api/v1/settings",
            get(status::get_settings).put(status::update_settings),
        )
        .route(
            "/api/v1/appearance",
            get(appearance::get_appearance).put(appearance::update_appearance),
        )
        .route(
            "/api/v1/appearance/background",
            post(appearance::upload_background)
                .delete(appearance::clear_background)
                .layer(DefaultBodyLimit::max(appearance::MAX_BG_IMAGE_BYTES)),
        )
        .route(
            "/api/v1/appearance/reset",
            post(appearance::reset_appearance),
        )
        .route(
            "/api/v1/incidents",
            get(status::list_incidents).post(status::create_incident),
        )
        .route(
            "/api/v1/incidents/{id}",
            put(status::update_incident).delete(status::delete_incident),
        )
        .route(
            "/api/v1/api-tokens",
            get(p2::list_api_tokens).post(p2::create_api_token),
        )
        .route("/api/v1/api-tokens/{id}", delete(p2::delete_api_token))
        .route("/api/v1/config/export.yaml", get(p2::export_yaml))
        .route(
            "/api/v1/config/import.yaml",
            post(p2::import_yaml).layer(DefaultBodyLimit::max(2 * 1024 * 1024)),
        )
        .route("/api/v1/tools/route-trace", post(p2::run_route_trace))
        .route("/api/v1/tools/route-traces", get(p2::list_route_traces))
        .route("/api/v1/tools/ip-quality", post(p2::check_ip_quality))
        .route(
            "/api/v1/nodes/{id}/diag/route-trace",
            post(diag::enqueue_route_trace),
        )
        .route(
            "/api/v1/nodes/{id}/diag/ip-unlock",
            post(diag::enqueue_ip_unlock),
        )
        .route("/api/v1/nodes/{id}/unlock", get(diag::get_node_unlock))
        .route("/api/v1/diag/jobs", get(diag::list_diag_jobs))
        .route(
            "/api/v1/fx-rates",
            get(diag::get_fx_rates).put(diag::update_fx_rates),
        )
        .route("/api/v1/tasks", get(p2::list_tasks).post(p2::create_task))
        .route("/api/v1/tasks/{id}/run", post(p2::run_task_now))
        .route("/api/v1/tasks/{id}", delete(p2::delete_task))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_session,
        ));
    let heartbeat_router = Router::new()
        .route(
            "/api/v1/nodes/{id}/probes",
            get(locations::jobs).post(locations::report),
        )
        .route("/api/v1/nodes/{id}/heartbeat", post(heartbeat))
        .route(
            "/api/v1/nodes/{id}/diag-jobs/{job_id}",
            post(diag::submit_agent_diag_result),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_node_token,
        ));
    public
        .merge(authenticated)
        .merge(heartbeat_router)
        .fallback(serve_web)
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            limit_requests,
        ))
        .with_state(state)
}

async fn serve_web(request: Request<Body>) -> Response {
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return StatusCode::NOT_FOUND.into_response();
    }
    let path = request.uri().path();
    if path == "/api" || path.starts_with("/api/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let relative = path.trim_start_matches('/');
    if relative
        .split('/')
        .any(|part| part.starts_with('.') || part.contains('%') || part.contains('\\'))
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let relative = if relative.is_empty() {
        "index.html"
    } else {
        relative
    };
    if relative == "assets" || relative.starts_with("assets/") {
        return match WEB_DIST.get_file(relative) {
            Some(_) => serve_embedded_file(request.method(), relative),
            None => StatusCode::NOT_FOUND.into_response(),
        };
    }
    if WEB_DIST.get_file(relative).is_some() {
        serve_embedded_file(request.method(), relative)
    } else if !relative.contains('.') {
        serve_embedded_file(request.method(), "index.html")
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}

fn serve_embedded_file(method: &Method, relative: &str) -> Response {
    let Some(file) = WEB_DIST.get_file(relative) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let content_type = if file.path() == std::path::Path::new("index.html") {
        "text/html; charset=utf-8".to_owned()
    } else {
        mime_guess::from_path(file.path())
            .first_or_octet_stream()
            .to_string()
    };
    let mut response = if method == Method::HEAD {
        StatusCode::OK.into_response()
    } else {
        file.contents().to_vec().into_response()
    };
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&content_type)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(if relative.starts_with("assets/") {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        }),
    );
    response.headers_mut().insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    response
}

pub async fn serve(state: AppState, addr: SocketAddr) -> anyhow::Result<()> {
    let cleanup_db = state.db.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(15 * 60));
        loop {
            interval.tick().await;
            if let Err(err) = metrics::cleanup_expired_metrics(&cleanup_db, Utc::now()).await {
                tracing::warn!(%err, "failed to clean expired metrics");
            }
        }
    });
    let alert_db = state.db.clone();
    let hb_interval = std::env::var("NODVANTA_HEARTBEAT_INTERVAL_SECONDS")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(alerts::DEFAULT_HEARTBEAT_INTERVAL_SEC)
        .max(5);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(10));
        loop {
            interval.tick().await;
            if let Err(err) = alerts::evaluate_all_alerts(&alert_db, Utc::now(), hb_interval).await
            {
                tracing::warn!(%err, "failed to evaluate alert rules");
            }
            if let Err(err) = notify::retry_failed_deliveries(&alert_db).await {
                tracing::warn!(%err, "failed to retry notification deliveries");
            }
        }
    });
    let monitor_db = state.db.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(15));
        loop {
            interval.tick().await;
            if let Err(err) = locations::evaluate(&monitor_db).await {
                tracing::warn!(%err,"location alerts");
            }
            if let Err(err) = monitors::run_due_checks(&monitor_db).await {
                tracing::warn!(%err, "failed to run service checks");
            }
        }
    });
    let listener = bind_listener(addr).await?;
    axum::serve(
        listener,
        router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

/// Bind a TCP listener, enabling dual-stack (`IPV6_V6ONLY = false`) when binding `[::]:port`
/// so both IPv4 and IPv6 agents can connect on Linux, Windows, and macOS.
async fn bind_listener(addr: SocketAddr) -> anyhow::Result<tokio::net::TcpListener> {
    if let SocketAddr::V6(v6) = addr {
        if v6.ip().is_unspecified() {
            let sock = socket2::Socket::new(
                socket2::Domain::IPV6,
                socket2::Type::STREAM,
                Some(socket2::Protocol::TCP),
            )?;
            sock.set_reuse_address(true)?;
            let _ = sock.set_only_v6(false);
            sock.bind(&addr.into())?;
            sock.listen(1024)?;
            sock.set_nonblocking(true)?;
            let std_listener: std::net::TcpListener = sock.into();
            return Ok(tokio::net::TcpListener::from_std(std_listener)?);
        }
    }
    Ok(tokio::net::TcpListener::bind(addr).await?)
}

async fn bootstrap_status(
    State(state): State<AppState>,
) -> Result<Json<BootstrapStatus>, StatusCode> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admins")
        .fetch_one(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(BootstrapStatus {
        initialized: count > 0,
        server_version: env!("CARGO_PKG_VERSION").to_owned(),
    }))
}

pub(crate) fn random_secret(length: usize) -> String {
    OsRng
        .sample_iter(&Alphanumeric)
        .take(length)
        .map(char::from)
        .collect()
}

pub(crate) fn hash_secret(secret: &str) -> String {
    hex::encode(Sha256::digest(secret.as_bytes()))
}

async fn login(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    headers: HeaderMap,
    Json(input): Json<LoginRequest>,
) -> Result<Response, StatusCode> {
    if !consume_bucket(
        &state,
        &format!("login:{}", peer.0),
        TOKEN_BUCKET_CAPACITY,
        TOKEN_BUCKET_REFILL_PER_SECOND,
    ) {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    if input.username != "admin" || input.password.len() > 1024 {
        let _ = record_audit(
            &state.db,
            "anonymous",
            "auth.login_failed",
            &input.username,
            &peer.0,
            "invalid username or password length",
        )
        .await;
        return Err(StatusCode::UNAUTHORIZED);
    }
    let row =
        sqlx::query_as::<_, (String,)>("SELECT password_hash FROM admins WHERE username = 'admin'")
            .fetch_optional(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let parsed = PasswordHash::new(&row.0).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if Argon2::default()
        .verify_password(input.password.as_bytes(), &parsed)
        .is_err()
    {
        let _ = record_audit(
            &state.db,
            "anonymous",
            "auth.login_failed",
            "admin",
            &peer.0,
            "invalid password",
        )
        .await;
        return Err(StatusCode::UNAUTHORIZED);
    }
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if let Err(code) = otp::check(&mut tx, &input.otp).await {
        drop(tx);
        let _ = record_audit(
            &state.db,
            "anonymous",
            "auth.totp_failed",
            "admin",
            &peer.0,
            "invalid or reused code",
        )
        .await;
        return Err(code);
    }
    let token = random_secret(64);
    let token_hash = hash_secret(&token);
    let session_id = random_secret(24);
    let csrf = random_secret(48);
    let expires = Utc::now() + Duration::seconds(SESSION_TTL_SECONDS);
    let user_agent: String = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect();
    sqlx::query(
        "INSERT INTO sessions(token_hash, csrf_token, created_at, expires_at, id, ip_address, user_agent)
         VALUES(?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&token_hash)
    .bind(&csrf)
    .bind(Utc::now().timestamp())
    .bind(expires.timestamp())
    .bind(&session_id)
    .bind(&peer.0)
    .bind(&user_agent)
.execute(&mut *tx)
.await.map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
    tx.commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = record_audit(
        &state.db,
        "admin",
        "auth.login",
        &session_id,
        &peer.0,
        "login succeeded",
    )
    .await;
    let mut response = Json(LoginResponse {
        csrf_token: csrf,
        expires_at: expires,
    })
    .into_response();
    let secure = if state.secure_cookie { "; Secure" } else { "" };
    let cookie = format!("nodvanta_session={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={SESSION_TTL_SECONDS}{secure}");
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    );
    Ok(response)
}

pub(crate) fn consume_bucket(state: &AppState, key: &str, capacity: f64, refill: f64) -> bool {
    let Ok(mut limiter) = state.limiter.lock() else {
        return false;
    };
    let now = Instant::now();
    if !limiter.contains_key(key) && limiter.len() >= MAX_RATE_LIMIT_KEYS {
        limiter.retain(|_, bucket| now.duration_since(bucket.at).as_secs() < 3600);
        if limiter.len() >= MAX_RATE_LIMIT_KEYS {
            return false;
        }
    }
    let bucket = limiter.entry(key.to_owned()).or_insert(Bucket {
        tokens: capacity,
        at: now,
    });
    bucket.tokens =
        (bucket.tokens + now.duration_since(bucket.at).as_secs_f64() * refill).min(capacity);
    bucket.at = now;
    if bucket.tokens < 1.0 {
        false
    } else {
        bucket.tokens -= 1.0;
        true
    }
}

fn is_trusted_proxy_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private() // 10.0.0.0/8, 172.16.0.0/12 (Docker bridge), 192.168.0.0/16
                || v4.is_link_local()
        }
        std::net::IpAddr::V6(v6) => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

pub fn extract_client_ip(direct_ip: Option<std::net::IpAddr>, headers: &HeaderMap) -> String {
    let Some(peer) = direct_ip else {
        return "in-process-test".to_owned();
    };
    if is_trusted_proxy_ip(peer) {
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first) = xff.split(',').next().map(str::trim) {
                if first.parse::<std::net::IpAddr>().is_ok() {
                    return first.to_owned();
                }
            }
        }
        if let Some(xri) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
            let trimmed = xri.trim();
            if trimmed.parse::<std::net::IpAddr>().is_ok() {
                return trimmed.to_owned();
            }
        }
    }
    peer.to_string()
}

async fn limit_requests(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    let direct_ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip());
    let ip = extract_client_ip(direct_ip, request.headers());
    if !consume_bucket(
        &state,
        &format!("request:{ip}"),
        REQUEST_BUCKET_CAPACITY,
        REQUEST_BUCKET_REFILL_PER_SECOND,
    ) {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let mut request = request;
    request.extensions_mut().insert(PeerIp(ip));
    Ok(next.run(request).await)
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|part| {
            let (key, value) = part.trim().split_once('=')?;
            (key == name).then(|| value.to_owned())
        })
}

async fn session(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(String, CurrentSession), StatusCode> {
    let token = cookie_value(headers, "nodvanta_session").ok_or(StatusCode::UNAUTHORIZED)?;
    let token_hash = hash_secret(&token);
    let row = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT id, csrf_token, expires_at FROM sessions WHERE token_hash = ?",
    )
    .bind(&token_hash)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::UNAUTHORIZED)?;
    if row.2 <= Utc::now().timestamp() {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok((
        token,
        CurrentSession {
            id: row.0,
            token_hash,
            csrf_token: row.1,
            expires_at: row.2,
        },
    ))
}

async fn require_session(
    State(state): State<AppState>,
    mut request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    // Allow read-only API bearer tokens strictly on GET/HEAD to read endpoints
    if let Some(bearer) = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    {
        if bearer.starts_with("ndv_ro_") {
            if request.method() != Method::GET && request.method() != Method::HEAD {
                return Err(StatusCode::FORBIDDEN);
            }
            let path = request.uri().path();
            let allowed_read = path == "/api/v1/nodes"
                || path.starts_with("/api/v1/nodes/")
                || path == "/api/v1/checks"
                || path.starts_with("/api/v1/checks/")
                || path == "/api/v1/alerts/events"
                || path == "/api/v1/alerts/summary";
            if !allowed_read {
                return Err(StatusCode::FORBIDDEN);
            }
            if p2::verify_readonly_bearer_token(&state.db, bearer).await {
                return Ok(next.run(request).await);
            }
            return Err(StatusCode::UNAUTHORIZED);
        }
    }

    let (token, current) = session(&state, request.headers()).await?;
    if request.method() != Method::GET && request.method() != Method::HEAD {
        let supplied = request
            .headers()
            .get("x-csrf-token")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if supplied.is_empty() || supplied != current.csrf_token {
            return Err(StatusCode::FORBIDDEN);
        }
    }
    request.extensions_mut().insert(current);
    let mut response = next.run(request).await;
    response.extensions_mut().insert(token);
    Ok(response)
}

async fn me(
    Extension(current): Extension<CurrentSession>,
) -> Result<Json<LoginResponse>, StatusCode> {
    let expires_at = DateTime::from_timestamp(current.expires_at, 0).unwrap_or_else(Utc::now);
    Ok(Json(LoginResponse {
        csrf_token: current.csrf_token,
        expires_at,
    }))
}

async fn logout(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Extension(current): Extension<CurrentSession>,
) -> Result<Response, StatusCode> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
        .bind(&current.token_hash)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = record_audit(
        &state.db,
        "admin",
        "auth.logout",
        &current.id,
        &peer.0,
        "logged out",
    )
    .await;
    let mut response = StatusCode::NO_CONTENT.into_response();
    let secure = if state.secure_cookie { "; Secure" } else { "" };
    let clear_cookie =
        format!("nodvanta_session=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0{secure}");
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_str(&clear_cookie).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
    );
    Ok(response)
}

async fn create_node(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<CreateNode>,
) -> Result<(StatusCode, Json<CreatedNode>), StatusCode> {
    if !valid_node_id(&input.id) || input.metadata.validate().is_err() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let token = random_secret(64);
    let metadata = serde_json::to_string(&input.metadata).map_err(|_| StatusCode::BAD_REQUEST)?;
    sqlx::query("INSERT INTO nodes(id, metadata, token_hash) VALUES(?, ?, ?)")
        .bind(&input.id)
        .bind(metadata)
        .bind(hash_secret(&token))
        .execute(&state.db)
        .await
        .map_err(|error| {
            if error
                .as_database_error()
                .is_some_and(|e| e.is_unique_violation())
            {
                StatusCode::CONFLICT
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        })?;
    let _ = record_audit(
        &state.db,
        "admin",
        "node.create",
        &input.id,
        &peer.0,
        &input.metadata.name,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(CreatedNode {
            id: input.id,
            metadata: input.metadata,
            token,
        }),
    ))
}

async fn update_node(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<String>,
    Json(metadata): Json<NodeMetadata>,
) -> Result<StatusCode, StatusCode> {
    if !valid_node_id(&id) || metadata.validate().is_err() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let result = sqlx::query("UPDATE nodes SET metadata = ? WHERE id = ?")
        .bind(serde_json::to_string(&metadata).map_err(|_| StatusCode::BAD_REQUEST)?)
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
        "node.update",
        &id,
        &peer.0,
        &metadata.name,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_node(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<String>,
) -> Result<StatusCode, StatusCode> {
    let result = sqlx::query("DELETE FROM nodes WHERE id = ?")
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    let _ = sqlx::query("DELETE FROM node_metrics_raw WHERE node_id = ?")
        .bind(&id)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM node_metrics_rollup WHERE node_id = ?")
        .bind(&id)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM node_traffic_monthly WHERE node_id = ?")
        .bind(&id)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM node_traffic_calibration WHERE node_id = ?")
        .bind(&id)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM node_runtime_state WHERE node_id = ?")
        .bind(&id)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM node_sanwang_raw WHERE node_id = ?")
        .bind(&id)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM node_sanwang_hourly WHERE node_id = ?")
        .bind(&id)
        .execute(&state.db)
        .await;
    let _ = record_audit(
        &state.db,
        "admin",
        "node.delete",
        &id,
        &peer.0,
        "node deleted and token revoked",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct BatchDeleteNodes {
    ids: Vec<String>,
}

async fn batch_delete_nodes(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<BatchDeleteNodes>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    if input.ids.is_empty() || input.ids.len() > 100 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let mut deleted = 0u64;
    for id in &input.ids {
        if !valid_node_id(id) {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        let res = sqlx::query("DELETE FROM nodes WHERE id = ?")
            .bind(id)
            .execute(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        if res.rows_affected() > 0 {
            deleted += 1;
            for sql in [
                "DELETE FROM node_metrics_raw WHERE node_id = ?",
                "DELETE FROM node_metrics_rollup WHERE node_id = ?",
                "DELETE FROM node_traffic_monthly WHERE node_id = ?",
                "DELETE FROM node_traffic_calibration WHERE node_id = ?",
                "DELETE FROM node_runtime_state WHERE node_id = ?",
                "DELETE FROM node_ip_state WHERE node_id = ?",
                "DELETE FROM node_sanwang_raw WHERE node_id = ?",
                "DELETE FROM node_sanwang_hourly WHERE node_id = ?",
            ] {
                let _ = sqlx::query(sql).bind(id).execute(&state.db).await;
            }
        }
    }
    let _ = record_audit(
        &state.db,
        "admin",
        "node.batch_delete",
        &format!("{deleted} nodes"),
        &peer.0,
        "batch deleted nodes and revoked tokens",
    )
    .await;
    Ok(Json(serde_json::json!({ "deleted": deleted })))
}

async fn rotate_token(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let token = random_secret(64);
    let result = sqlx::query(
        "UPDATE nodes SET token_hash = ?, token_generation = token_generation + 1 WHERE id = ?",
    )
    .bind(hash_secret(&token))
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
        "node.token_rotate",
        &id,
        &peer.0,
        "node token rotated",
    )
    .await;
    Ok(Json(serde_json::json!({ "token": token })))
}

async fn list_nodes(State(state): State<AppState>) -> Result<Json<Vec<NodeSnapshot>>, StatusCode> {
    let rows = sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        "SELECT id, metadata, payload, last_seen FROM nodes ORDER BY id",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut parsed_rows = Vec::with_capacity(rows.len());
    let mut meta_pairs = Vec::with_capacity(rows.len());
    for (id, metadata_str, payload, seen) in rows {
        let metadata: NodeMetadata =
            serde_json::from_str(&metadata_str).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        meta_pairs.push((id.clone(), metadata.clone()));
        parsed_rows.push((id, metadata, payload, seen));
    }
    let now = Utc::now();
    let traffic_map = metrics::load_monthly_traffic_map(&state.db, &meta_pairs, now)
        .await
        .unwrap_or_default();
    let status_map = alerts::load_node_statuses(&state.db).await;
    let sw_cities = status::load_sanwang_city_meta_map(&state.db).await;
    let forecast_map = metrics::load_disk_forecast_map(&state.db, now).await;
    let now_ts = now.timestamp();
    let mut nodes = Vec::with_capacity(parsed_rows.len());
    for (id, metadata, payload, seen) in parsed_rows {
        let telemetry = payload
            .map(|value| {
                serde_json::from_str(&value).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
            })
            .transpose()?;
        let last_seen = seen
            .map(|value| {
                DateTime::parse_from_rfc3339(&value)
                    .map(|date| date.with_timezone(&Utc))
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
            })
            .transpose()?;
        let monthly_traffic = traffic_map.get(&id).cloned();
        let status = status_map.get(&id).cloned().unwrap_or_else(|| {
            alerts::evaluate_node_liveness(
                alerts::NodeLiveness::Pending,
                last_seen.map(|d| d.timestamp()),
                now_ts,
                alerts::DEFAULT_HEARTBEAT_INTERVAL_SEC,
            )
            .0
            .as_str()
            .to_owned()
        });
        let sanwang_sparklines =
            status::load_node_sanwang_sparklines_1h(&state.db, &id, now_ts).await;
        let sanwang_rolling_5m = status::load_node_sanwang_rolling_5m(&state.db, &id, now_ts).await;
        let disk_forecast = forecast_map.get(&id).cloned();
        nodes.push(NodeSnapshot {
            id,
            metadata,
            telemetry,
            last_seen,
            monthly_traffic,
            status,
            sanwang_sparklines,
            sanwang_rolling_5m,
            sanwang_cities: sw_cities.clone(),
            disk_forecast,
        });
    }
    Ok(Json(nodes))
}

async fn require_node_token(
    State(state): State<AppState>,
    Path(params): Path<HashMap<String, String>>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    let Some(id) = params.get("id") else {
        return Err(StatusCode::BAD_REQUEST);
    };
    if !valid_node_id(id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let bearer = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT token_hash FROM nodes WHERE id = ?")
            .bind(id)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some((Some(expected),)) = row else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    if !constant_time_eq(expected.as_bytes(), hash_secret(bearer).as_bytes()) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(next.run(request).await)
}

async fn heartbeat(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(data): Json<Telemetry>,
) -> Result<(StatusCode, Json<nodvanta_common::HeartbeatResponse>), StatusCode> {
    if !valid_node_id(&id) || data.validate().is_err() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now();
    let meta_row: Option<(String,)> = sqlx::query_as("SELECT metadata FROM nodes WHERE id = ?")
        .bind(&id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some((meta_json,)) = meta_row else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    let metadata: NodeMetadata = serde_json::from_str(&meta_json).unwrap_or_default();
    let result = sqlx::query("UPDATE nodes SET payload = ?, last_seen = ? WHERE id = ?")
        .bind(serde_json::to_string(&data).map_err(|_| StatusCode::BAD_REQUEST)?)
        .bind(now.to_rfc3339())
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if result.rows_affected() == 0 {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if let Err(err) = metrics::record_telemetry_sample(&state.db, &id, &metadata, &data, now).await
    {
        tracing::warn!(node_id = %id, %err, "failed to record telemetry history");
    }
    if let Some(ref sw) = data.sanwang {
        if let Err(err) = metrics::record_sanwang_sample(&state.db, &id, sw).await {
            tracing::warn!(node_id = %id, %err, "failed to record sanwang history");
        }
    }
    let _ = alerts::mark_node_online_on_heartbeat(&state.db, &id, now).await;
    let _ = alerts::check_and_alert_ip_change(
        &state.db,
        &id,
        &metadata.name,
        data.ipv4.as_deref(),
        data.ipv6.as_deref(),
        now,
    )
    .await;
    let sanwang_targets = status::load_sanwang_targets_config(&state.db).await;
    let diag_jobs = diag::claim_pending_jobs(&state.db, &id).await;
    Ok((
        StatusCode::ACCEPTED,
        Json(nodvanta_common::HeartbeatResponse {
            sanwang_targets,
            diag_jobs,
        }),
    ))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::to_bytes, http::Request};
    use tower::ServiceExt;

    async fn test_app() -> Router {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        bootstrap_admin(&db, "correct-horse-battery-staple")
            .await
            .unwrap();
        router(AppState {
            db,
            secure_cookie: true,
            limiter: Arc::default(),
        })
    }

    #[tokio::test]
    async fn migration_upgrades_legacy_nodes_without_accepting_old_heartbeats() {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE nodes (id TEXT PRIMARY KEY, payload TEXT NOT NULL, last_seen TEXT NOT NULL)")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("INSERT INTO nodes(id, payload, last_seen) VALUES('legacy-node', '{}', '2026-12-20T00:00:00Z')")
            .execute(&db)
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        let row: (Option<String>, Option<String>) =
            sqlx::query_as("SELECT token_hash, payload FROM nodes WHERE id='legacy-node'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert!(row.0.is_none());
        assert_eq!(row.1.as_deref(), Some("{}"));
    }

    fn telemetry() -> Telemetry {
        Telemetry {
            hostname: "test-node".into(),
            os_name: "Linux".into(),
            cpu_percent: 13.0,
            memory_total_bytes: 1000,
            memory_used_bytes: 500,
            disk_total_bytes: 2000,
            disk_used_bytes: 500,
            network_rx_bytes: 1,
            network_tx_bytes: 2,
            uptime_seconds: 12,
            observed_at: Utc::now(),
            cpu_cores: vec![10.0, 16.0],
            load_avg: Some([0.2, 0.3, 0.4]),
            swap_total_bytes: 500,
            swap_used_bytes: 100,
            disks: vec![],
            network_rx_bps: 1024,
            network_tx_bps: 2048,
            disk_read_bps: 512,
            disk_write_bps: 256,
            process_count: 55,
            temperature_celsius: Some(42.0),
            ipv4: Some("198.51.100.2".into()),
            ipv6: None,
            kernel_version: "6.8.0".into(),
            arch: "x86_64".into(),
            agent_version: "0.2.0".into(),
            containers: vec![],
            sanwang: None,
        }
    }

    async fn login(app: Router) -> (Router, String, String) {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"username":"admin","password":"correct-horse-battery-staple"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let cookie = response.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string();
        assert!(response.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .contains("HttpOnly; SameSite=Strict;"));
        let body: LoginResponse =
            serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap()).unwrap();
        (app, cookie, body.csrf_token)
    }

    #[tokio::test]
    async fn bootstrap_and_admin_login_store_argon2_hash() {
        let app = test_app().await;
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/bootstrap")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status: BootstrapStatus =
            serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap()).unwrap();
        assert!(status.initialized);
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        bootstrap_admin(&db, "correct-horse-battery-staple")
            .await
            .unwrap();
        let row: (String,) = sqlx::query_as("SELECT password_hash FROM admins")
            .fetch_one(&db)
            .await
            .unwrap();
        assert!(row.0.starts_with("$argon2id$"));
        let bad = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"username":"admin","password":"wrong"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn node_register_heartbeat_rejects_unauthorized_and_rotates_token() {
        let app = test_app().await;
        let (app, cookie, csrf) = login(app).await;
        let metadata = NodeMetadata {
            name: "Test host".into(),
            ..Default::default()
        };
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&CreateNode {
                            id: "node-1".into(),
                            metadata,
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let created: CreatedNode =
            serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap()).unwrap();
        let no_auth = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/node-1/heartbeat")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&telemetry()).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(no_auth.status(), StatusCode::UNAUTHORIZED);
        let auth = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/node-1/heartbeat")
                    .header(header::AUTHORIZATION, format!("Bearer {}", created.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&telemetry()).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(auth.status(), StatusCode::ACCEPTED);
        let rotation = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/node-1/token/rotate")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rotation.status(), StatusCode::OK);
        let stale = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/node-1/heartbeat")
                    .header(header::AUTHORIZATION, format!("Bearer {}", created.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&telemetry()).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stale.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn registered_node_is_visible_before_first_heartbeat() {
        let app = test_app().await;
        let (app, cookie, csrf) = login(app).await;
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&CreateNode {
                            id: "node-pending".into(),
                            metadata: NodeMetadata {
                                name: "Pending".into(),
                                ..Default::default()
                            },
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let listed = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/nodes")
                    .header(header::COOKIE, cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(listed.status(), StatusCode::OK);
        let nodes: Vec<NodeSnapshot> =
            serde_json::from_slice(&to_bytes(listed.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].metadata.name, "Pending");
        assert!(nodes[0].telemetry.is_none());
    }

    #[tokio::test]
    async fn write_requires_csrf_and_validated_metadata() {
        let app = test_app().await;
        let (app, cookie, csrf) = login(app).await;
        let request = |token: Option<&str>, id: &str| {
            Request::builder()
                .method("POST")
                .uri("/api/v1/nodes")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-csrf-token", token.unwrap_or(""))
                .body(Body::from(
                    serde_json::to_vec(&CreateNode {
                        id: id.into(),
                        metadata: NodeMetadata::default(),
                    })
                    .unwrap(),
                ))
                .unwrap()
        };
        assert_eq!(
            app.clone()
                .oneshot(request(None, "node-2"))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            app.oneshot(request(Some(&csrf), "../bad"))
                .await
                .unwrap()
                .status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }

    #[tokio::test]
    async fn login_limiter_rejects_excess_requests() {
        let app = test_app().await;
        let mut last = StatusCode::OK;
        for _ in 0..6 {
            last = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/v1/auth/login")
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(r#"{"username":"admin","password":"wrong"}"#))
                        .unwrap(),
                )
                .await
                .unwrap()
                .status();
        }
        assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn serves_embedded_dashboard_and_keeps_unknown_api_paths_out_of_spa_fallback() {
        let app = test_app().await;
        let home = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(home.status(), StatusCode::OK);
        assert!(home.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/html"));
        let body = to_bytes(home.into_body(), 16 * 1024).await.unwrap();
        assert!(std::str::from_utf8(&body).unwrap().contains("Nodvanta"));
        let missing = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/not-a-route")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn embedded_routes_reject_missing_assets_and_traversal_and_support_head() {
        let app = test_app().await;
        for path in [
            "/api",
            "/assets/missing.js",
            "/assets/missing",
            "/../Cargo.toml",
            "/%2e%2e/secret",
            "/.env",
        ] {
            let response = app
                .clone()
                .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
        }
        let nested = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/dashboard/nodes")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(nested.status(), StatusCode::OK);
        assert_eq!(nested.headers()[header::CACHE_CONTROL], "no-cache");
        let head = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("HEAD")
                    .uri("/")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(head.status(), StatusCode::OK);
        assert!(to_bytes(head.into_body(), 16 * 1024)
            .await
            .unwrap()
            .is_empty());
        let asset = WEB_DIST
            .get_dir("assets")
            .unwrap()
            .files()
            .find(|file| file.path().extension().is_some_and(|ext| ext == "js"))
            .unwrap();
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/{}",
                        asset.path().to_string_lossy().replace('\\', "/")
                    ))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(response.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .contains("javascript"));
        assert_eq!(response.headers()["x-content-type-options"], "nosniff");
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "public, max-age=31536000, immutable"
        );
        let post = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(post.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn password_change_session_revocation_and_audit_logs_work() {
        let app = test_app().await;
        let (app, cookie1, csrf1) = login(app).await;
        let (app, cookie2, _csrf2) = login(app).await;

        let sessions_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/sessions")
                    .header(header::COOKIE, &cookie1)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sessions_resp.status(), StatusCode::OK);
        let sessions: Vec<security::SessionInfo> = serde_json::from_slice(
            &to_bytes(sessions_resp.into_body(), 16 * 1024)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(sessions.len(), 2);
        let other_session = sessions.iter().find(|s| !s.current).unwrap();

        let revoke_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/v1/auth/sessions/{}", other_session.id))
                    .header(header::COOKIE, &cookie1)
                    .header("x-csrf-token", &csrf1)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(revoke_resp.status(), StatusCode::NO_CONTENT);

        let revoked_me = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/auth/me")
                    .header(header::COOKIE, &cookie2)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(revoked_me.status(), StatusCode::UNAUTHORIZED);

        let bad_pw = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/password")
                    .header(header::COOKIE, &cookie1)
                    .header("x-csrf-token", &csrf1)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"current_password":"wrong-password","new_password":"brand-new-strong-password-2026"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_pw.status(), StatusCode::UNAUTHORIZED);

        let change_pw = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/password")
                    .header(header::COOKIE, &cookie1)
                    .header("x-csrf-token", &csrf1)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"current_password":"correct-horse-battery-staple","new_password":"brand-new-strong-password-2026","revoke_other_sessions":true}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(change_pw.status(), StatusCode::NO_CONTENT);

        let new_login = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"username":"admin","password":"brand-new-strong-password-2026"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(new_login.status(), StatusCode::OK);

        let audits_resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/audit-logs?limit=20")
                    .header(header::COOKIE, &cookie1)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(audits_resp.status(), StatusCode::OK);
        let audits: Vec<security::AuditLogEntry> =
            serde_json::from_slice(&to_bytes(audits_resp.into_body(), 32 * 1024).await.unwrap())
                .unwrap();
        assert!(audits.iter().any(|a| a.action == "auth.password_change"));
        assert!(audits.iter().any(|a| a.action == "auth.session_revoke"));
        assert!(audits.iter().any(|a| a.action == "auth.login"));
    }

    #[tokio::test]
    async fn backup_export_excludes_tokens_and_import_requires_rotation() {
        let app1 = test_app().await;
        let (app1, cookie1, csrf1) = login(app1).await;

        let create_resp = app1
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header(header::COOKIE, &cookie1)
                    .header("x-csrf-token", &csrf1)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&CreateNode {
                            id: "tokyo-01".into(),
                            metadata: NodeMetadata {
                                name: "Tokyo Edge".into(),
                                group_name: "prod".into(),
                                tags: vec!["jp".into(), "edge".into()],
                                region: "JP".into(),
                                provider: "Vultr".into(),
                                price_amount: Some(5.0),
                                currency: "USD".into(),
                                billing_cycle: "monthly".into(),
                                expires_on: Some("2027-01-15".into()),
                                traffic_quota_bytes: Some(1_000_000_000_000),
                                traffic_reset_day: Some(1),
                                notes: "primary".into(),
                                public: true,
                                ..Default::default()
                            },
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_resp.status(), StatusCode::CREATED);
        let created: CreatedNode =
            serde_json::from_slice(&to_bytes(create_resp.into_body(), 4096).await.unwrap())
                .unwrap();

        let export_resp = app1
            .oneshot(
                Request::builder()
                    .uri("/api/v1/backup/export")
                    .header(header::COOKIE, &cookie1)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(export_resp.status(), StatusCode::OK);
        let export_bytes = to_bytes(export_resp.into_body(), 64 * 1024).await.unwrap();
        let export_text = std::str::from_utf8(&export_bytes).unwrap();
        assert!(!export_text.contains(&created.token));
        let bundle: backup::BackupBundle = serde_json::from_slice(&export_bytes).unwrap();
        assert_eq!(bundle.format_version, 1);
        assert_eq!(bundle.nodes.len(), 1);
        assert_eq!(bundle.nodes[0].id, "tokyo-01");

        // Import into a brand new server instance
        let app2 = test_app().await;
        let (app2, cookie2, csrf2) = login(app2).await;
        let import_resp = app2
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/backup/import")
                    .header(header::COOKIE, &cookie2)
                    .header("x-csrf-token", &csrf2)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(export_bytes))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(import_resp.status(), StatusCode::OK);
        let result: backup::ImportResult =
            serde_json::from_slice(&to_bytes(import_resp.into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(result.created_nodes, 1);
        assert_eq!(result.nodes_needing_token_rotation, vec!["tokyo-01"]);

        // Old token must not work on the imported instance
        let stale_hb = app2
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/tokyo-01/heartbeat")
                    .header(header::AUTHORIZATION, format!("Bearer {}", created.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&telemetry()).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stale_hb.status(), StatusCode::UNAUTHORIZED);

        // Rotate token and verify heartbeat now succeeds
        let rot_resp = app2
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/tokyo-01/token/rotate")
                    .header(header::COOKIE, &cookie2)
                    .header("x-csrf-token", &csrf2)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rot_resp.status(), StatusCode::OK);
        let rotated: serde_json::Value =
            serde_json::from_slice(&to_bytes(rot_resp.into_body(), 4096).await.unwrap()).unwrap();
        let new_token = rotated["token"].as_str().unwrap();

        let ok_hb = app2
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/tokyo-01/heartbeat")
                    .header(header::AUTHORIZATION, format!("Bearer {new_token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&telemetry()).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_hb.status(), StatusCode::ACCEPTED);
    }

    #[tokio::test]
    async fn migration_upgrades_0_0_3_database_preserving_data() {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        // Simulate a 0.0.3 database with migrations 0001 and 0002 applied
        sqlx::query(
            "CREATE TABLE _sqlx_migrations (
                version BIGINT PRIMARY KEY,
                description TEXT NOT NULL,
                installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
                success BOOLEAN NOT NULL,
                checksum BLOB NOT NULL,
                execution_time BIGINT NOT NULL
            )",
        )
        .execute(&db)
        .await
        .unwrap();
        let m1 = include_str!("../migrations/0001_initial.sql");
        let m2 = include_str!("../migrations/0002_secure_nodes.sql");
        for stmt in m1.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            sqlx::query(stmt).execute(&db).await.unwrap();
        }
        for stmt in m2.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            sqlx::query(stmt).execute(&db).await.unwrap();
        }
        // Record 0001 and 0002 in _sqlx_migrations by running migrations on a temp DB to get exact checksums
        let ref_db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&ref_db).await.unwrap();
        let rows: Vec<(i64, String, Vec<u8>)> = sqlx::query_as(
            "SELECT version, description, checksum FROM _sqlx_migrations WHERE version IN (1, 2) ORDER BY version",
        )
        .fetch_all(&ref_db)
        .await
        .unwrap();
        for (version, desc, checksum) in rows {
            sqlx::query(
                "INSERT INTO _sqlx_migrations(version, description, success, checksum, execution_time)
                 VALUES(?, ?, 1, ?, 1)",
            )
            .bind(version)
            .bind(desc)
            .bind(checksum)
            .execute(&db)
            .await
            .unwrap();
        }
        // Insert 0.0.3 rows
        sqlx::query(
            "INSERT INTO sessions(token_hash, csrf_token, created_at, expires_at)
             VALUES('0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef', 'csrf-old', 1700000000, 1900000000)",
        )
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO nodes(id, metadata, token_hash, token_generation)
             VALUES('v003-node', '{\"name\":\"Legacy v0.0.3\"}', 'abc', 1)",
        )
        .execute(&db)
        .await
        .unwrap();

        // Run full migrations (upgrades from 0.0.3 -> current)
        sqlx::migrate!("./migrations").run(&db).await.unwrap();

        let (session_id,): (String,) =
            sqlx::query_as("SELECT id FROM sessions WHERE csrf_token = 'csrf-old'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(session_id, "0123456789abcdef01234567");

        let (node_meta,): (String,) =
            sqlx::query_as("SELECT metadata FROM nodes WHERE id = 'v003-node'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert!(node_meta.contains("Legacy v0.0.3"));

        // Verify reset_admin_password works on upgraded DB
        reset_admin_password(&db, "reset-cli-password-2026")
            .await
            .unwrap();
        let remaining_sessions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(remaining_sessions, 0);
    }

    #[tokio::test]
    async fn heartbeat_records_history_rollups_and_monthly_traffic() {
        let app = test_app().await;
        let (app, cookie, csrf) = login(app).await;

        let create_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&CreateNode {
                            id: "hist-01".into(),
                            metadata: NodeMetadata {
                                name: "History Node".into(),
                                traffic_quota_bytes: Some(1_000_000),
                                traffic_reset_day: Some(1),
                                ..Default::default()
                            },
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_resp.status(), StatusCode::CREATED);
        let created: CreatedNode =
            serde_json::from_slice(&to_bytes(create_resp.into_body(), 4096).await.unwrap())
                .unwrap();

        let mut hb1 = telemetry();
        hb1.cpu_percent = 20.0;
        hb1.network_rx_bytes = 10_000;
        hb1.network_tx_bytes = 20_000;
        let mut hb2 = telemetry();
        hb2.cpu_percent = 40.0;
        hb2.network_rx_bytes = 15_000;
        hb2.network_tx_bytes = 30_000;

        for hb in [&hb1, &hb2] {
            let resp = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/v1/nodes/hist-01/heartbeat")
                        .header(header::AUTHORIZATION, format!("Bearer {}", created.token))
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(serde_json::to_vec(hb).unwrap()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::ACCEPTED);
        }

        let raw_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/nodes/hist-01/metrics?range=1h")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(raw_resp.status(), StatusCode::OK);
        let series: metrics::MetricsSeries =
            serde_json::from_slice(&to_bytes(raw_resp.into_body(), 32 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(series.points.len(), 2);

        let rollup_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/nodes/hist-01/metrics?range=24h")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rollup_resp.status(), StatusCode::OK);
        let rollup: metrics::MetricsSeries =
            serde_json::from_slice(&to_bytes(rollup_resp.into_body(), 32 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(rollup.bucket_seconds, 300);
        assert!(!rollup.points.is_empty());
        assert!((rollup.points[0].cpu_percent - 30.0).abs() < 0.1);
        assert!((rollup.points[0].cpu_max - 40.0).abs() < 0.1);

        let list_resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/nodes")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_resp.status(), StatusCode::OK);
        let nodes: Vec<NodeSnapshot> =
            serde_json::from_slice(&to_bytes(list_resp.into_body(), 32 * 1024).await.unwrap())
                .unwrap();
        let traffic = nodes[0].monthly_traffic.as_ref().unwrap();
        assert_eq!(traffic.rx_bytes, 5_000);
        assert_eq!(traffic.tx_bytes, 10_000);
        assert_eq!(traffic.total_bytes, 15_000);
    }

    #[tokio::test]
    async fn offline_and_expiry_alerts_fire_recover_and_deliver_webhook() {
        let received = Arc::new(Mutex::new(Vec::<notify::NotificationMessage>::new()));
        let recv_clone = received.clone();
        let webhook_app = Router::new().route(
            "/hook",
            post(move |Json(msg): Json<notify::NotificationMessage>| {
                let recv = recv_clone.clone();
                async move {
                    recv.lock().unwrap().push(msg);
                    StatusCode::OK
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let hook_addr = listener.local_addr().unwrap();
        let hook_task = tokio::spawn(async move {
            let _ = axum::serve(listener, webhook_app).await;
        });

        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        bootstrap_admin(&db, "correct-horse-battery-staple")
            .await
            .unwrap();
        let app = router(AppState {
            db: db.clone(),
            secure_cookie: true,
            limiter: Arc::default(),
        });
        let (app, cookie, csrf) = login(app).await;

        // Register webhook channel
        let ch_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/notification-channels")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&notify::UpsertChannel {
                            name: "Local Test Webhook".into(),
                            kind: "webhook".into(),
                            config: serde_json::json!({
                                "url": format!("http://{hook_addr}/hook")
                            }),
                            enabled: true,
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ch_resp.status(), StatusCode::CREATED);

        // Create offline rule + expiry rule (3 days)
        for rule in [
            alerts::UpsertAlertRule {
                name: "Node Offline".into(),
                metric: "offline".into(),
                node_id: None,
                threshold: 0.0,
                duration_sec: 0,
                cooldown_sec: 0,
                enabled: true,
            },
            alerts::UpsertAlertRule {
                name: "Expiry 3d".into(),
                metric: "expiry_soon".into(),
                node_id: None,
                threshold: 3.0,
                duration_sec: 0,
                cooldown_sec: 0,
                enabled: true,
            },
        ] {
            let r = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/v1/alerts/rules")
                        .header(header::COOKIE, &cookie)
                        .header("x-csrf-token", &csrf)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(serde_json::to_vec(&rule).unwrap()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(r.status(), StatusCode::CREATED);
        }

        // Create node expiring tomorrow
        let tomorrow = (Utc::now().date_naive() + chrono::Days::new(1))
            .format("%Y-%m-%d")
            .to_string();
        let node_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&CreateNode {
                            id: "alert-vps".into(),
                            metadata: NodeMetadata {
                                name: "Alert VPS".into(),
                                expires_on: Some(tomorrow),
                                ..Default::default()
                            },
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let created: CreatedNode =
            serde_json::from_slice(&to_bytes(node_resp.into_body(), 4096).await.unwrap()).unwrap();

        // Send initial heartbeat
        let hb = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/alert-vps/heartbeat")
                    .header(header::AUTHORIZATION, format!("Bearer {}", created.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&telemetry()).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hb.status(), StatusCode::ACCEPTED);

        // Evaluate 100s later -> node goes offline + expiry_soon fires
        let later = Utc::now() + Duration::seconds(100);
        alerts::evaluate_all_alerts(&db, later, 30).await.unwrap();

        {
            let msgs = received.lock().unwrap();
            assert!(msgs
                .iter()
                .any(|m| m.metric == "offline" && m.status == "firing"));
            assert!(msgs
                .iter()
                .any(|m| m.metric == "expiry_soon" && m.status == "firing"));
        }

        // Send recovery heartbeat and evaluate -> offline resolves and notifies
        let hb2 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/alert-vps/heartbeat")
                    .header(header::AUTHORIZATION, format!("Bearer {}", created.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&telemetry()).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hb2.status(), StatusCode::ACCEPTED);

        alerts::evaluate_all_alerts(&db, Utc::now(), 30)
            .await
            .unwrap();

        {
            let msgs = received.lock().unwrap();
            assert!(msgs
                .iter()
                .any(|m| m.metric == "offline" && m.status == "resolved"));
        }

        // Summary reflects 1 active alert (expiry_soon still firing, offline resolved)
        let sum_resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/alerts/summary")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let sum: alerts::AlertSummary =
            serde_json::from_slice(&to_bytes(sum_resp.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(sum.active_count, 1);

        hook_task.abort();
    }

    #[tokio::test]
    async fn http_check_ssrf_guard_alert_lifecycle_and_public_status_page() {
        let healthy = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let h_clone = healthy.clone();
        let target_app = Router::new().route(
            "/healthz",
            get(move || {
                let h = h_clone.clone();
                async move {
                    if h.load(std::sync::atomic::Ordering::SeqCst) {
                        (StatusCode::OK, "service-alive")
                    } else {
                        (StatusCode::INTERNAL_SERVER_ERROR, "down")
                    }
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target_addr = listener.local_addr().unwrap();
        let target_task = tokio::spawn(async move {
            let _ = axum::serve(listener, target_app).await;
        });

        let app = test_app().await;
        let (app, cookie, csrf) = login(app).await;

        // Create HTTP check targeting loopback
        let chk_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/checks")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&monitors::UpsertServiceCheck {
                            name: "Local API".into(),
                            kind: "http".into(),
                            target: format!("http://{target_addr}/healthz"),
                            interval_sec: 60,
                            timeout_sec: 5,
                            expected_status: Some(200),
                            keyword: "service-alive".into(),
                            ssl_warn_days: 14,
                            public: true,
                            enabled: true,
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(chk_resp.status(), StatusCode::CREATED);
        let chk: monitors::ServiceCheck =
            serde_json::from_slice(&to_bytes(chk_resp.into_body(), 4096).await.unwrap()).unwrap();

        // 1) Default SSRF guard blocks loopback target
        let blocked_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/checks/{}/run", chk.id))
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let blocked: monitors::CheckResultPoint =
            serde_json::from_slice(&to_bytes(blocked_resp.into_body(), 4096).await.unwrap())
                .unwrap();
        assert!(!blocked.ok);
        assert!(blocked.message.contains("SSRF blocked"));

        // 2) Explicitly allow private checks in settings
        let set_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/settings")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"allow_private_checks":"true"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(set_resp.status(), StatusCode::NO_CONTENT);

        // 3) Check passes when healthy
        let ok_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/checks/{}/run", chk.id))
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let ok_res: monitors::CheckResultPoint =
            serde_json::from_slice(&to_bytes(ok_resp.into_body(), 4096).await.unwrap()).unwrap();
        assert!(ok_res.ok);
        assert_eq!(ok_res.status_code, Some(200));

        // 4) Flip target to 500 -> check fails and triggers alert
        healthy.store(false, std::sync::atomic::Ordering::SeqCst);
        let fail_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/checks/{}/run", chk.id))
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let fail_res: monitors::CheckResultPoint =
            serde_json::from_slice(&to_bytes(fail_resp.into_body(), 4096).await.unwrap()).unwrap();
        assert!(!fail_res.ok);
        assert_eq!(fail_res.status_code, Some(500));

        // 5) Recover -> check passes and resolves alert
        healthy.store(true, std::sync::atomic::Ordering::SeqCst);
        let rec_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/checks/{}/run", chk.id))
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let rec_res: monitors::CheckResultPoint =
            serde_json::from_slice(&to_bytes(rec_resp.into_body(), 4096).await.unwrap()).unwrap();
        assert!(rec_res.ok);

        // 6) Public status page shows only public nodes & checks + incidents
        for (id, name, is_pub) in [
            ("pub-node", "Public Tokyo", true),
            ("priv-node", "Secret DB", false),
        ] {
            let r = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/v1/nodes")
                        .header(header::COOKIE, &cookie)
                        .header("x-csrf-token", &csrf)
                        .header(header::CONTENT_TYPE, "application/json")
                        .body(Body::from(
                            serde_json::to_vec(&CreateNode {
                                id: id.into(),
                                metadata: NodeMetadata {
                                    name: name.into(),
                                    public: is_pub,
                                    ..Default::default()
                                },
                            })
                            .unwrap(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(r.status(), StatusCode::CREATED);
        }

        let inc_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/incidents")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"title":"Planned Maintenance","body":"Router upgrade","severity":"info","status":"monitoring"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(inc_resp.status(), StatusCode::CREATED);

        // Unauthenticated GET /api/v1/public/status
        let pub_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pub_resp.status(), StatusCode::OK);
        let pub_status: status::PublicStatusResponse =
            serde_json::from_slice(&to_bytes(pub_resp.into_body(), 32 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(pub_status.nodes.len(), 1);
        assert_eq!(pub_status.nodes[0].id, "pub-node");
        assert_eq!(pub_status.checks.len(), 1);
        assert_eq!(pub_status.incidents.len(), 1);

        // Disable public status page -> 404
        let dis_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/settings")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"public_status_enabled":"false"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dis_resp.status(), StatusCode::NO_CONTENT);

        let hidden_resp = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hidden_resp.status(), StatusCode::NOT_FOUND);

        target_task.abort();
    }

    #[tokio::test]
    async fn readonly_api_token_yaml_config_and_whitelisted_tasks() {
        let app = test_app().await;
        let (app, cookie, csrf) = login(app).await;

        // Create read-only API token
        let tok_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/api-tokens")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"name":"Grafana RO"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tok_resp.status(), StatusCode::CREATED);
        let tok: p2::CreatedApiToken =
            serde_json::from_slice(&to_bytes(tok_resp.into_body(), 4096).await.unwrap()).unwrap();
        assert!(tok.token.starts_with("ndv_ro_"));

        // Read-only token can GET /api/v1/nodes
        let ro_get = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/nodes")
                    .header(header::AUTHORIZATION, format!("Bearer {}", tok.token))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ro_get.status(), StatusCode::OK);

        // Read-only token is FORBIDDEN on POST /api/v1/nodes
        let ro_post = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header(header::AUTHORIZATION, format!("Bearer {}", tok.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"id":"bad","metadata":{}}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ro_post.status(), StatusCode::FORBIDDEN);

        // YAML import + export round-trip
        let yaml_in = "\
version: 1
nodes:
  - id: yaml-vps-01
    metadata:
      name: YAML Node
      region: SG
checks: []
alert_rules: []
";
        let imp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/config/import.yaml")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .body(Body::from(yaml_in))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(imp.status(), StatusCode::OK);

        let exp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/config/export.yaml")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(exp.status(), StatusCode::OK);
        let exp_text =
            String::from_utf8(to_bytes(exp.into_body(), 16 * 1024).await.unwrap().to_vec())
                .unwrap();
        assert!(exp_text.contains("yaml-vps-01"));

        // Whitelisted task succeeds; non-whitelisted preset rejected
        let bad_task = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/tasks")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"name":"Evil","preset":"bash"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_task.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let good_task = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/tasks")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"name":"Self Check","preset":"health_self_check","timeout_sec":10}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(good_task.status(), StatusCode::CREATED);
        let task: p2::ScheduledTask =
            serde_json::from_slice(&to_bytes(good_task.into_body(), 4096).await.unwrap()).unwrap();

        let run_resp = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/tasks/{}/run", task.id))
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(run_resp.status(), StatusCode::OK);
        let run: p2::TaskRunRecord =
            serde_json::from_slice(&to_bytes(run_resp.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(run.status, "ok");
    }

    #[tokio::test]
    async fn public_status_privacy_boundary_toggles_and_sparkline_isolation() {
        let app = test_app().await;
        let (app, cookie, csrf) = login(app).await;

        let create_pub = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&CreateNode {
                            id: "tokyo-pub".into(),
                            metadata: NodeMetadata {
                                name: "Tokyo Public".into(),
                                region: "JP".into(),
                                provider: "CloudProviderX".into(),
                                expires_on: Some("2027-02-01".into()),
                                notes: "TOP_SECRET_NOTE".into(),
                                traffic_quota_bytes: Some(500_000_000),
                                traffic_reset_day: Some(15),
                                public: true,
                                ..Default::default()
                            },
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let pub_created: CreatedNode =
            serde_json::from_slice(&to_bytes(create_pub.into_body(), 4096).await.unwrap()).unwrap();

        let create_priv = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&CreateNode {
                            id: "secret-priv".into(),
                            metadata: NodeMetadata {
                                name: "Private Node".into(),
                                public: false,
                                ..Default::default()
                            },
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_priv.status(), StatusCode::CREATED);

        // Send heartbeat with hostname and IPv4
        let mut t = telemetry();
        t.hostname = "internal-secret-host.local".into();
        t.ipv4 = Some("198.51.100.77".into());
        let hb = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/tokyo-pub/heartbeat")
                    .header(
                        header::AUTHORIZATION,
                        format!("Bearer {}", pub_created.token),
                    )
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&t).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hb.status(), StatusCode::ACCEPTED);

        // Fetch public status and verify privacy boundary + rich fields
        let pub_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pub_resp.status(), StatusCode::OK);
        let pub_bytes = to_bytes(pub_resp.into_body(), 64 * 1024).await.unwrap();
        let pub_text = std::str::from_utf8(&pub_bytes).unwrap();
        assert!(!pub_text.contains("198.51.100.77"));
        assert!(!pub_text.contains("internal-secret-host.local"));
        assert!(!pub_text.contains("TOP_SECRET_NOTE"));
        assert!(!pub_text.contains(&pub_created.token));
        assert!(!pub_text.contains("secret-priv"));

        let parsed: status::PublicStatusResponse = serde_json::from_slice(&pub_bytes).unwrap();
        assert_eq!(parsed.summary.total_nodes, 1);
        assert_eq!(parsed.summary.online_nodes, 1);
        let n = &parsed.nodes[0];
        assert_eq!(n.provider.as_deref(), Some("CloudProviderX"));
        assert_eq!(n.os_name.as_deref(), Some("Linux"));
        assert_eq!(n.expires_on.as_deref(), Some("2027-02-01"));
        assert_eq!(n.uptime_seconds, Some(12));
        assert!(!n.sparkline.is_empty());
        assert_eq!(n.daily.len(), 90);
        assert!(n.daily[..88].iter().all(Option::is_none));
        assert!(n.daily.iter().flatten().any(|value| *value > 0.0));
        assert!(n.mounts.is_empty());
        assert_eq!(n.kernel.as_deref(), Some("6.8.0"));
        for (node, expected) in [
            ("tokyo-pub", StatusCode::OK),
            ("secret-priv", StatusCode::NOT_FOUND),
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(format!("/api/v1/public/nodes/{node}/metrics"))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), expected);
            if expected == StatusCode::OK {
                let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
                let history: metrics::MetricsSeries = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(history.range, "24h");
                assert!(!history.points.is_empty());
            }
        }

        // Public sparkline works for public node, returns 404 for private node
        let sp_pub = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/nodes/tokyo-pub/sparkline")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sp_pub.status(), StatusCode::OK);

        let sp_priv = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/nodes/secret-priv/sparkline")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sp_priv.status(), StatusCode::NOT_FOUND);

        // Toggle off os/provider/expiry privacy switches
        let toggle = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/settings")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"public_show_os":"false","public_show_provider":"false","public_show_expiry":"false"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(toggle.status(), StatusCode::NO_CONTENT);

        let pub_resp2 = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let parsed2: status::PublicStatusResponse =
            serde_json::from_slice(&to_bytes(pub_resp2.into_body(), 64 * 1024).await.unwrap())
                .unwrap();
        let n2 = &parsed2.nodes[0];
        assert!(n2.os_name.is_none());
        assert!(n2.arch.is_none());
        assert!(n2.kernel.is_none());
        assert!(n2.provider.is_none());
        assert!(n2.expires_on.is_none());
        assert!(n2.days_until_expiry.is_none());
    }

    #[tokio::test]
    async fn sanwang_telemetry_rollup_public_api_privacy_and_alert_recovery() {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        bootstrap_admin(&db, "correct-horse-battery-staple")
            .await
            .unwrap();
        let state = AppState {
            db: db.clone(),
            secure_cookie: false,
            limiter: Arc::new(Mutex::new(HashMap::new())),
        };
        let app = router(state.clone()).layer(Extension(PeerIp("127.0.0.1".into())));
        let (app, cookie, csrf) = login(app).await;

        let create = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&CreateNode {
                            id: "sw-node".into(),
                            metadata: NodeMetadata {
                                name: "Tokyo CN2".into(),
                                region: "JP".into(),
                                public: true,
                                ..Default::default()
                            },
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create.status(), StatusCode::CREATED);
        let created: CreatedNode =
            serde_json::from_slice(&to_bytes(create.into_body(), 4096).await.unwrap()).unwrap();

        // Update CT target setting and verify heartbeat returns it
        let set_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/settings")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"sanwang_ct_target":"202.96.209.5:443","disk_warn_percent":"75"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(set_resp.status(), StatusCode::NO_CONTENT);

        let now = Utc::now();
        let mut t1 = telemetry();
        t1.sanwang = Some(nodvanta_common::SanwangTelemetry {
            ct: Some(nodvanta_common::SanwangCarrierStat {
                target: "202.96.209.5:443".into(),
                avg_ms: None,
                min_ms: None,
                max_ms: None,
                loss_percent: 100.0,
                observed_at: now,
            }),
            cu: Some(nodvanta_common::SanwangCarrierStat {
                target: "210.22.70.3:53".into(),
                avg_ms: Some(72.5),
                min_ms: Some(68.0),
                max_ms: Some(79.0),
                loss_percent: 0.0,
                observed_at: now,
            }),
            cm: Some(nodvanta_common::SanwangCarrierStat {
                target: "211.136.112.50:53".into(),
                avg_ms: Some(95.0),
                min_ms: Some(90.0),
                max_ms: Some(102.0),
                loss_percent: 10.0,
                observed_at: now,
            }),
            mode: "icmp".into(),
            available: true,
            error: None,
            ..Default::default()
        });

        let hb1 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/sw-node/heartbeat")
                    .header(header::AUTHORIZATION, format!("Bearer {}", created.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&t1).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hb1.status(), StatusCode::ACCEPTED);
        let hb_body: nodvanta_common::HeartbeatResponse =
            serde_json::from_slice(&to_bytes(hb1.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(hb_body.sanwang_targets.ct, "202.96.209.5:443");

        // Public status should expose sanwang + configured thresholds
        let pub_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pub_resp.status(), StatusCode::OK);
        let pub_data: status::PublicStatusResponse =
            serde_json::from_slice(&to_bytes(pub_resp.into_body(), 64 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(pub_data.thresholds.disk_warn_percent, 75.0);
        let sw = pub_data.nodes[0].sanwang.as_ref().unwrap();
        assert_eq!(sw.ct.as_ref().unwrap().avg_ms, None);
        assert_eq!(sw.ct.as_ref().unwrap().loss_percent, 100.0);
        assert_eq!(sw.cu.as_ref().unwrap().avg_ms, Some(72.5));

        // History endpoint returns recorded points (24h raw and 7d hourly)
        let hist = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/nodes/sw-node/sanwang?range=24h")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hist.status(), StatusCode::OK);
        let series: metrics::SanwangSeries =
            serde_json::from_slice(&to_bytes(hist.into_body(), 64 * 1024).await.unwrap()).unwrap();
        assert_eq!(series.ct.len(), 1);
        assert_eq!(series.cu.len(), 1);
        assert_eq!(series.cm.len(), 1);

        // Create CT loss > 50% rule -> fires on 100% loss, then recovers on 0% loss
        let rule_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/alerts/rules")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"name":"CT Loss High","metric":"sanwang_ct_loss","node_id":"sw-node","threshold":50,"duration_sec":0,"cooldown_sec":0,"enabled":true}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rule_resp.status(), StatusCode::CREATED);

        alerts::evaluate_all_alerts(&state.db, now, 30)
            .await
            .unwrap();
        let firing: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM alert_events WHERE metric = 'sanwang_ct_loss' AND status = 'firing'",
        )
        .fetch_one(&state.db)
        .await
        .unwrap();
        assert_eq!(firing.0, 1);

        // Recover CT to 0% loss
        let mut t2 = t1;
        let now2 = now + chrono::Duration::seconds(65);
        t2.sanwang.as_mut().unwrap().ct = Some(nodvanta_common::SanwangCarrierStat {
            target: "202.96.209.5:443".into(),
            avg_ms: Some(65.0),
            min_ms: Some(60.0),
            max_ms: Some(70.0),
            loss_percent: 0.0,
            observed_at: now2,
        });
        let hb2 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/sw-node/heartbeat")
                    .header(header::AUTHORIZATION, format!("Bearer {}", created.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&t2).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hb2.status(), StatusCode::ACCEPTED);
        alerts::evaluate_all_alerts(&state.db, now2, 30)
            .await
            .unwrap();
        let resolved: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM alert_events WHERE metric = 'sanwang_ct_loss' AND status = 'resolved'",
        )
        .fetch_one(&state.db)
        .await
        .unwrap();
        assert_eq!(resolved.0, 1);

        // Toggle off public_show_sanwang privacy switch
        let hide_sw = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/settings")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"public_show_sanwang":"false"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hide_sw.status(), StatusCode::NO_CONTENT);

        let pub_hidden = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let pub_hidden_data: status::PublicStatusResponse =
            serde_json::from_slice(&to_bytes(pub_hidden.into_body(), 64 * 1024).await.unwrap())
                .unwrap();
        assert!(pub_hidden_data.nodes[0].sanwang.is_none());

        // Clear sanwang history endpoint removes raw + hourly rows
        let clear_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/v1/sanwang/history")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(clear_resp.status(), StatusCode::OK);
        let hist_after = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/nodes/sw-node/sanwang?range=24h")
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let series_after: metrics::SanwangSeries =
            serde_json::from_slice(&to_bytes(hist_after.into_body(), 64 * 1024).await.unwrap())
                .unwrap();
        assert!(series_after.ct.is_empty());
        assert!(series_after.cu.is_empty());
        assert!(series_after.cm.is_empty());

        // Permission-denied (available: false) must NOT trigger loss alert or fake 100% loss
        let mut t_perm = telemetry();
        t_perm.sanwang = Some(nodvanta_common::SanwangTelemetry {
            ct: None,
            cu: None,
            cm: None,
            mode: "icmp".into(),
            available: false,
            error: Some("missing CAP_NET_RAW (permission denied)".into()),
            ..Default::default()
        });
        let hb_perm = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/sw-node/heartbeat")
                    .header(header::AUTHORIZATION, format!("Bearer {}", created.token))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(serde_json::to_vec(&t_perm).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hb_perm.status(), StatusCode::ACCEPTED);
        alerts::evaluate_all_alerts(&state.db, now2 + chrono::Duration::seconds(10), 30)
            .await
            .unwrap();
        let firing_perm: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM alert_events WHERE metric = 'sanwang_ct_loss' AND status = 'firing'",
        )
        .fetch_one(&state.db)
        .await
        .unwrap();
        assert_eq!(firing_perm.0, 0);
    }

    #[test]
    fn extracts_real_client_ip_only_from_trusted_local_or_docker_proxy() {
        let mut hdrs = HeaderMap::new();
        hdrs.insert(
            "x-forwarded-for",
            HeaderValue::from_static("203.0.113.42, 10.0.0.1"),
        );
        // Trusted Docker bridge peer -> uses leftmost XFF IP
        assert_eq!(
            extract_client_ip(Some("172.17.0.1".parse().unwrap()), &hdrs),
            "203.0.113.42"
        );
        // Trusted loopback peer -> uses XFF IP
        assert_eq!(
            extract_client_ip(Some("127.0.0.1".parse().unwrap()), &hdrs),
            "203.0.113.42"
        );
        // Untrusted public peer -> ignores spoofed XFF header
        assert_eq!(
            extract_client_ip(Some("198.51.100.9".parse().unwrap()), &hdrs),
            "198.51.100.9"
        );
    }

    #[tokio::test]
    async fn traffic_calibration_updates_public_status_and_resets_next_period() {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        bootstrap_admin(&db, "correct-horse-battery-staple")
            .await
            .unwrap();
        let state = AppState {
            db: db.clone(),
            secure_cookie: false,
            limiter: Arc::new(Mutex::new(HashMap::new())),
        };
        let app = router(state.clone()).layer(Extension(PeerIp("127.0.0.1".into())));
        let (app, cookie, csrf) = login(app).await;

        let create = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&CreateNode {
                            id: "cal-node".into(),
                            metadata: NodeMetadata {
                                name: "Calibrated VPS".into(),
                                price_amount: Some(30.0),
                                currency: "CNY".into(),
                                billing_cycle: "monthly".into(),
                                expires_on: Some("2027-01-04".into()),
                                traffic_quota_bytes: Some(100 * 1024 * 1024 * 1024),
                                traffic_reset_day: Some(1),
                                public: true,
                                ..Default::default()
                            },
                        })
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create.status(), StatusCode::CREATED);

        // Apply 20 GiB total calibration offset
        let offset_20g: u64 = 20 * 1024 * 1024 * 1024;
        let cal = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/nodes/cal-node/traffic-calibration")
                    .header(header::COOKIE, &cookie)
                    .header("x-csrf-token", &csrf)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(format!(
                        r#"{{"total_offset_bytes":{offset_20g}}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cal.status(), StatusCode::NO_CONTENT);

        // Public status reflects 20 GiB immediately and marks calibration_offset_bytes
        let pub_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let pub_data: status::PublicStatusResponse =
            serde_json::from_slice(&to_bytes(pub_resp.into_body(), 64 * 1024).await.unwrap())
                .unwrap();
        let mt = pub_data.nodes[0].monthly_traffic.as_ref().unwrap();
        assert_eq!(mt.total_bytes, offset_20g);
        assert_eq!(mt.calibration_offset_bytes, offset_20g);

        // Audit log recorded node.traffic_calibration
        let audit_cnt: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM audit_logs WHERE action = 'node.traffic_calibration' AND target = 'cal-node'",
        )
        .fetch_one(&state.db)
        .await
        .unwrap();
        assert_eq!(audit_cnt.0, 1);

        // Next billing period automatically has no calibration
        let next_month = Utc::now() + chrono::Duration::days(35);
        let next_map = metrics::load_monthly_traffic_map(
            &state.db,
            &[(
                "cal-node".into(),
                NodeMetadata {
                    traffic_reset_day: Some(1),
                    ..Default::default()
                },
            )],
            next_month,
        )
        .await
        .unwrap();
        assert!(!next_map.contains_key("cal-node"));
    }

    #[tokio::test]
    async fn ipv6_only_node_sanwang_v6_ip_stack_and_ip_change_alert() {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        bootstrap_admin(&db, "correct-horse-battery-staple")
            .await
            .unwrap();
        let state = AppState {
            db: db.clone(),
            secure_cookie: true,
            limiter: Arc::default(),
        };
        let app = router(state.clone()).layer(Extension(PeerIp("::1".into())));
        let (app, cookie, csrf) = login(app).await;

        // Register a public IPv6-only node
        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"id":"v6-only","metadata":{"name":"IPv6 Only VPS","public":true}}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(created.status(), StatusCode::CREATED);
        let created: CreatedNode =
            serde_json::from_slice(&to_bytes(created.into_body(), 16 * 1024).await.unwrap())
                .unwrap();

        // Create an ip_change alert rule
        let rule_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/alerts/rules")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"name":"IP Change","metric":"ip_change","threshold":0,"duration_sec":0,"cooldown_sec":60,"enabled":true}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rule_resp.status(), StatusCode::CREATED);

        // First heartbeat: IPv6-only + v6 sanwang available, v4 unavailable (no fake 100% loss)
        let now = Utc::now();
        let hb1 = Telemetry {
            hostname: "v6-host".into(),
            os_name: "Debian 12".into(),
            cpu_percent: 5.0,
            memory_total_bytes: 512_000_000,
            memory_used_bytes: 128_000_000,
            disk_total_bytes: 10_000_000_000,
            disk_used_bytes: 2_000_000_000,
            network_rx_bytes: 1000,
            network_tx_bytes: 2000,
            uptime_seconds: 600,
            observed_at: now,
            cpu_cores: vec![5.0],
            load_avg: Some([0.1, 0.1, 0.1]),
            swap_total_bytes: 0,
            swap_used_bytes: 0,
            disks: vec![],
            network_rx_bps: 100,
            network_tx_bps: 200,
            disk_read_bps: 0,
            disk_write_bps: 0,
            process_count: 40,
            temperature_celsius: None,
            ipv4: None,
            ipv6: Some("240e:1f:1::100".into()),
            kernel_version: "6.1.0".into(),
            arch: "x86_64".into(),
            agent_version: "1.0.1".into(),
            containers: vec![],
            sanwang: Some(nodvanta_common::SanwangTelemetry {
                ct: None,
                cu: None,
                cm: None,
                ct_v6: Some(nodvanta_common::SanwangCarrierStat {
                    avg_ms: Some(27.0),
                    min_ms: Some(26.5),
                    max_ms: Some(27.5),
                    loss_percent: 0.0,
                    target: "240e:1f:1::1".into(),
                    observed_at: now,
                }),
                cu_v6: Some(nodvanta_common::SanwangCarrierStat {
                    avg_ms: Some(31.0),
                    min_ms: Some(30.5),
                    max_ms: Some(31.5),
                    loss_percent: 0.0,
                    target: "2408:8663::2".into(),
                    observed_at: now,
                }),
                cm_v6: Some(nodvanta_common::SanwangCarrierStat {
                    avg_ms: Some(37.0),
                    min_ms: Some(36.5),
                    max_ms: Some(37.5),
                    loss_percent: 0.0,
                    target: "2409:8088::a".into(),
                    observed_at: now,
                }),
                mode: "icmp".into(),
                available: false,
                error: Some("no IPv4 connectivity".into()),
                v6_available: true,
                v6_error: None,
            }),
        };
        let r1 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/v6-only/heartbeat")
                    .header("authorization", format!("Bearer {}", created.token))
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&hb1).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r1.status(), StatusCode::ACCEPTED);

        // Public status shows ip_stack="ipv6", v6 sanwang metrics, no v4 fake loss, and NEVER leaks full IPv6
        let pub_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let pub_bytes = to_bytes(pub_resp.into_body(), 64 * 1024).await.unwrap();
        let pub_text = String::from_utf8_lossy(&pub_bytes);
        assert!(
            !pub_text.contains("240e:1f:1::100"),
            "public status must never expose full IPv6 address"
        );
        let pub_data: status::PublicStatusResponse = serde_json::from_slice(&pub_bytes).unwrap();
        assert_eq!(pub_data.nodes[0].ip_stack, "ipv6");
        let sw = pub_data.nodes[0].sanwang.as_ref().unwrap();
        assert!(!sw.available);
        assert!(sw.v6_available);
        assert!(sw.ct.is_none());
        assert_eq!(sw.ct_v6.as_ref().unwrap().avg_ms, Some(27.0));

        // Second heartbeat with changed IPv6 triggers ip_change alert + audit log
        let mut hb2 = hb1.clone();
        hb2.ipv6 = Some("240e:1f:1::200".into());
        hb2.observed_at = now + chrono::Duration::seconds(30);
        let r2 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/v6-only/heartbeat")
                    .header("authorization", format!("Bearer {}", created.token))
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&hb2).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r2.status(), StatusCode::ACCEPTED);

        let audit_cnt: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM audit_logs WHERE action = 'node.ip_change' AND target = 'v6-only'",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(audit_cnt.0, 1);

        let alert_cnt: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM alert_events WHERE metric = 'ip_change' AND message LIKE '%240e:1f:1::200%'",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(alert_cnt.0, 1);
    }

    #[tokio::test]
    async fn appearance_api_enforces_security_and_persistence() {
        let app = test_app().await;

        // Public GET works without auth
        let pub_get = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/appearance")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pub_get.status(), StatusCode::OK);

        // Unauthenticated PUT is rejected
        let unauth_put = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/appearance")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&appearance::AppearanceConfig::default()).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth_put.status(), StatusCode::UNAUTHORIZED);

        let (app, cookie, csrf) = login(app).await;

        // Malicious CSS (@import / url()) rejected with 400
        let bad_css_cfg = appearance::AppearanceConfig {
            custom_css: "@import url('https://evil.example/a.css');".into(),
            ..Default::default()
        };
        let bad_css_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/appearance")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&bad_css_cfg).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_css_resp.status(), StatusCode::BAD_REQUEST);

        // Non-https background URL rejected with 400
        let mut bad_url_cfg = appearance::AppearanceConfig::default();
        bad_url_cfg.background.mode = "url".into();
        bad_url_cfg.background.url = "http://127.0.0.1/secret.png".into();
        let bad_url_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/appearance")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&bad_url_cfg).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_url_resp.status(), StatusCode::BAD_REQUEST);

        // Forged image (SVG script disguised as PNG) rejected with 400
        let forged_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/appearance/background")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("x-filename", "bg.png")
                    .body(Body::from(b"<svg><script>alert(1)</script></svg>".to_vec()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forged_resp.status(), StatusCode::BAD_REQUEST);

        // Path traversal filename rejected with 400
        let mut valid_png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".to_vec();
        valid_png.resize(32, 0);
        let traversal_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/appearance/background")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("x-filename", "../../etc/passwd.png")
                    .body(Body::from(valid_png.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(traversal_resp.status(), StatusCode::BAD_REQUEST);

        // Valid PNG upload succeeds and is served publicly with nosniff + CSP
        let upload_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/appearance/background")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("x-filename", "wallpaper.png")
                    .body(Body::from(valid_png.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upload_resp.status(), StatusCode::OK);
        let up_bytes = to_bytes(upload_resp.into_body(), 64 * 1024).await.unwrap();
        let up_cfg: appearance::AppearanceConfig = serde_json::from_slice(&up_bytes).unwrap();
        assert_eq!(up_cfg.background.mode, "upload");
        assert!(up_cfg.background.upload_id.is_some());

        let serve_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/appearance/background")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(serve_resp.status(), StatusCode::OK);
        assert_eq!(
            serve_resp.headers().get("content-type").unwrap(),
            "image/png"
        );
        assert_eq!(
            serve_resp.headers().get("x-content-type-options").unwrap(),
            "nosniff"
        );

        // Valid custom config saves and persists to public endpoint
        let mut custom = up_cfg;
        custom.preset = "kurumi".into();
        custom.colors.accent = "#e11d48".into();
        custom.layout.density = "compact".into();
        custom.layout.radius_px = 10;
        custom.visibility.show_provider = false;
        custom.visibility.default_expand_nodes = true;
        custom.custom_css = ".node-row { letter-spacing: 0.01em; }".into();
        let put_ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/appearance")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&custom).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(put_ok.status(), StatusCode::OK);

        let pub_after = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/appearance")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let pub_cfg: appearance::AppearanceConfig =
            serde_json::from_slice(&to_bytes(pub_after.into_body(), 64 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(pub_cfg.preset, "kurumi");
        assert_eq!(pub_cfg.colors.accent, "#e11d48");
        assert_eq!(pub_cfg.layout.density, "compact");
        assert!(!pub_cfg.visibility.show_provider);
        assert!(pub_cfg.visibility.default_expand_nodes);

        // Reset restores defaults and deletes uploaded background
        let reset_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/appearance/reset")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reset_resp.status(), StatusCode::OK);
        let bg_gone = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/appearance/background")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bg_gone.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn sanwang_city_bundle_switch_clears_history_and_preserves_empty_v6() {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        bootstrap_admin(&db, "correct-horse-battery-staple")
            .await
            .unwrap();
        let state = AppState {
            db: db.clone(),
            secure_cookie: true,
            limiter: Arc::default(),
        };
        let app = router(state.clone()).layer(Extension(PeerIp("127.0.0.1".into())));

        // Default bundle is Guangzhou with empty CU v6 (not cross-city substituted)
        let def_cfg = status::load_sanwang_targets_config(&db).await;
        assert_eq!(def_cfg.ct, "202.96.128.86");
        assert_eq!(def_cfg.cu, "210.21.4.130");
        assert_eq!(def_cfg.cm, "211.136.192.6");
        assert_eq!(def_cfg.ct_v6, "240e:1f:1::1");
        assert_eq!(def_cfg.cu_v6, "");
        assert_eq!(def_cfg.cm_v6, "2409:8057:5c00:30::6");

        // Seed a stale sample in node_sanwang_raw
        sqlx::query(
            "INSERT INTO node_sanwang_raw(node_id, carrier, ts, avg_ms, min_ms, max_ms, loss_percent)
             VALUES('n1', 'ct', 1700000000, 11.0, 10.0, 12.0, 0.0)",
        )
        .execute(&db)
        .await
        .unwrap();

        let (app, cookie, csrf) = login(app).await;
        // Switch to Shanghai bundle (where ct_v6 is intentionally "")
        let put_sh = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/settings")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "sanwang_city": "shanghai",
                            "sanwang_ct_target": "202.96.209.5",
                            "sanwang_cu_target": "112.65.63.1",
                            "sanwang_cm_target": "211.136.112.50",
                            "sanwang_ct_v6_target": "",
                            "sanwang_cu_v6_target": "2408:8000:9000:20e6::b7",
                            "sanwang_cm_v6_target": "2409:801e:5c03:2000::207"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(put_sh.status(), StatusCode::NO_CONTENT);

        // Verify stale samples were cleared and empty ct_v6 is preserved
        let cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM node_sanwang_raw")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(cnt.0, 0);
        let sh_cfg = status::load_sanwang_targets_config(&db).await;
        assert_eq!(sh_cfg.ct_v6, "");
        assert_eq!(sh_cfg.cu, "112.65.63.1");

        // Public status reports sanwang_city == "shanghai"
        let pub_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/public/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let pub_data: status::PublicStatusResponse =
            serde_json::from_slice(&to_bytes(pub_resp.into_body(), 64 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(pub_data.sanwang_city, "shanghai");
    }

    #[tokio::test]
    async fn node_diag_route_trace_ip_unlock_and_fx_rates_work() {
        let app = test_app().await;
        let (app, cookie, csrf) = login(app).await;

        // Register a node
        let created = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"id":"diag-node","metadata":{"name":"Diag Node","public":true}}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let created: CreatedNode =
            serde_json::from_slice(&to_bytes(created.into_body(), 16 * 1024).await.unwrap())
                .unwrap();

        // Enqueue per-node route trace + IP unlock jobs
        let rt_job: diag::NodeDiagJobView = serde_json::from_slice(
            &to_bytes(
                app.clone()
                    .oneshot(
                        Request::builder()
                            .method("POST")
                            .uri("/api/v1/nodes/diag-node/diag/route-trace")
                            .header("cookie", &cookie)
                            .header("x-csrf-token", &csrf)
                            .header("content-type", "application/json")
                            .body(Body::from(r#"{"target":"202.96.128.86"}"#))
                            .unwrap(),
                    )
                    .await
                    .unwrap()
                    .into_body(),
                16 * 1024,
            )
            .await
            .unwrap(),
        )
        .unwrap();
        let ul_job: diag::NodeDiagJobView = serde_json::from_slice(
            &to_bytes(
                app.clone()
                    .oneshot(
                        Request::builder()
                            .method("POST")
                            .uri("/api/v1/nodes/diag-node/diag/ip-unlock")
                            .header("cookie", &cookie)
                            .header("x-csrf-token", &csrf)
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap()
                    .into_body(),
                16 * 1024,
            )
            .await
            .unwrap(),
        )
        .unwrap();

        // Heartbeat claims both pending diag jobs
        let hb = telemetry();
        let hb_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/nodes/diag-node/heartbeat")
                    .header("authorization", format!("Bearer {}", created.token))
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&hb).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let hb_data: nodvanta_common::HeartbeatResponse =
            serde_json::from_slice(&to_bytes(hb_resp.into_body(), 16 * 1024).await.unwrap())
                .unwrap();
        assert_eq!(hb_data.diag_jobs.len(), 2);

        // Agent submits route trace result with CN2 GIA hop -> server classifies route
        let rt_submit = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/nodes/diag-node/diag-jobs/{}", rt_job.id))
                    .header("authorization", format!("Bearer {}", created.token))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "status": "done",
                            "route": {
                                "target": "202.96.128.86",
                                "tool": "mtr",
                                "hops": [
                                    {"hop": 1, "ip": "10.0.0.1", "rtt_ms": 0.5, "asn": null, "org": "LAN"},
                                    {"hop": 4, "ip": "59.43.187.1", "rtt_ms": 11.2, "asn": "AS4809", "org": "CN2"}
                                ],
                                "tested_at": Utc::now()
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rt_submit.status(), StatusCode::NO_CONTENT);

        // Agent submits IP unlock result
        let ul_submit = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/v1/nodes/diag-node/diag-jobs/{}", ul_job.id))
                    .header("authorization", format!("Bearer {}", created.token))
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "status": "done",
                            "unlock": {
                                "egress_ip": "1.2.3.4",
                                "services": [
                                    {"service": "Netflix", "status": "unlocked", "region": "HK", "detail": "Full catalog"},
                                    {"service": "ChatGPT", "status": "unlocked", "region": "HK", "detail": "Web+API"}
                                ],
                                "tested_at": Utc::now()
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ul_submit.status(), StatusCode::NO_CONTENT);

        // Verify jobs list & unlock latest
        let jobs: Vec<diag::NodeDiagJobView> = serde_json::from_slice(
            &to_bytes(
                app.clone()
                    .oneshot(
                        Request::builder()
                            .uri("/api/v1/diag/jobs?node_id=diag-node")
                            .header("cookie", &cookie)
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap()
                    .into_body(),
                32 * 1024,
            )
            .await
            .unwrap(),
        )
        .unwrap();
        assert_eq!(jobs.len(), 2);
        let rt_done = jobs.iter().find(|j| j.kind == "route_trace").unwrap();
        assert_eq!(rt_done.status, "done");
        assert!(rt_done.result.as_ref().unwrap()["route_type"]
            .as_str()
            .unwrap()
            .contains("CN2 GIA"));

        // Verify server-persisted FX rates
        let fx_put = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/fx-rates")
                    .header("cookie", &cookie)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"USD":7.25,"EUR":7.85}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(fx_put.status(), StatusCode::OK);
        let fx_map: std::collections::BTreeMap<String, f64> =
            serde_json::from_slice(&to_bytes(fx_put.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(fx_map.get("USD"), Some(&7.25));
    }
}
