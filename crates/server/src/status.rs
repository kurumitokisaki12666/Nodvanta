use crate::{alerts, record_audit, AppState, PeerIp};
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use nodvanta_common::{NodeMetadata, Telemetry};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicNode {
    pub id: String,
    pub name: String,
    pub group_name: String,
    pub region: String,
    pub status: String,
    pub last_seen: Option<String>,
    pub cpu_percent: Option<f32>,
    pub mem_percent: Option<f64>,
    pub disk_percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicCheck {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub status: String,
    pub latency_ms: Option<i64>,
    pub ssl_days_left: Option<i64>,
    pub uptime_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusIncident {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub severity: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub resolved_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertIncident {
    pub title: String,
    pub body: String,
    #[serde(default = "default_severity")]
    pub severity: String,
    #[serde(default = "default_status")]
    pub status: String,
}

fn default_severity() -> String {
    "info".into()
}
fn default_status() -> String {
    "investigating".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicStatusResponse {
    pub enabled: bool,
    pub generated_at: DateTime<Utc>,
    pub nodes: Vec<PublicNode>,
    pub checks: Vec<PublicCheck>,
    pub incidents: Vec<StatusIncident>,
}

pub fn monthly_normalized_cost(price: f64, billing_cycle: &str) -> f64 {
    if !price.is_finite() || price <= 0.0 {
        return 0.0;
    }
    match billing_cycle.trim().to_ascii_lowercase().as_str() {
        "daily" => price * 30.0,
        "weekly" => price * 4.333333,
        "monthly" | "month" | "1m" | "" => price,
        "quarterly" | "quarter" | "3m" => price / 3.0,
        "semiannual" | "semi-annual" | "6m" => price / 6.0,
        "yearly" | "annual" | "annually" | "1y" | "12m" => price / 12.0,
        "biennial" | "2y" | "24m" => price / 24.0,
        "triennial" | "3y" | "36m" => price / 36.0,
        _ => price,
    }
}

pub async fn get_public_status(
    State(state): State<AppState>,
) -> Result<Json<PublicStatusResponse>, StatusCode> {
    let enabled = sqlx::query_scalar::<_, String>(
        "SELECT value FROM settings WHERE key = 'public_status_enabled'",
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map(|v| !v.eq_ignore_ascii_case("false"))
    .unwrap_or(true);

    if !enabled {
        return Err(StatusCode::NOT_FOUND);
    }

    let now = Utc::now();
    let status_map = alerts::load_node_statuses(&state.db).await;

    let node_rows = sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        "SELECT id, metadata, payload, last_seen FROM nodes ORDER BY id",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut nodes = Vec::new();
    for (id, meta_json, payload_json, last_seen) in node_rows {
        let meta: NodeMetadata = serde_json::from_str(&meta_json).unwrap_or_default();
        if !meta.public {
            continue;
        }
        let telemetry: Option<Telemetry> = payload_json
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok());
        let last_seen_ts = last_seen
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.timestamp());
        let status = status_map.get(&id).cloned().unwrap_or_else(|| {
            alerts::evaluate_node_liveness(
                alerts::NodeLiveness::Pending,
                last_seen_ts,
                now.timestamp(),
                alerts::DEFAULT_HEARTBEAT_INTERVAL_SEC,
            )
            .0
            .as_str()
            .to_owned()
        });
        let cpu_percent = telemetry.as_ref().map(|t| t.cpu_percent);
        let mem_percent = telemetry.as_ref().and_then(|t| {
            (t.memory_total_bytes > 0)
                .then(|| (t.memory_used_bytes as f64 / t.memory_total_bytes as f64) * 100.0)
        });
        let disk_percent = telemetry.as_ref().and_then(|t| {
            (t.disk_total_bytes > 0)
                .then(|| (t.disk_used_bytes as f64 / t.disk_total_bytes as f64) * 100.0)
        });
        nodes.push(PublicNode {
            name: if meta.name.is_empty() {
                id.clone()
            } else {
                meta.name
            },
            id,
            group_name: meta.group_name,
            region: meta.region,
            status,
            last_seen,
            cpu_percent,
            mem_percent,
            disk_percent,
        });
    }

    let check_rows = sqlx::query_as::<_, (i64, String, String, String, Option<i64>, Option<i64>)>(
        "SELECT id, name, kind, last_status, last_latency_ms, last_ssl_days
         FROM service_checks WHERE public = 1 AND enabled = 1 ORDER BY id ASC",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut checks = Vec::with_capacity(check_rows.len());
    for (id, name, kind, status, latency_ms, ssl_days_left) in check_rows {
        let stats: (i64, i64) = sqlx::query_as(
            "SELECT COUNT(*), COALESCE(SUM(ok), 0) FROM (
                SELECT ok FROM service_check_results WHERE check_id = ? ORDER BY ts DESC LIMIT 100
             )",
        )
        .bind(id)
        .fetch_one(&state.db)
        .await
        .unwrap_or((0, 0));
        let uptime_percent = if stats.0 > 0 {
            (stats.1 as f64 / stats.0 as f64) * 100.0
        } else {
            100.0
        };
        checks.push(PublicCheck {
            id,
            name,
            kind,
            status,
            latency_ms,
            ssl_days_left,
            uptime_percent,
        });
    }

    let incident_rows = sqlx::query_as::<
        _,
        (
            i64,
            String,
            String,
            String,
            String,
            String,
            String,
            Option<String>,
        ),
    >(
        "SELECT id, title, body, severity, status, created_at, updated_at, resolved_at
         FROM status_incidents ORDER BY id DESC LIMIT 20",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let incidents = incident_rows
        .into_iter()
        .map(
            |(id, title, body, severity, status, created_at, updated_at, resolved_at)| {
                StatusIncident {
                    id,
                    title,
                    body,
                    severity,
                    status,
                    created_at,
                    updated_at,
                    resolved_at,
                }
            },
        )
        .collect();

    Ok(Json(PublicStatusResponse {
        enabled: true,
        generated_at: now,
        nodes,
        checks,
        incidents,
    }))
}

pub async fn get_settings(
    State(state): State<AppState>,
) -> Result<Json<BTreeMap<String, String>>, StatusCode> {
    let rows =
        sqlx::query_as::<_, (String, String)>("SELECT key, value FROM settings ORDER BY key")
            .fetch_all(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(rows.into_iter().collect()))
}

pub async fn update_settings(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<BTreeMap<String, String>>,
) -> Result<StatusCode, StatusCode> {
    if input.len() > 100 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now().to_rfc3339();
    for (k, v) in &input {
        if k.is_empty() || k.len() > 128 || k.chars().any(char::is_control) || v.len() > 4096 {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        sqlx::query(
            "INSERT INTO settings(key, value, updated_at) VALUES(?, ?, ?)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        )
        .bind(k)
        .bind(v)
        .bind(&now)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    let _ = record_audit(
        &state.db,
        "admin",
        "settings.update",
        "panel",
        &peer.0,
        &format!("updated {} keys", input.len()),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_incidents(
    State(state): State<AppState>,
) -> Result<Json<Vec<StatusIncident>>, StatusCode> {
    let rows = sqlx::query_as::<
        _,
        (
            i64,
            String,
            String,
            String,
            String,
            String,
            String,
            Option<String>,
        ),
    >(
        "SELECT id, title, body, severity, status, created_at, updated_at, resolved_at
         FROM status_incidents ORDER BY id DESC LIMIT 50",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(
        rows.into_iter()
            .map(
                |(id, title, body, severity, status, created_at, updated_at, resolved_at)| {
                    StatusIncident {
                        id,
                        title,
                        body,
                        severity,
                        status,
                        created_at,
                        updated_at,
                        resolved_at,
                    }
                },
            )
            .collect(),
    ))
}

pub async fn create_incident(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<UpsertIncident>,
) -> Result<(StatusCode, Json<StatusIncident>), StatusCode> {
    if input.title.trim().is_empty() || input.title.len() > 200 || input.body.len() > 4000 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now().to_rfc3339();
    let resolved_at = if input.status == "resolved" {
        Some(now.clone())
    } else {
        None
    };
    let res = sqlx::query(
        "INSERT INTO status_incidents(title, body, severity, status, created_at, updated_at, resolved_at)
         VALUES(?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&input.title)
    .bind(&input.body)
    .bind(&input.severity)
    .bind(&input.status)
    .bind(&now)
    .bind(&now)
    .bind(&resolved_at)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let id = res.last_insert_rowid();
    let _ = record_audit(
        &state.db,
        "admin",
        "incident.create",
        &id.to_string(),
        &peer.0,
        &input.title,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(StatusIncident {
            id,
            title: input.title,
            body: input.body,
            severity: input.severity,
            status: input.status,
            created_at: now.clone(),
            updated_at: now,
            resolved_at,
        }),
    ))
}

pub async fn update_incident(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<UpsertIncident>,
) -> Result<StatusCode, StatusCode> {
    if input.title.trim().is_empty() || input.title.len() > 200 || input.body.len() > 4000 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now().to_rfc3339();
    let resolved_at = if input.status == "resolved" {
        Some(now.clone())
    } else {
        None
    };
    let res = sqlx::query(
        "UPDATE status_incidents SET title = ?, body = ?, severity = ?, status = ?, updated_at = ?, resolved_at = COALESCE(resolved_at, ?) WHERE id = ?",
    )
    .bind(&input.title)
    .bind(&input.body)
    .bind(&input.severity)
    .bind(&input.status)
    .bind(&now)
    .bind(&resolved_at)
    .bind(id)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_incident(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let res = sqlx::query("DELETE FROM status_incidents WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monthly_cost_normalizes_billing_cycles() {
        assert!((monthly_normalized_cost(10.0, "monthly") - 10.0).abs() < 0.01);
        assert!((monthly_normalized_cost(30.0, "quarterly") - 10.0).abs() < 0.01);
        assert!((monthly_normalized_cost(120.0, "yearly") - 10.0).abs() < 0.01);
        assert!((monthly_normalized_cost(240.0, "biennial") - 10.0).abs() < 0.01);
        assert_eq!(monthly_normalized_cost(-5.0, "monthly"), 0.0);
    }
}
