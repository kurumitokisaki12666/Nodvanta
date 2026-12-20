use crate::{
    alerts::UpsertAlertRule, backup::BackupNode, hash_secret, monitors::UpsertServiceCheck,
    random_secret, record_audit, AppState, PeerIp,
};
use axum::{
    extract::{Extension, Path, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
use nodvanta_common::{valid_node_id, NodeMetadata};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::time::Duration;

// ---------------- Read-only API Tokens ----------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiTokenInfo {
    pub id: i64,
    pub name: String,
    pub scope: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateApiTokenRequest {
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatedApiToken {
    pub id: i64,
    pub name: String,
    pub scope: String,
    pub token: String,
}

pub async fn verify_readonly_bearer_token(db: &SqlitePool, bearer: &str) -> bool {
    let hash = hash_secret(bearer);
    let found: Option<(i64,)> =
        sqlx::query_as("SELECT id FROM api_tokens WHERE token_hash = ? AND scope = 'read'")
            .bind(&hash)
            .fetch_optional(db)
            .await
            .ok()
            .flatten();
    if let Some((id,)) = found {
        let _ = sqlx::query("UPDATE api_tokens SET last_used_at = ? WHERE id = ?")
            .bind(Utc::now().to_rfc3339())
            .bind(id)
            .execute(db)
            .await;
        true
    } else {
        false
    }
}

pub async fn list_api_tokens(
    State(state): State<AppState>,
) -> Result<Json<Vec<ApiTokenInfo>>, StatusCode> {
    let rows = sqlx::query_as::<_, (i64, String, String, String, Option<String>)>(
        "SELECT id, name, scope, created_at, last_used_at FROM api_tokens ORDER BY id DESC",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(
        rows.into_iter()
            .map(|(id, name, scope, created_at, last_used_at)| ApiTokenInfo {
                id,
                name,
                scope,
                created_at,
                last_used_at,
            })
            .collect(),
    ))
}

pub async fn create_api_token(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<CreateApiTokenRequest>,
) -> Result<(StatusCode, Json<CreatedApiToken>), StatusCode> {
    if input.name.trim().is_empty()
        || input.name.len() > 100
        || input.name.chars().any(char::is_control)
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let token = format!("ndv_ro_{}", random_secret(48));
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "INSERT INTO api_tokens(name, token_hash, scope, created_at) VALUES(?, ?, 'read', ?)",
    )
    .bind(&input.name)
    .bind(hash_secret(&token))
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let id = res.last_insert_rowid();
    let _ = record_audit(
        &state.db,
        "admin",
        "api_token.create",
        &id.to_string(),
        &peer.0,
        &input.name,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(CreatedApiToken {
            id,
            name: input.name,
            scope: "read".into(),
            token,
        }),
    ))
}

pub async fn delete_api_token(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let res = sqlx::query("DELETE FROM api_tokens WHERE id = ?")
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
        "api_token.delete",
        &id.to_string(),
        &peer.0,
        "revoked",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------- Config as Code (YAML) ----------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YamlConfigBundle {
    pub version: u32,
    #[serde(default)]
    pub nodes: Vec<BackupNode>,
    #[serde(default)]
    pub checks: Vec<UpsertServiceCheck>,
    #[serde(default)]
    pub alert_rules: Vec<UpsertAlertRule>,
}

pub async fn export_yaml(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
) -> Result<Response, StatusCode> {
    let node_rows =
        sqlx::query_as::<_, (String, String)>("SELECT id, metadata FROM nodes ORDER BY id")
            .fetch_all(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut nodes = Vec::with_capacity(node_rows.len());
    for (id, meta_str) in node_rows {
        let metadata: NodeMetadata =
            serde_json::from_str(&meta_str).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        nodes.push(BackupNode { id, metadata });
    }

    let check_rows = sqlx::query_as::<
        _,
        (
            String,
            String,
            String,
            i64,
            i64,
            Option<i64>,
            String,
            i64,
            i64,
            i64,
        ),
    >(
        "SELECT name, kind, target, interval_sec, timeout_sec, expected_status, keyword, ssl_warn_days, public, enabled
         FROM service_checks ORDER BY id",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let checks: Vec<UpsertServiceCheck> = check_rows
        .into_iter()
        .map(
            |(
                name,
                kind,
                target,
                interval_sec,
                timeout_sec,
                expected_status,
                keyword,
                ssl_warn_days,
                public,
                enabled,
            )| UpsertServiceCheck {
                name,
                kind,
                target,
                interval_sec,
                timeout_sec,
                expected_status,
                keyword,
                ssl_warn_days,
                public: public != 0,
                enabled: enabled != 0,
            },
        )
        .collect();

    let rule_rows = sqlx::query_as::<_, (String, String, Option<String>, f64, i64, i64, i64)>(
        "SELECT name, metric, node_id, threshold, duration_sec, cooldown_sec, enabled
         FROM alert_rules ORDER BY id",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let alert_rules: Vec<UpsertAlertRule> = rule_rows
        .into_iter()
        .map(
            |(name, metric, node_id, threshold, duration_sec, cooldown_sec, enabled)| {
                UpsertAlertRule {
                    name,
                    metric,
                    node_id,
                    threshold,
                    duration_sec,
                    cooldown_sec,
                    enabled: enabled != 0,
                }
            },
        )
        .collect();

    let bundle = YamlConfigBundle {
        version: 1,
        nodes,
        checks,
        alert_rules,
    };
    let yaml = serde_yaml::to_string(&bundle).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let _ = record_audit(
        &state.db,
        "admin",
        "config.export_yaml",
        "yaml",
        &peer.0,
        "exported config-as-code YAML",
    )
    .await;

    let mut resp = yaml.into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/yaml; charset=utf-8"),
    );
    Ok(resp)
}

pub async fn import_yaml(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    body: String,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let bundle: YamlConfigBundle =
        serde_yaml::from_str(&body).map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)?;
    if bundle.version != 1 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    for n in &bundle.nodes {
        if !valid_node_id(&n.id) || n.metadata.validate().is_err() {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
    }

    let now = Utc::now().to_rfc3339();
    let mut tx = state
        .db
        .begin()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    for n in &bundle.nodes {
        let meta = serde_json::to_string(&n.metadata).map_err(|_| StatusCode::BAD_REQUEST)?;
        sqlx::query(
            "INSERT INTO nodes(id, metadata, token_hash) VALUES(?, ?, NULL)
             ON CONFLICT(id) DO UPDATE SET metadata = excluded.metadata",
        )
        .bind(&n.id)
        .bind(&meta)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    for c in &bundle.checks {
        sqlx::query(
            "INSERT INTO service_checks(
                name, kind, target, interval_sec, timeout_sec, expected_status, keyword,
                ssl_warn_days, public, enabled, created_at, updated_at
             ) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&c.name)
        .bind(&c.kind)
        .bind(&c.target)
        .bind(c.interval_sec.clamp(10, 86_400))
        .bind(c.timeout_sec.clamp(1, 60))
        .bind(c.expected_status)
        .bind(&c.keyword)
        .bind(c.ssl_warn_days.max(1))
        .bind(if c.public { 1 } else { 0 })
        .bind(if c.enabled { 1 } else { 0 })
        .bind(&now)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    for r in &bundle.alert_rules {
        sqlx::query(
            "INSERT INTO alert_rules(
                name, metric, node_id, threshold, duration_sec, cooldown_sec, enabled, created_at, updated_at
             ) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&r.name)
        .bind(&r.metric)
        .bind(&r.node_id)
        .bind(r.threshold)
        .bind(r.duration_sec.max(0))
        .bind(r.cooldown_sec.max(0))
        .bind(if r.enabled { 1 } else { 0 })
        .bind(&now)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    tx.commit()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let _ = record_audit(
        &state.db,
        "admin",
        "config.import_yaml",
        "yaml",
        &peer.0,
        &format!(
            "nodes={}, checks={}, rules={}",
            bundle.nodes.len(),
            bundle.checks.len(),
            bundle.alert_rules.len()
        ),
    )
    .await;

    Ok(Json(serde_json::json!({
        "nodes": bundle.nodes.len(),
        "checks": bundle.checks.len(),
        "alert_rules": bundle.alert_rules.len(),
    })))
}

// ---------------- Route Trace (mtr / traceroute) ----------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteTraceRequest {
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteTraceRecord {
    pub id: i64,
    pub target: String,
    pub tool: String,
    pub available: bool,
    pub output: String,
    pub created_at: String,
}

pub fn valid_trace_target(target: &str) -> bool {
    let clean = target.trim().trim_matches(['[', ']']);
    !clean.is_empty()
        && clean.len() <= 128
        && !clean.starts_with('-')
        && clean
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b':')
}

async fn run_route_trace_cmd(target: &str, timeout_sec: u64) -> (bool, String, String) {
    let timeout = Duration::from_secs(timeout_sec.clamp(3, 30));
    let clean = target.trim().trim_matches(['[', ']']);
    let is_v6 = clean.parse::<std::net::Ipv6Addr>().is_ok();
    // Try mtr first, then traceroute (or tracert on Windows), passing -6 for IPv6 targets
    let candidates: &[(&str, &[&str])] = if cfg!(windows) {
        if is_v6 {
            &[("tracert", &["-6", "-d", "-h", "15", "-w", "1000"])]
        } else {
            &[("tracert", &["-d", "-h", "15", "-w", "1000"])]
        }
    } else if is_v6 {
        &[
            ("mtr", &["-6", "-r", "-c", "3", "-n"]),
            (
                "traceroute",
                &["-6", "-n", "-m", "15", "-w", "2", "-q", "1"],
            ),
            ("traceroute6", &["-n", "-m", "15", "-w", "2", "-q", "1"]),
        ]
    } else {
        &[
            ("mtr", &["-r", "-c", "3", "-n"]),
            ("traceroute", &["-n", "-m", "15", "-w", "2", "-q", "1"]),
        ]
    };
    for (bin, args) in candidates {
        let mut cmd = tokio::process::Command::new(bin);
        cmd.args(*args).arg(clean);
        match tokio::time::timeout(timeout, cmd.output()).await {
            Ok(Ok(out)) => {
                let text = format!(
                    "{}{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                );
                let trimmed: String = text.chars().take(8000).collect();
                return (true, (*bin).to_owned(), trimmed);
            }
            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Ok(Err(e)) => {
                return (
                    false,
                    (*bin).to_owned(),
                    format!("Failed to execute {bin}: {e}"),
                );
            }
            Err(_) => {
                return (
                    true,
                    (*bin).to_owned(),
                    format!("{bin} timed out after {timeout_sec}s"),
                );
            }
        }
    }
    (
        false,
        "none".into(),
        "Neither mtr nor traceroute is installed on this host.".into(),
    )
}

pub async fn run_route_trace(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<RouteTraceRequest>,
) -> Result<Json<RouteTraceRecord>, StatusCode> {
    let target = input.target.trim();
    if !valid_trace_target(target) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let (available, tool, output) = run_route_trace_cmd(target, 15).await;
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "INSERT INTO route_traces(target, tool, available, output, created_at) VALUES(?, ?, ?, ?, ?)",
    )
    .bind(target)
    .bind(&tool)
    .bind(if available { 1 } else { 0 })
    .bind(&output)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let id = res.last_insert_rowid();
    let _ = record_audit(
        &state.db,
        "admin",
        "tools.route_trace",
        target,
        &peer.0,
        &format!("tool={tool}, available={available}"),
    )
    .await;
    Ok(Json(RouteTraceRecord {
        id,
        target: target.to_owned(),
        tool,
        available,
        output,
        created_at: now,
    }))
}

pub async fn list_route_traces(
    State(state): State<AppState>,
) -> Result<Json<Vec<RouteTraceRecord>>, StatusCode> {
    let rows = sqlx::query_as::<_, (i64, String, String, i64, String, String)>(
        "SELECT id, target, tool, available, output, created_at FROM route_traces ORDER BY id DESC LIMIT 30",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(
        rows.into_iter()
            .map(
                |(id, target, tool, available, output, created_at)| RouteTraceRecord {
                    id,
                    target,
                    tool,
                    available: available != 0,
                    output,
                    created_at,
                },
            )
            .collect(),
    ))
}

// ---------------- IP Quality / Unlock Check ----------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpQualityRequest {
    pub ip_info_endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockProbeStatus {
    pub service: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpQualityResult {
    pub checked_at: String,
    pub ip: String,
    #[serde(default)]
    pub ipv6: String,
    pub asn: String,
    pub org: String,
    pub country: String,
    pub city: String,
    pub probes: Vec<UnlockProbeStatus>,
}

pub async fn check_ip_quality(
    State(_state): State<AppState>,
    Json(input): Json<IpQualityRequest>,
) -> Result<Json<IpQualityResult>, StatusCode> {
    let checked_at = Utc::now().to_rfc3339();
    let endpoint = input
        .ip_info_endpoint
        .as_deref()
        .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
        .unwrap_or("https://ipwho.is/");

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut ip = "unknown".to_owned();
    let mut ipv6 = "unavailable".to_owned();
    let mut asn = "unknown".to_owned();
    let mut org = "unknown".to_owned();
    let mut country = "unknown".to_owned();
    let mut city = "unknown".to_owned();

    if let Ok(resp) = client.get(endpoint).send().await {
        if let Ok(val) = resp.json::<serde_json::Value>().await {
            if let Some(s) = val.get("ip").and_then(|v| v.as_str()) {
                ip = s.to_owned();
                if s.parse::<std::net::Ipv6Addr>().is_ok() {
                    ipv6 = s.to_owned();
                }
            }
            if let Some(s) = val
                .pointer("/connection/asn")
                .and_then(|v| v.as_i64())
                .map(|n| format!("AS{n}"))
            {
                asn = s;
            }
            if let Some(s) = val.pointer("/connection/org").and_then(|v| v.as_str()) {
                org = s.to_owned();
            }
            if let Some(s) = val.get("country").and_then(|v| v.as_str()) {
                country = s.to_owned();
            }
            if let Some(s) = val.get("city").and_then(|v| v.as_str()) {
                city = s.to_owned();
            }
        }
    }
    if ipv6 == "unavailable" {
        if let Ok(resp) = client
            .get("https://api6.ipify.org?format=json")
            .send()
            .await
        {
            if let Ok(val) = resp.json::<serde_json::Value>().await {
                if let Some(s) = val.get("ip").and_then(|v| v.as_str()) {
                    if s.parse::<std::net::Ipv6Addr>().is_ok() {
                        ipv6 = s.to_owned();
                    }
                }
            }
        }
    }

    let mut probes = Vec::new();
    for (name, url) in [
        ("OpenAI API", "https://api.openai.com/v1/models"),
        (
            "Cloudflare Trace",
            "https://www.cloudflare.com/cdn-cgi/trace",
        ),
    ] {
        let status = match client.get(url).send().await {
            Ok(r) if r.status().as_u16() == 403 => "restricted (HTTP 403)".to_owned(),
            Ok(r) if r.status().as_u16() < 500 => {
                format!("reachable (HTTP {})", r.status().as_u16())
            }
            Ok(r) => format!("unknown (HTTP {})", r.status().as_u16()),
            Err(_) => "unknown (unreachable)".to_owned(),
        };
        probes.push(UnlockProbeStatus {
            service: name.to_owned(),
            status,
        });
    }

    Ok(Json(IpQualityResult {
        checked_at,
        ip,
        ipv6,
        asn,
        org,
        country,
        city,
        probes,
    }))
}

// ---------------- Whitelisted Scheduled Tasks ----------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledTask {
    pub id: i64,
    pub name: String,
    pub preset: String,
    pub target: String,
    pub timeout_sec: i64,
    pub enabled: bool,
    pub last_status: String,
    pub last_output: String,
    pub last_run_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTaskRequest {
    pub name: String,
    pub preset: String,
    #[serde(default)]
    pub target: String,
    #[serde(default = "default_task_timeout")]
    pub timeout_sec: i64,
}

fn default_task_timeout() -> i64 {
    15
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRunRecord {
    pub id: i64,
    pub task_id: i64,
    pub status: String,
    pub output: String,
    pub started_at: String,
    pub finished_at: String,
}

pub fn is_whitelisted_preset(preset: &str) -> bool {
    matches!(preset, "health_self_check" | "route_trace")
}

pub async fn list_tasks(
    State(state): State<AppState>,
) -> Result<Json<Vec<ScheduledTask>>, StatusCode> {
    let rows = sqlx::query_as::<
        _,
        (i64, String, String, String, i64, i64, String, String, Option<String>),
    >(
        "SELECT id, name, preset, target, timeout_sec, enabled, last_status, last_output, last_run_at
         FROM scheduled_tasks ORDER BY id DESC",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(
        rows.into_iter()
            .map(
                |(
                    id,
                    name,
                    preset,
                    target,
                    timeout_sec,
                    enabled,
                    last_status,
                    last_output,
                    last_run_at,
                )| {
                    ScheduledTask {
                        id,
                        name,
                        preset,
                        target,
                        timeout_sec,
                        enabled: enabled != 0,
                        last_status,
                        last_output,
                        last_run_at,
                    }
                },
            )
            .collect(),
    ))
}

pub async fn create_task(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<CreateTaskRequest>,
) -> Result<(StatusCode, Json<ScheduledTask>), StatusCode> {
    if input.name.trim().is_empty()
        || input.name.len() > 120
        || !is_whitelisted_preset(&input.preset)
        || input.timeout_sec < 1
        || input.timeout_sec > 60
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    if input.preset == "route_trace" && !valid_trace_target(&input.target) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "INSERT INTO scheduled_tasks(name, preset, target, timeout_sec, enabled, created_at)
         VALUES(?, ?, ?, ?, 1, ?)",
    )
    .bind(&input.name)
    .bind(&input.preset)
    .bind(&input.target)
    .bind(input.timeout_sec)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let id = res.last_insert_rowid();
    let _ = record_audit(
        &state.db,
        "admin",
        "task.create",
        &id.to_string(),
        &peer.0,
        &format!("{} ({})", input.name, input.preset),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(ScheduledTask {
            id,
            name: input.name,
            preset: input.preset,
            target: input.target,
            timeout_sec: input.timeout_sec,
            enabled: true,
            last_status: "never".into(),
            last_output: String::new(),
            last_run_at: None,
        }),
    ))
}

pub async fn run_task_now(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<i64>,
) -> Result<Json<TaskRunRecord>, StatusCode> {
    let row = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT preset, target, timeout_sec FROM scheduled_tasks WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    let started_at = Utc::now().to_rfc3339();
    let (status, output) = match row.0.as_str() {
        "health_self_check" => {
            let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM nodes")
                .fetch_one(&state.db)
                .await
                .unwrap_or(0);
            (
                "ok".to_owned(),
                format!("DB OK; registered nodes = {count}"),
            )
        }
        "route_trace" => {
            let (avail, tool, out) = run_route_trace_cmd(&row.1, row.2 as u64).await;
            (
                if avail { "ok" } else { "unavailable" }.to_owned(),
                format!("[{tool}]\n{out}"),
            )
        }
        _ => ("rejected".to_owned(), "preset not whitelisted".to_owned()),
    };
    let finished_at = Utc::now().to_rfc3339();

    let res = sqlx::query(
        "INSERT INTO task_runs(task_id, status, output, started_at, finished_at) VALUES(?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(&status)
    .bind(&output)
    .bind(&started_at)
    .bind(&finished_at)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let run_id = res.last_insert_rowid();

    let _ = sqlx::query(
        "UPDATE scheduled_tasks SET last_status = ?, last_output = ?, last_run_at = ? WHERE id = ?",
    )
    .bind(&status)
    .bind(&output)
    .bind(&finished_at)
    .bind(id)
    .execute(&state.db)
    .await;

    let _ = record_audit(
        &state.db,
        "admin",
        "task.run",
        &id.to_string(),
        &peer.0,
        &format!("preset={}, status={}", row.0, status),
    )
    .await;

    Ok(Json(TaskRunRecord {
        id: run_id,
        task_id: id,
        status,
        output,
        started_at,
        finished_at,
    }))
}

pub async fn delete_task(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let res = sqlx::query("DELETE FROM scheduled_tasks WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    let _ = sqlx::query("DELETE FROM task_runs WHERE task_id = ?")
        .bind(id)
        .execute(&state.db)
        .await;
    let _ = record_audit(
        &state.db,
        "admin",
        "task.delete",
        &id.to_string(),
        &peer.0,
        "deleted",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_trace_target_rejects_shell_injection_and_flags() {
        assert!(valid_trace_target("1.1.1.1"));
        assert!(valid_trace_target("example.com"));
        assert!(valid_trace_target("2606:4700:4700::1111"));
        assert!(!valid_trace_target("-f"));
        assert!(!valid_trace_target("1.1.1.1; rm -rf /"));
        assert!(!valid_trace_target("$(whoami)"));
    }

    #[test]
    fn task_presets_are_strictly_whitelisted() {
        assert!(is_whitelisted_preset("health_self_check"));
        assert!(is_whitelisted_preset("route_trace"));
        assert!(!is_whitelisted_preset("bash"));
        assert!(!is_whitelisted_preset("rm -rf"));
    }
}
