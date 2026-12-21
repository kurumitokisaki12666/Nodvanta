use crate::{alerts, consume_bucket, metrics, record_audit, AppState, PeerIp};
use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use nodvanta_common::{
    valid_node_id, NodeMetadata, SanwangTargetsConfig, Telemetry, DEFAULT_SANWANG_CITY,
    DEFAULT_SANWANG_CM_TARGET, DEFAULT_SANWANG_CM_V6_TARGET, DEFAULT_SANWANG_CT_TARGET,
    DEFAULT_SANWANG_CT_V6_TARGET, DEFAULT_SANWANG_CU_TARGET, DEFAULT_SANWANG_CU_V6_TARGET,
    DEFAULT_SANWANG_INTERVAL_SEC, DEFAULT_SANWANG_MODE,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicTraffic {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub total_bytes: u64,
    pub quota_bytes: Option<u64>,
    pub reset_day: Option<u8>,
    #[serde(default)]
    pub calibration_offset_bytes: u64,
    #[serde(default)]
    pub traffic_mode: String,
    #[serde(default)]
    pub daily_avg_bytes: Option<u64>,
    #[serde(default)]
    pub projected_exceeds_quota: Option<bool>,
    #[serde(default)]
    pub projected_exhaust_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeValuation {
    pub price_amount: f64,
    pub currency: String,
    pub billing_cycle: String,
    pub cycle_days: u32,
    pub effective_expires_on: Option<String>,
    pub auto_renewed: bool,
    pub remaining_days: Option<i64>,
    pub remaining_value: Option<f64>,
    pub daily_cost: Option<f64>,
    pub monthly_cost: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicSparkPoint {
    pub ts: i64,
    pub cpu_percent: f64,
    pub mem_percent: f64,
    pub net_rx_bps: u64,
    pub net_tx_bps: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicSanwangCarrier {
    pub avg_ms: Option<f64>,
    pub loss_percent: f64,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub distance_km: Option<u32>,
    #[serde(default)]
    pub rolling_loss_5m_percent: Option<f64>,
    #[serde(default)]
    pub rolling_samples_5m: usize,
    #[serde(default)]
    pub sparkline: Vec<Option<f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicSanwang {
    pub ct: Option<PublicSanwangCarrier>,
    pub cu: Option<PublicSanwangCarrier>,
    pub cm: Option<PublicSanwangCarrier>,
    #[serde(default)]
    pub ct_v6: Option<PublicSanwangCarrier>,
    #[serde(default)]
    pub cu_v6: Option<PublicSanwangCarrier>,
    #[serde(default)]
    pub cm_v6: Option<PublicSanwangCarrier>,
    pub mode: String,
    pub available: bool,
    #[serde(default)]
    pub v6_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicThresholds {
    pub disk_warn_percent: f64,
    pub disk_danger_percent: f64,
    pub latency_warn_ms: f64,
    pub latency_danger_ms: f64,
    pub loss_warn_percent: f64,
    pub loss_danger_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicMount {
    pub mount_point: String,
    pub used_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicNode {
    pub kernel: Option<String>,
    pub mounts: Vec<PublicMount>,
    pub daily: Vec<Option<f64>>,
    pub id: String,
    pub name: String,
    pub group_name: String,
    pub region: String,
    pub status: String,
    pub last_seen: Option<String>,
    pub last_seen_seconds_ago: Option<i64>,
    pub cpu_percent: Option<f32>,
    pub mem_percent: Option<f64>,
    pub disk_percent: Option<f64>,
    pub mem_used_bytes: Option<u64>,
    pub mem_total_bytes: Option<u64>,
    pub disk_used_bytes: Option<u64>,
    pub disk_total_bytes: Option<u64>,
    pub load_avg: Option<[f64; 3]>,
    pub uptime_seconds: Option<u64>,
    pub network_rx_bps: Option<u64>,
    pub network_tx_bps: Option<u64>,
    pub monthly_traffic: Option<PublicTraffic>,
    pub expires_on: Option<String>,
    pub days_until_expiry: Option<i64>,
    pub provider: Option<String>,
    pub os_name: Option<String>,
    pub arch: Option<String>,
    pub sanwang: Option<PublicSanwang>,
    #[serde(default)]
    pub ip_stack: String,
    #[serde(default)]
    pub valuation: Option<NodeValuation>,
    #[serde(default)]
    pub in_maintenance: bool,
    #[serde(default)]
    pub sparkline: Vec<PublicSparkPoint>,
    #[serde(default)]
    pub unlock_summary: Option<nodvanta_common::IpUnlockPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicCheckBar {
    pub ts: i64,
    pub ok: bool,
    pub latency_ms: i64,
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
    #[serde(default)]
    pub history_bars: Vec<PublicCheckBar>,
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
pub struct PublicStatusSummary {
    pub total_nodes: usize,
    pub online_nodes: usize,
    pub avg_cpu_percent: Option<f64>,
    pub avg_mem_percent: Option<f64>,
    pub total_monthly_traffic_bytes: u64,
    pub total_rx_bps: u64,
    pub total_tx_bps: u64,
    #[serde(default)]
    pub remaining_value_by_currency: BTreeMap<String, f64>,
    #[serde(default)]
    pub monthly_cost_by_currency: BTreeMap<String, f64>,
    #[serde(default)]
    pub unpriced_nodes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicStatusResponse {
    pub enabled: bool,
    pub generated_at: DateTime<Utc>,
    #[serde(default = "default_sanwang_city_string")]
    pub sanwang_city: String,
    pub thresholds: PublicThresholds,
    pub summary: PublicStatusSummary,
    pub nodes: Vec<PublicNode>,
    pub checks: Vec<PublicCheck>,
    pub incidents: Vec<StatusIncident>,
}

fn default_sanwang_city_string() -> String {
    DEFAULT_SANWANG_CITY.to_owned()
}

pub fn normalize_billing_cycle(billing_cycle: &str) -> &'static str {
    match billing_cycle.trim().to_ascii_lowercase().as_str() {
        "monthly" | "month" | "1m" | "" => "monthly",
        "quarterly" | "quarter" | "3m" => "quarterly",
        "semiannual" | "semi-annual" | "6m" => "semiannual",
        "yearly" | "annual" | "annually" | "1y" | "12m" => "yearly",
        "biennial" | "2y" | "24m" => "biennial",
        "triennial" | "3y" | "36m" => "triennial",
        "onetime" | "one-time" | "lifetime" => "onetime",
        _ => "monthly",
    }
}

pub fn billing_cycle_days(cycle: &str) -> u32 {
    match normalize_billing_cycle(cycle) {
        "monthly" => 30,
        "quarterly" => 90,
        "semiannual" => 180,
        "yearly" => 365,
        "biennial" => 730,
        "triennial" => 1095,
        "onetime" => 0,
        _ => 30,
    }
}

fn add_months_clamped(date: NaiveDate, months: u32) -> NaiveDate {
    let total_months = (date.year() as i64) * 12 + (date.month0() as i64) + (months as i64);
    let y = (total_months / 12) as i32;
    let m = (total_months % 12) as u32 + 1;
    let max_day = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    };
    NaiveDate::from_ymd_opt(y, m, date.day().min(max_day)).unwrap_or(date)
}

pub fn compute_node_valuation(
    price_amount: Option<f64>,
    currency: &str,
    billing_cycle: &str,
    expires_on: Option<&str>,
    today: NaiveDate,
) -> Option<NodeValuation> {
    let price = price_amount.filter(|p| p.is_finite() && *p > 0.0)?;
    let norm_cycle = normalize_billing_cycle(billing_cycle);
    let cycle_days = billing_cycle_days(norm_cycle);
    let cur = if currency.trim().is_empty() {
        "USD".to_owned()
    } else {
        currency.trim().to_ascii_uppercase()
    };
    let monthly_cost = if norm_cycle == "onetime" {
        0.0
    } else {
        monthly_normalized_cost(price, norm_cycle)
    };
    let daily_cost = if cycle_days > 0 {
        Some((price / f64::from(cycle_days) * 100.0).round() / 100.0)
    } else {
        None
    };

    let mut auto_renewed = false;
    let mut effective_date = expires_on.and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
    if let Some(mut d) = effective_date {
        let step_months = match norm_cycle {
            "monthly" => 1,
            "quarterly" => 3,
            "semiannual" => 6,
            "yearly" => 12,
            "biennial" => 24,
            "triennial" => 36,
            _ => 0,
        };
        if step_months > 0 && d < today {
            let mut guard = 0;
            while d < today && guard < 120 {
                d = add_months_clamped(d, step_months);
                guard += 1;
            }
            effective_date = Some(d);
            auto_renewed = true;
        }
    }

    let remaining_days = effective_date.map(|d| d.signed_duration_since(today).num_days().max(0));
    let remaining_value = match (remaining_days, cycle_days) {
        (Some(rem), cd) if cd > 0 => {
            let val = (price * (rem as f64) / f64::from(cd)).clamp(0.0, price);
            Some((val * 100.0).round() / 100.0)
        }
        _ => None,
    };

    Some(NodeValuation {
        price_amount: price,
        currency: cur,
        billing_cycle: norm_cycle.to_owned(),
        cycle_days,
        effective_expires_on: effective_date.map(|d| d.format("%Y-%m-%d").to_string()),
        auto_renewed,
        remaining_days,
        remaining_value,
        daily_cost,
        monthly_cost: (monthly_cost * 100.0).round() / 100.0,
    })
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
        "onetime" | "one-time" | "lifetime" => 0.0,
        _ => price,
    }
}

async fn read_bool_setting(db: &SqlitePool, key: &str, default_val: bool) -> bool {
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .map(|v| !v.eq_ignore_ascii_case("false"))
        .unwrap_or(default_val)
}

async fn read_string_setting(db: &SqlitePool, key: &str, default_val: &str) -> String {
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default_val.to_owned())
}

async fn read_f64_setting(db: &SqlitePool, key: &str, default_val: f64, min: f64, max: f64) -> f64 {
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= min && *v <= max)
        .unwrap_or(default_val)
}

async fn read_setting_preserve_empty(db: &SqlitePool, key: &str, default_val: &str) -> String {
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .map(|v| v.trim().to_owned())
        .unwrap_or_else(|| default_val.to_owned())
}

pub async fn load_sanwang_targets_config(db: &SqlitePool) -> SanwangTargetsConfig {
    let ct = read_setting_preserve_empty(db, "sanwang_ct_target", DEFAULT_SANWANG_CT_TARGET).await;
    let cu = read_setting_preserve_empty(db, "sanwang_cu_target", DEFAULT_SANWANG_CU_TARGET).await;
    let cm = read_setting_preserve_empty(db, "sanwang_cm_target", DEFAULT_SANWANG_CM_TARGET).await;
    let ct_v6 =
        read_setting_preserve_empty(db, "sanwang_ct_v6_target", DEFAULT_SANWANG_CT_V6_TARGET).await;
    let cu_v6 =
        read_setting_preserve_empty(db, "sanwang_cu_v6_target", DEFAULT_SANWANG_CU_V6_TARGET).await;
    let cm_v6 =
        read_setting_preserve_empty(db, "sanwang_cm_v6_target", DEFAULT_SANWANG_CM_V6_TARGET).await;
    let raw_mode = read_string_setting(db, "sanwang_mode", DEFAULT_SANWANG_MODE).await;
    let mode = if raw_mode.eq_ignore_ascii_case("tcp") {
        "tcp".to_owned()
    } else {
        "icmp".to_owned()
    };
    let interval_sec = read_f64_setting(
        db,
        "sanwang_interval_sec",
        DEFAULT_SANWANG_INTERVAL_SEC as f64,
        10.0,
        3600.0,
    )
    .await as u64;
    SanwangTargetsConfig {
        ct,
        cu,
        cm,
        ct_v6,
        cu_v6,
        cm_v6,
        mode,
        interval_sec,
    }
}

pub async fn load_public_thresholds(db: &SqlitePool) -> PublicThresholds {
    PublicThresholds {
        disk_warn_percent: read_f64_setting(db, "disk_warn_percent", 80.0, 1.0, 99.0).await,
        disk_danger_percent: read_f64_setting(db, "disk_danger_percent", 90.0, 1.0, 100.0).await,
        latency_warn_ms: read_f64_setting(db, "latency_warn_ms", 100.0, 1.0, 5000.0).await,
        latency_danger_ms: read_f64_setting(db, "latency_danger_ms", 200.0, 1.0, 10000.0).await,
        loss_warn_percent: read_f64_setting(db, "loss_warn_percent", 0.0, 0.0, 100.0).await,
        loss_danger_percent: read_f64_setting(db, "loss_danger_percent", 10.0, 0.0, 100.0).await,
    }
}

async fn load_node_sparkline_1h(
    db: &SqlitePool,
    node_id: &str,
    now_ts: i64,
) -> Vec<PublicSparkPoint> {
    let since = now_ts - 3600;
    // Prefer 1-minute rollups (max 60 points), fall back to raw if rollups empty
    let rollup_rows = sqlx::query_as::<_, (i64, f64, i64, i64, i64, i64)>(
        "SELECT bucket_ts, cpu_avg, mem_used_avg, mem_total, net_rx_bps_avg, net_tx_bps_avg
         FROM node_metrics_rollup
         WHERE node_id = ? AND bucket_sec = 60 AND bucket_ts >= ?
         ORDER BY bucket_ts ASC
         LIMIT 60",
    )
    .bind(node_id)
    .bind(since)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let raw_points: Vec<PublicSparkPoint> = if rollup_rows.len() >= 2 {
        rollup_rows
            .into_iter()
            .map(|(ts, cpu, mem_u, mem_t, rx, tx)| PublicSparkPoint {
                ts,
                cpu_percent: cpu,
                mem_percent: if mem_t > 0 {
                    (mem_u.max(0) as f64 / mem_t as f64) * 100.0
                } else {
                    0.0
                },
                net_rx_bps: rx.max(0) as u64,
                net_tx_bps: tx.max(0) as u64,
            })
            .collect()
    } else {
        let rows = sqlx::query_as::<_, (i64, f64, i64, i64, i64, i64)>(
            "SELECT ts, cpu_percent, mem_used, mem_total, net_rx_bps, net_tx_bps
             FROM node_metrics_raw
             WHERE node_id = ? AND ts >= ?
             ORDER BY ts ASC
             LIMIT 120",
        )
        .bind(node_id)
        .bind(since)
        .fetch_all(db)
        .await
        .unwrap_or_default();
        rows.into_iter()
            .map(|(ts, cpu, mem_u, mem_t, rx, tx)| PublicSparkPoint {
                ts,
                cpu_percent: cpu,
                mem_percent: if mem_t > 0 {
                    (mem_u.max(0) as f64 / mem_t as f64) * 100.0
                } else {
                    0.0
                },
                net_rx_bps: rx.max(0) as u64,
                net_tx_bps: tx.max(0) as u64,
            })
            .collect()
    };

    // Downsample to at most 30 points for lightweight sparkline rendering
    if raw_points.len() <= 30 {
        return raw_points;
    }
    let step = raw_points.len() as f64 / 30.0;
    (0..30)
        .map(|i| {
            let idx = ((i as f64 * step).floor() as usize).min(raw_points.len() - 1);
            raw_points[idx].clone()
        })
        .collect()
}

/// Loads up to 24 real 1-hour latency samples per carrier (`ct`, `cu`, `cm`, `ct_v6`, `cu_v6`, `cm_v6`)
/// for card-level sparklines. Returns `None` for 100%-loss intervals and empty Vec when no samples exist.
pub(crate) async fn load_node_sanwang_sparklines_1h(
    db: &SqlitePool,
    node_id: &str,
    now_ts: i64,
) -> BTreeMap<String, Vec<Option<f64>>> {
    let since = now_ts - 3600;
    let rows = sqlx::query_as::<_, (String, Option<f64>)>(
        "SELECT carrier, avg_ms FROM node_sanwang_raw
         WHERE node_id = ? AND ts >= ?
         ORDER BY ts ASC",
    )
    .bind(node_id)
    .bind(since)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let mut grouped: BTreeMap<String, Vec<Option<f64>>> = BTreeMap::new();
    for (carrier, avg_ms) in rows {
        grouped.entry(carrier).or_default().push(avg_ms);
    }
    for pts in grouped.values_mut() {
        if pts.len() > 24 {
            let step = pts.len() as f64 / 24.0;
            let sampled: Vec<Option<f64>> = (0..24)
                .map(|i| {
                    let idx = ((i as f64 * step).floor() as usize).min(pts.len() - 1);
                    pts[idx]
                })
                .collect();
            *pts = sampled;
        }
    }
    grouped
}

/// Computes true 5-minute rolling loss percentage and sample count per carrier from `node_sanwang_raw`.
pub(crate) async fn load_node_sanwang_rolling_5m(
    db: &SqlitePool,
    node_id: &str,
    now_ts: i64,
) -> BTreeMap<String, nodvanta_common::RollingLossStat> {
    let since = now_ts - 300;
    let rows = sqlx::query_as::<_, (String, f64)>(
        "SELECT carrier, loss_percent FROM node_sanwang_raw
         WHERE node_id = ? AND ts >= ?
         ORDER BY ts ASC",
    )
    .bind(node_id)
    .bind(since)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let mut sums: BTreeMap<String, (f64, usize)> = BTreeMap::new();
    for (carrier, loss) in rows {
        if loss.is_finite() {
            let entry = sums.entry(carrier).or_insert((0.0, 0));
            entry.0 += loss;
            entry.1 += 1;
        }
    }
    sums.into_iter()
        .map(|(k, (sum, cnt))| {
            (
                k,
                nodvanta_common::RollingLossStat {
                    loss_percent: ((sum / cnt as f64) * 10.0).round() / 10.0,
                    samples: cnt,
                },
            )
        })
        .collect()
}

/// Loads actual per-carrier city name and straight-line distance (km) from settings.
pub(crate) async fn load_sanwang_city_meta_map(
    db: &SqlitePool,
) -> BTreeMap<String, nodvanta_common::CarrierCityMeta> {
    let mut map = BTreeMap::new();
    for carrier in ["ct", "cu", "cm", "ct_v6", "cu_v6", "cm_v6"] {
        let city = read_string_setting(db, &format!("sanwang_{carrier}_city"), "").await;
        let dist_raw = read_string_setting(db, &format!("sanwang_{carrier}_dist_km"), "0").await;
        let dist = dist_raw.trim().parse::<u32>().unwrap_or(0);
        if !city.is_empty() {
            map.insert(
                carrier.to_owned(),
                nodvanta_common::CarrierCityMeta {
                    city,
                    distance_km: dist,
                },
            );
        }
    }
    map
}

// UTC hours with at least one heartbeat. Empty days have unknown availability.
async fn daily_coverage(
    db: &SqlitePool,
    id: &str,
    now: i64,
) -> Result<Vec<Option<f64>>, StatusCode> {
    let today = now / 86400;
    let first = today - 89;
    let rows: Vec<(i64, i64, i64)> = sqlx::query_as(
        "SELECT bucket_ts / 86400, COUNT(*), MIN(bucket_ts) FROM node_metrics_rollup
         WHERE node_id=? AND bucket_sec=3600 AND bucket_ts BETWEEN ? AND ? AND samples>0
         GROUP BY bucket_ts / 86400",
    )
    .bind(id)
    .bind(first * 86400)
    .bind(now)
    .fetch_all(db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut daily = vec![None; 90];
    // Exclude hours before the first retained heartbeat on a newly observed node.
    for (index, (day, count, earliest)) in rows.into_iter().enumerate() {
        let start = if index == 0 && day > first {
            earliest % 86400 / 3600
        } else {
            0
        };
        let hours = if day == today {
            now % 86400 / 3600 + 1
        } else {
            24
        };
        daily[(day - first) as usize] = Some(100.0 * count as f64 / (hours - start) as f64);
    }
    Ok(daily)
}

pub async fn public_metrics(
    Query(query): Query<metrics::MetricsQuery>,
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<String>,
) -> Result<Json<metrics::MetricsSeries>, StatusCode> {
    check_public_node(&state, &peer, &id).await?;
    metrics::get_node_metrics(
        State(state),
        Path(id),
        Query(metrics::MetricsQuery {
            range: query.range.or_else(|| Some("24h".into())),
        }),
    )
    .await
}

pub async fn get_public_node_sparkline(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<String>,
) -> Result<Json<Vec<PublicSparkPoint>>, StatusCode> {
    check_public_node(&state, &peer, &id).await?;
    let points = load_node_sparkline_1h(&state.db, &id, Utc::now().timestamp()).await;
    Ok(Json(points))
}

async fn check_public_node(state: &AppState, peer: &PeerIp, id: &str) -> Result<(), StatusCode> {
    if !consume_bucket(state, &format!("pub_spark:{}", peer.0), 30.0, 1.0) {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    if !valid_node_id(id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !read_bool_setting(&state.db, "public_status_enabled", true).await {
        return Err(StatusCode::NOT_FOUND);
    }
    let row: Option<(String,)> = sqlx::query_as("SELECT metadata FROM nodes WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some((meta_json,)) = row else {
        return Err(StatusCode::NOT_FOUND);
    };
    let meta: NodeMetadata = serde_json::from_str(&meta_json).unwrap_or_default();
    if !meta.public {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(())
}

pub async fn get_public_node_sanwang(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<String>,
    Query(query): Query<metrics::MetricsQuery>,
) -> Result<Json<metrics::SanwangSeries>, StatusCode> {
    if !consume_bucket(&state, &format!("pub_sw:{}", peer.0), 30.0, 1.0) {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    if !valid_node_id(&id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    if !read_bool_setting(&state.db, "public_status_enabled", true).await
        || !read_bool_setting(&state.db, "public_show_sanwang", true).await
    {
        return Err(StatusCode::NOT_FOUND);
    }
    let row: Option<(String,)> = sqlx::query_as("SELECT metadata FROM nodes WHERE id = ?")
        .bind(&id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some((meta_json,)) = row else {
        return Err(StatusCode::NOT_FOUND);
    };
    let meta: NodeMetadata = serde_json::from_str(&meta_json).unwrap_or_default();
    if !meta.public {
        return Err(StatusCode::NOT_FOUND);
    }
    metrics::get_node_sanwang(State(state), Path(id), Query(query)).await
}

pub async fn get_public_status(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
) -> Result<Json<PublicStatusResponse>, StatusCode> {
    if !consume_bucket(&state, &format!("pub_status:{}", peer.0), 30.0, 1.0) {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    if !read_bool_setting(&state.db, "public_status_enabled", true).await {
        return Err(StatusCode::NOT_FOUND);
    }

    let show_os = read_bool_setting(&state.db, "public_show_os", true).await;
    let show_mounts = read_bool_setting(&state.db, "public_show_mounts", false).await;
    let show_provider = read_bool_setting(&state.db, "public_show_provider", true).await;
    let show_expiry = read_bool_setting(&state.db, "public_show_expiry", true).await;
    let show_sanwang = read_bool_setting(&state.db, "public_show_sanwang", true).await;
    let show_unlock = read_bool_setting(&state.db, "public_show_unlock", false).await;
    let thresholds = load_public_thresholds(&state.db).await;

    let now = Utc::now();
    let now_ts = now.timestamp();
    let today = now.date_naive();
    let status_map = alerts::load_node_statuses(&state.db).await;

    let node_rows = sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        "SELECT id, metadata, payload, last_seen FROM nodes ORDER BY id",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut public_rows = Vec::new();
    let mut meta_pairs = Vec::new();
    for (id, meta_json, payload_json, last_seen) in node_rows {
        let meta: NodeMetadata = serde_json::from_str(&meta_json).unwrap_or_default();
        if !meta.public {
            continue;
        }
        meta_pairs.push((id.clone(), meta.clone()));
        public_rows.push((id, meta, payload_json, last_seen));
    }

    let traffic_map = metrics::load_monthly_traffic_map(&state.db, &meta_pairs, now)
        .await
        .unwrap_or_default();
    let sw_city_meta = load_sanwang_city_meta_map(&state.db).await;

    let mut nodes = Vec::with_capacity(public_rows.len());
    let mut online_nodes = 0usize;
    let mut cpu_sum = 0.0f64;
    let mut cpu_cnt = 0usize;
    let mut mem_sum = 0.0f64;
    let mut mem_cnt = 0usize;
    let mut total_monthly_traffic_bytes = 0u64;
    let mut total_rx_bps = 0u64;
    let mut total_tx_bps = 0u64;
    let mut remaining_value_by_currency: BTreeMap<String, f64> = BTreeMap::new();
    let mut monthly_cost_by_currency: BTreeMap<String, f64> = BTreeMap::new();
    let mut unpriced_nodes = 0usize;

    for (id, meta, payload_json, last_seen) in public_rows {
        let telemetry: Option<Telemetry> = payload_json
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok());
        let last_seen_ts = last_seen
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.timestamp());
        let last_seen_seconds_ago = last_seen_ts.map(|ts| (now_ts - ts).max(0));
        let status = status_map.get(&id).cloned().unwrap_or_else(|| {
            alerts::evaluate_node_liveness(
                alerts::NodeLiveness::Pending,
                last_seen_ts,
                now_ts,
                alerts::DEFAULT_HEARTBEAT_INTERVAL_SEC,
            )
            .0
            .as_str()
            .to_owned()
        });

        let cpu_percent = telemetry.as_ref().map(|t| t.cpu_percent);
        let mem_used_bytes = telemetry.as_ref().map(|t| t.memory_used_bytes);
        let mem_total_bytes = telemetry.as_ref().map(|t| t.memory_total_bytes);
        let disk_used_bytes = telemetry.as_ref().map(|t| t.disk_used_bytes);
        let disk_total_bytes = telemetry.as_ref().map(|t| t.disk_total_bytes);
        let mem_percent = telemetry.as_ref().and_then(|t| {
            (t.memory_total_bytes > 0)
                .then(|| (t.memory_used_bytes as f64 / t.memory_total_bytes as f64) * 100.0)
        });
        let disk_percent = telemetry.as_ref().and_then(|t| {
            (t.disk_total_bytes > 0)
                .then(|| (t.disk_used_bytes as f64 / t.disk_total_bytes as f64) * 100.0)
        });

        let monthly_traffic = match (traffic_map.get(&id), meta.traffic_quota_bytes) {
            (Some(mt), quota) => {
                let cal_total = mt.calibrated_total_bytes;
                let offset_total = mt
                    .rx_offset_bytes
                    .saturating_add(mt.tx_offset_bytes)
                    .saturating_add(mt.total_offset_bytes);
                total_monthly_traffic_bytes = total_monthly_traffic_bytes.saturating_add(cal_total);
                Some(PublicTraffic {
                    rx_bytes: mt.calibrated_rx_bytes,
                    tx_bytes: mt.calibrated_tx_bytes,
                    total_bytes: cal_total,
                    quota_bytes: quota,
                    reset_day: meta.traffic_reset_day,
                    calibration_offset_bytes: offset_total,
                    traffic_mode: if meta.traffic_mode.is_empty() {
                        "both".to_owned()
                    } else {
                        meta.traffic_mode.clone()
                    },
                    daily_avg_bytes: mt.daily_avg_bytes,
                    projected_exceeds_quota: mt.projected_exceeds_quota,
                    projected_exhaust_date: mt.projected_exhaust_date.clone(),
                })
            }
            (None, Some(quota)) => Some(PublicTraffic {
                rx_bytes: 0,
                tx_bytes: 0,
                total_bytes: 0,
                quota_bytes: Some(quota),
                reset_day: meta.traffic_reset_day,
                calibration_offset_bytes: 0,
                traffic_mode: if meta.traffic_mode.is_empty() {
                    "both".to_owned()
                } else {
                    meta.traffic_mode.clone()
                },
                daily_avg_bytes: None,
                projected_exceeds_quota: None,
                projected_exhaust_date: None,
            }),
            (None, None) => None,
        };

        let valuation = compute_node_valuation(
            meta.price_amount,
            &meta.currency,
            &meta.billing_cycle,
            meta.expires_on.as_deref(),
            today,
        );
        if let Some(ref val) = valuation {
            if let Some(rv) = val.remaining_value {
                *remaining_value_by_currency
                    .entry(val.currency.clone())
                    .or_insert(0.0) += rv;
            }
            if val.monthly_cost > 0.0 {
                *monthly_cost_by_currency
                    .entry(val.currency.clone())
                    .or_insert(0.0) += val.monthly_cost;
            }
        } else {
            unpriced_nodes += 1;
        }
        let in_maintenance = meta
            .maintenance_until
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .is_some_and(|dt| dt.with_timezone(&Utc) > now);

        if status == "online" {
            online_nodes += 1;
            if let Some(c) = cpu_percent {
                cpu_sum += f64::from(c);
                cpu_cnt += 1;
            }
            if let Some(m) = mem_percent {
                mem_sum += m;
                mem_cnt += 1;
            }
            if let Some(ref t) = telemetry {
                total_rx_bps = total_rx_bps.saturating_add(t.network_rx_bps);
                total_tx_bps = total_tx_bps.saturating_add(t.network_tx_bps);
            }
        }

        let (expires_on, days_until_expiry) = if show_expiry {
            if let Some(ref val) = valuation {
                (
                    val.effective_expires_on
                        .clone()
                        .or_else(|| meta.expires_on.clone()),
                    val.remaining_days,
                )
            } else {
                let days = meta
                    .expires_on
                    .as_deref()
                    .and_then(|e| alerts::days_until_expiry(e, today));
                (meta.expires_on.clone(), days)
            }
        } else {
            (None, None)
        };

        let provider = if show_provider && !meta.provider.is_empty() {
            Some(meta.provider.clone())
        } else {
            None
        };

        let (os_name, arch) = if show_os {
            (
                telemetry.as_ref().map(|t| t.os_name.clone()),
                telemetry
                    .as_ref()
                    .map(|t| t.arch.clone())
                    .filter(|s| !s.is_empty()),
            )
        } else {
            (None, None)
        };

        let sanwang = if show_sanwang {
            let sw_sparks = load_node_sanwang_sparklines_1h(&state.db, &id, now_ts).await;
            let sw_roll = load_node_sanwang_rolling_5m(&state.db, &id, now_ts).await;
            let mk = |key: &str, c: &nodvanta_common::SanwangCarrierStat| {
                let meta = sw_city_meta.get(key);
                let roll = sw_roll.get(key);
                PublicSanwangCarrier {
                    avg_ms: c.avg_ms,
                    loss_percent: c.loss_percent,
                    city: meta.map(|m| m.city.clone()),
                    distance_km: meta.map(|m| m.distance_km),
                    rolling_loss_5m_percent: roll.map(|r| r.loss_percent),
                    rolling_samples_5m: roll.map(|r| r.samples).unwrap_or(0),
                    sparkline: sw_sparks.get(key).cloned().unwrap_or_default(),
                }
            };
            telemetry
                .as_ref()
                .and_then(|t| t.sanwang.as_ref())
                .map(|sw| PublicSanwang {
                    ct: sw.ct.as_ref().map(|c| mk("ct", c)),
                    cu: sw.cu.as_ref().map(|c| mk("cu", c)),
                    cm: sw.cm.as_ref().map(|c| mk("cm", c)),
                    ct_v6: sw.ct_v6.as_ref().map(|c| mk("ct_v6", c)),
                    cu_v6: sw.cu_v6.as_ref().map(|c| mk("cu_v6", c)),
                    cm_v6: sw.cm_v6.as_ref().map(|c| mk("cm_v6", c)),
                    mode: sw.mode.clone(),
                    available: sw.available,
                    v6_available: sw.v6_available,
                })
        } else {
            None
        };

        let ip_stack = match telemetry.as_ref() {
            Some(t) => match (
                t.ipv4.as_deref().is_some_and(|s| !s.is_empty()),
                t.ipv6.as_deref().is_some_and(|s| !s.is_empty()),
            ) {
                (true, true) => "dual",
                (true, false) => "ipv4",
                (false, true) => "ipv6",
                (false, false) => "unknown",
            },
            None => "unknown",
        }
        .to_owned();

        let sparkline = load_node_sparkline_1h(&state.db, &id, now_ts).await;

        let unlock_summary = if show_unlock {
            sqlx::query_scalar::<_, String>(
                "SELECT result_json FROM node_unlock_latest WHERE node_id = ?",
            )
            .bind(&id)
            .fetch_optional(&state.db)
            .await
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
        } else {
            None
        };

        nodes.push(PublicNode {
            daily: daily_coverage(&state.db, &id, now_ts).await?,
            kernel: telemetry
                .as_ref()
                .filter(|_| show_os)
                .map(|t| t.kernel_version.clone()),
            mounts: telemetry
                .as_ref()
                .filter(|_| show_mounts)
                .into_iter()
                .flat_map(|t| &t.disks)
                .map(|d| PublicMount {
                    mount_point: d.mount_point.clone(),
                    used_bytes: d.used_bytes,
                    total_bytes: d.total_bytes,
                })
                .collect(),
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
            last_seen_seconds_ago,
            cpu_percent,
            mem_percent,
            disk_percent,
            mem_used_bytes,
            mem_total_bytes,
            disk_used_bytes,
            disk_total_bytes,
            load_avg: telemetry.as_ref().and_then(|t| t.load_avg),
            uptime_seconds: telemetry.as_ref().map(|t| t.uptime_seconds),
            network_rx_bps: telemetry.as_ref().map(|t| t.network_rx_bps),
            network_tx_bps: telemetry.as_ref().map(|t| t.network_tx_bps),
            monthly_traffic,
            expires_on,
            days_until_expiry,
            provider,
            os_name,
            arch,
            sanwang,
            ip_stack,
            valuation: if show_expiry { valuation } else { None },
            in_maintenance,
            sparkline,
            unlock_summary,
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

        let bar_rows = sqlx::query_as::<_, (i64, i64, i64)>(
            "SELECT ts, ok, latency_ms FROM service_check_results
             WHERE check_id = ? ORDER BY ts DESC LIMIT 36",
        )
        .bind(id)
        .fetch_all(&state.db)
        .await
        .unwrap_or_default();
        let mut history_bars: Vec<PublicCheckBar> = bar_rows
            .into_iter()
            .map(|(ts, ok, latency_ms)| PublicCheckBar {
                ts,
                ok: ok != 0,
                latency_ms,
            })
            .collect();
        history_bars.reverse();

        checks.push(PublicCheck {
            id,
            name,
            kind,
            status,
            latency_ms,
            ssl_days_left,
            uptime_percent,
            history_bars,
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

    for v in remaining_value_by_currency.values_mut() {
        *v = (*v * 100.0).round() / 100.0;
    }
    for v in monthly_cost_by_currency.values_mut() {
        *v = (*v * 100.0).round() / 100.0;
    }

    let summary = PublicStatusSummary {
        total_nodes: nodes.len(),
        online_nodes,
        avg_cpu_percent: (cpu_cnt > 0).then(|| cpu_sum / cpu_cnt as f64),
        avg_mem_percent: (mem_cnt > 0).then(|| mem_sum / mem_cnt as f64),
        total_monthly_traffic_bytes,
        total_rx_bps,
        total_tx_bps,
        remaining_value_by_currency,
        monthly_cost_by_currency,
        unpriced_nodes,
    };

    let sanwang_city = read_string_setting(&state.db, "sanwang_city", DEFAULT_SANWANG_CITY).await;

    Ok(Json(PublicStatusResponse {
        enabled: true,
        generated_at: now,
        sanwang_city,
        thresholds,
        summary,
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
    if input
        .get("theme_registry")
        .is_some_and(|v| registry(v).is_none())
        || input.len() > 100
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let prev_targets = load_sanwang_targets_config(&state.db).await;
    let prev_city = read_string_setting(&state.db, "sanwang_city", DEFAULT_SANWANG_CITY).await;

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

    let next_targets = load_sanwang_targets_config(&state.db).await;
    let next_city = read_string_setting(&state.db, "sanwang_city", DEFAULT_SANWANG_CITY).await;
    let targets_changed = prev_city != next_city
        || prev_targets.ct != next_targets.ct
        || prev_targets.cu != next_targets.cu
        || prev_targets.cm != next_targets.cm
        || prev_targets.ct_v6 != next_targets.ct_v6
        || prev_targets.cu_v6 != next_targets.cu_v6
        || prev_targets.cm_v6 != next_targets.cm_v6;
    if targets_changed {
        let _ = sqlx::query("DELETE FROM node_sanwang_raw")
            .execute(&state.db)
            .await;
        let _ = sqlx::query("DELETE FROM node_sanwang_hourly")
            .execute(&state.db)
            .await;
        let _ = record_audit(
            &state.db,
            "admin",
            "sanwang.targets_changed",
            &next_city,
            &peer.0,
            &format!(
                "city={}->{}, cleared stale sanwang history",
                prev_city, next_city
            ),
        )
        .await;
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

pub async fn themes(State(state): State<AppState>) -> Json<serde_json::Value> {
    let value = read_string_setting(&state.db, "theme_registry", "").await;
    Json(registry(&value).unwrap_or_else(|| serde_json::json!({"packs":[],"active":"dark"})))
}

fn registry(raw: &str) -> Option<serde_json::Value> {
    #[derive(Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    struct Registry {
        active: String,
        packs: Vec<Pack>,
    }
    #[derive(Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    struct Pack {
        name: String,
        author: String,
        version: String,
        variables: BTreeMap<String, String>,
    }
    let data: Registry = serde_json::from_str(raw).ok()?;
    let mut names = std::collections::HashSet::from(["dark", "light", "kurumi", "frost"]);
    let allowed = [
        "bg-base",
        "surface",
        "surface-subtle",
        "surface-hover",
        "input-bg",
        "text-primary",
        "text-secondary",
        "text-muted",
        "border",
        "border-strong",
        "accent",
        "accent-muted",
        "accent-border",
        "bar-normal",
        "bar-cpu",
        "track-bg",
        "warn",
        "danger",
    ];
    for pack in &data.packs {
        if !names.insert(&pack.name)
            || [&pack.name, &pack.author].iter().any(|v| {
                v.is_empty()
                    || v.trim() != v.as_str()
                    || v.chars().count() > 40
                    || v.chars()
                        .any(|c| !c.is_alphanumeric() && !" ._-".contains(c))
            })
            || pack.version.split('.').count() != 3
            || pack
                .version
                .split('.')
                .any(|n| n.is_empty() || n.len() > 4 || !n.bytes().all(|b| b.is_ascii_digit()))
            || pack.variables.is_empty()
            || pack.variables.iter().any(|(k, v)| {
                !k.strip_prefix("--").is_some_and(|n| allowed.contains(&n))
                    || v.len() != 7
                    || !v
                        .strip_prefix('#')
                        .is_some_and(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()))
            })
        {
            return None;
        }
    }
    if !names.contains(data.active.as_str()) {
        return None;
    }
    serde_json::to_value(data).ok()
}
#[test]
fn registry_allows_only_palette() {
    let valid=serde_json::json!({"active":"Sky","packs":[{"name":"Sky","author":"N","version":"1.0.0","variables":{"--accent":"#00ccaa"}}]}).to_string();
    assert!(registry(&valid).is_some());
    for bad in ["url(https://example.org)", "<script>", "var(--bg-base)"] {
        assert!(registry(&valid.replace("#00ccaa", bad)).is_none())
    }
    assert!(registry(&valid.replace("--accent", "--evil")).is_none())
}

#[test]
fn remaining_value_and_auto_renewal_projection_are_exact() {
    let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    // Monthly node: ¥30.00 / 30 days, expires in 14 days => remaining value = 30 * 14 / 30 = 14.00, daily = 1.00
    let v =
        compute_node_valuation(Some(30.0), "CNY", "monthly", Some("2027-01-04"), today).unwrap();
    assert!(!v.auto_renewed);
    assert_eq!(v.remaining_days, Some(14));
    assert_eq!(v.remaining_value, Some(14.0));
    assert_eq!(v.daily_cost, Some(1.0));
    assert_eq!(v.monthly_cost, 30.0);

    // Expired monthly node auto-renews forward until >= today
    let past =
        compute_node_valuation(Some(15.0), "USD", "monthly", Some("2026-10-25"), today).unwrap();
    assert!(past.auto_renewed);
    assert_eq!(past.effective_expires_on.as_deref(), Some("2026-12-25"));
    assert_eq!(past.remaining_days, Some(4));
    assert_eq!(past.remaining_value, Some(2.0));

    // One-time node has 0 monthly cost and does not auto-renew
    let ot =
        compute_node_valuation(Some(100.0), "USD", "onetime", Some("2025-01-01"), today).unwrap();
    assert!(!ot.auto_renewed);
    assert_eq!(ot.monthly_cost, 0.0);
    assert_eq!(ot.remaining_value, None);
}
