use crate::{record_audit, AppState, PeerIp};
use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Utc};
use nodvanta_common::{
    valid_node_id, MonthlyTrafficSummary, NodeMetadata, SanwangCarrierStat, SanwangTelemetry,
    Telemetry,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::HashMap;

pub const DEFAULT_RETENTION_RAW_HOURS: i64 = 24;
pub const DEFAULT_RETENTION_1M_HOURS: i64 = 72;
pub const DEFAULT_RETENTION_5M_DAYS: i64 = 30;
pub const DEFAULT_RETENTION_1H_DAYS: i64 = 365;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricPoint {
    pub ts: i64,
    pub cpu_percent: f64,
    pub cpu_max: f64,
    pub io_read: Option<i64>,
    pub io_write: Option<i64>,
    pub mem_used_bytes: u64,
    pub mem_total_bytes: u64,
    pub disk_used_bytes: u64,
    pub disk_total_bytes: u64,
    pub net_rx_bps: u64,
    pub net_tx_bps: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsSeries {
    pub node_id: String,
    pub range: String,
    pub bucket_seconds: i64,
    pub points: Vec<MetricPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanwangPoint {
    pub ts: i64,
    pub avg_ms: Option<f64>,
    pub loss_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanwangSeries {
    pub node_id: String,
    pub range: String,
    pub bucket_seconds: i64,
    pub ct: Vec<SanwangPoint>,
    pub cu: Vec<SanwangPoint>,
    pub cm: Vec<SanwangPoint>,
    #[serde(default)]
    pub ct_v6: Vec<SanwangPoint>,
    #[serde(default)]
    pub cu_v6: Vec<SanwangPoint>,
    #[serde(default)]
    pub cm_v6: Vec<SanwangPoint>,
}

#[derive(Deserialize)]
pub struct MetricsQuery {
    pub range: Option<String>,
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_y, next_m) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_y, next_m, 1)
        .unwrap()
        .signed_duration_since(NaiveDate::from_ymd_opt(year, month, 1).unwrap())
        .num_days() as u32
}

pub fn billing_period_start(now: DateTime<Utc>, reset_day: Option<u8>) -> DateTime<Utc> {
    let target_day = u32::from(reset_day.unwrap_or(1).clamp(1, 31));
    let year = now.year();
    let month = now.month();
    let clamped_this_month = target_day.min(days_in_month(year, month));
    if now.day() >= clamped_this_month {
        Utc.with_ymd_and_hms(year, month, clamped_this_month, 0, 0, 0)
            .single()
            .unwrap()
    } else {
        let (prev_y, prev_m) = if month == 1 {
            (year - 1, 12)
        } else {
            (year, month - 1)
        };
        let clamped_prev = target_day.min(days_in_month(prev_y, prev_m));
        Utc.with_ymd_and_hms(prev_y, prev_m, clamped_prev, 0, 0, 0)
            .single()
            .unwrap()
    }
}

pub fn accumulate_counter_delta(prev_counter: u64, new_counter: u64) -> u64 {
    if prev_counter == 0 {
        0
    } else if new_counter >= prev_counter {
        new_counter - prev_counter
    } else {
        // Host or interface counter reset after reboot; count from 0
        new_counter
    }
}

pub async fn record_telemetry_sample(
    db: &SqlitePool,
    node_id: &str,
    metadata: &NodeMetadata,
    data: &Telemetry,
    now: DateTime<Utc>,
) -> anyhow::Result<()> {
    let ts = now.timestamp();
    let load1 = data.load_avg.map(|l| l[0]);

    sqlx::query(
        "INSERT INTO node_metrics_raw(
            node_id, ts, cpu_percent, mem_used, mem_total, disk_used, disk_total,
            net_rx_bps, net_tx_bps, net_rx_total, net_tx_total, load1, io_read, io_write
         ) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(node_id)
    .bind(ts)
    .bind(f64::from(data.cpu_percent))
    .bind(data.memory_used_bytes as i64)
    .bind(data.memory_total_bytes as i64)
    .bind(data.disk_used_bytes as i64)
    .bind(data.disk_total_bytes as i64)
    .bind(data.network_rx_bps as i64)
    .bind(data.network_tx_bps as i64)
    .bind(data.network_rx_bytes as i64)
    .bind(data.network_tx_bytes as i64)
    .bind(load1)
    .bind(data.disk_read_bps as i64)
    .bind(data.disk_write_bps as i64)
    .execute(db)
    .await?;

    // Incremental tiered rollups: 1m (60s), 5m (300s), 1h (3600s)
    for bucket_sec in [60i64, 300i64, 3600i64] {
        let bucket_ts = (ts / bucket_sec) * bucket_sec;
        sqlx::query(
            "INSERT INTO node_metrics_rollup(
                node_id, bucket_sec, bucket_ts, samples, cpu_avg, cpu_max,
                mem_used_avg, mem_total, disk_used_avg, disk_total,
                net_rx_bps_avg, net_tx_bps_avg,io_read,io_write,io_samples
             ) VALUES(?, ?, ?, 1, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1)
             ON CONFLICT(node_id, bucket_sec, bucket_ts) DO UPDATE SET
                cpu_avg = (cpu_avg * samples + excluded.cpu_avg) / (samples + 1),
                cpu_max = MAX(cpu_max, excluded.cpu_max),
                mem_used_avg = (mem_used_avg * samples + excluded.mem_used_avg) / (samples + 1),
                mem_total = excluded.mem_total,
                disk_used_avg = (disk_used_avg * samples + excluded.disk_used_avg) / (samples + 1),
                disk_total = excluded.disk_total,
                net_rx_bps_avg = (net_rx_bps_avg * samples + excluded.net_rx_bps_avg) / (samples + 1),
                net_tx_bps_avg = (net_tx_bps_avg * samples + excluded.net_tx_bps_avg) / (samples + 1),
                io_read = (COALESCE(io_read,0)*io_samples + excluded.io_read)/(io_samples+1),
                io_write = (COALESCE(io_write,0)*io_samples + excluded.io_write)/(io_samples+1),
                io_samples = io_samples+1,
                samples = samples + 1",
        )
        .bind(node_id)
        .bind(bucket_sec)
        .bind(bucket_ts)
        .bind(f64::from(data.cpu_percent))
        .bind(f64::from(data.cpu_percent))
        .bind(data.memory_used_bytes as i64)
        .bind(data.memory_total_bytes as i64)
        .bind(data.disk_used_bytes as i64)
        .bind(data.disk_total_bytes as i64)
        .bind(data.network_rx_bps as i64)
        .bind(data.network_tx_bps as i64)
        .bind(data.disk_read_bps as i64)
        .bind(data.disk_write_bps as i64)
        .execute(db)
        .await?;
    }

    // Monthly traffic accounting based on traffic_reset_day
    let period_start = billing_period_start(now, metadata.traffic_reset_day);
    let period_key = period_start.to_rfc3339();
    let existing: Option<(i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT rx_bytes, tx_bytes, last_rx_counter, last_tx_counter
         FROM node_traffic_monthly
         WHERE node_id = ? AND period_start = ?",
    )
    .bind(node_id)
    .bind(&period_key)
    .fetch_optional(db)
    .await?;

    let (rx_total, tx_total) = match existing {
        Some((rx_acc, tx_acc, last_rx, last_tx)) => {
            let rx_delta = accumulate_counter_delta(last_rx.max(0) as u64, data.network_rx_bytes);
            let tx_delta = accumulate_counter_delta(last_tx.max(0) as u64, data.network_tx_bytes);
            (
                (rx_acc.max(0) as u64).saturating_add(rx_delta),
                (tx_acc.max(0) as u64).saturating_add(tx_delta),
            )
        }
        None => (0, 0),
    };

    sqlx::query(
        "INSERT INTO node_traffic_monthly(
            node_id, period_start, rx_bytes, tx_bytes, last_rx_counter, last_tx_counter, updated_at
         ) VALUES(?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(node_id, period_start) DO UPDATE SET
            rx_bytes = excluded.rx_bytes,
            tx_bytes = excluded.tx_bytes,
            last_rx_counter = excluded.last_rx_counter,
            last_tx_counter = excluded.last_tx_counter,
            updated_at = excluded.updated_at",
    )
    .bind(node_id)
    .bind(&period_key)
    .bind(rx_total as i64)
    .bind(tx_total as i64)
    .bind(data.network_rx_bytes as i64)
    .bind(data.network_tx_bytes as i64)
    .bind(now.to_rfc3339())
    .execute(db)
    .await?;

    Ok(())
}

pub fn compute_accounted_traffic(
    rx: u64,
    tx: u64,
    rx_offset: u64,
    tx_offset: u64,
    total_offset: u64,
    traffic_mode: &str,
) -> (u64, u64, u64) {
    let cal_rx = rx.saturating_add(rx_offset);
    let cal_tx = tx.saturating_add(tx_offset);
    let base_total = match traffic_mode {
        "tx" => cal_tx,
        "rx" => cal_rx,
        "max" => cal_rx.max(cal_tx),
        _ => cal_rx.saturating_add(cal_tx),
    };
    let cal_total = base_total.saturating_add(total_offset);
    (cal_rx, cal_tx, cal_total)
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertTrafficCalibration {
    #[serde(default)]
    pub rx_offset_bytes: u64,
    #[serde(default)]
    pub tx_offset_bytes: u64,
    #[serde(default)]
    pub total_offset_bytes: u64,
}

pub async fn upsert_traffic_calibration(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<String>,
    Json(input): Json<UpsertTrafficCalibration>,
) -> Result<StatusCode, StatusCode> {
    if !valid_node_id(&id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let meta_row: Option<(String,)> = sqlx::query_as("SELECT metadata FROM nodes WHERE id = ?")
        .bind(&id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some((meta_json,)) = meta_row else {
        return Err(StatusCode::NOT_FOUND);
    };
    let meta: NodeMetadata = serde_json::from_str(&meta_json).unwrap_or_default();
    let now = Utc::now();
    let period_start = billing_period_start(now, meta.traffic_reset_day).to_rfc3339();
    if input.rx_offset_bytes == 0 && input.tx_offset_bytes == 0 && input.total_offset_bytes == 0 {
        sqlx::query("DELETE FROM node_traffic_calibration WHERE node_id = ? AND period_start = ?")
            .bind(&id)
            .bind(&period_start)
            .execute(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    } else {
        sqlx::query(
            "INSERT INTO node_traffic_calibration(node_id, period_start, rx_offset_bytes, tx_offset_bytes, total_offset_bytes, updated_at)
             VALUES(?, ?, ?, ?, ?, ?)
             ON CONFLICT(node_id, period_start) DO UPDATE SET
                rx_offset_bytes = excluded.rx_offset_bytes,
                tx_offset_bytes = excluded.tx_offset_bytes,
                total_offset_bytes = excluded.total_offset_bytes,
                updated_at = excluded.updated_at",
        )
        .bind(&id)
        .bind(&period_start)
        .bind(input.rx_offset_bytes.min(i64::MAX as u64) as i64)
        .bind(input.tx_offset_bytes.min(i64::MAX as u64) as i64)
        .bind(input.total_offset_bytes.min(i64::MAX as u64) as i64)
        .bind(now.to_rfc3339())
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    let _ = record_audit(
        &state.db,
        "admin",
        "node.traffic_calibration",
        &id,
        &peer.0,
        &format!(
            "rx_offset={} tx_offset={} total_offset={}",
            input.rx_offset_bytes, input.tx_offset_bytes, input.total_offset_bytes
        ),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn load_monthly_traffic_map(
    db: &SqlitePool,
    nodes_meta: &[(String, NodeMetadata)],
    now: DateTime<Utc>,
) -> anyhow::Result<HashMap<String, MonthlyTrafficSummary>> {
    let mut map = HashMap::new();
    let now_ts = now.timestamp();
    let seven_days_ago = now_ts - 7 * 86400;
    for (id, meta) in nodes_meta {
        let period_start = billing_period_start(now, meta.traffic_reset_day);
        let period_key = period_start.to_rfc3339();
        let row: Option<(i64, i64)> = sqlx::query_as(
            "SELECT rx_bytes, tx_bytes FROM node_traffic_monthly WHERE node_id = ? AND period_start = ?",
        )
        .bind(id)
        .bind(&period_key)
        .fetch_optional(db)
        .await?;
        let cal_row: Option<(i64, i64, i64)> = sqlx::query_as(
            "SELECT rx_offset_bytes, tx_offset_bytes, total_offset_bytes
             FROM node_traffic_calibration
             WHERE node_id = ? AND period_start = ?",
        )
        .bind(id)
        .bind(&period_key)
        .fetch_optional(db)
        .await
        .unwrap_or(None);

        let (rx_u, tx_u) = row
            .map(|(r, t)| (r.max(0) as u64, t.max(0) as u64))
            .unwrap_or((0, 0));
        let (rx_off, tx_off, tot_off) = cal_row
            .map(|(r, t, tot)| (r.max(0) as u64, t.max(0) as u64, tot.max(0) as u64))
            .unwrap_or((0, 0, 0));

        if row.is_none() && cal_row.is_none() {
            continue;
        }

        let (cal_rx, cal_tx, cal_total) = compute_accounted_traffic(
            rx_u,
            tx_u,
            rx_off,
            tx_off,
            tot_off,
            meta.traffic_mode.as_str(),
        );

        // 7-day daily average forecast ONLY when >= 3 distinct UTC days of hourly rollups exist
        let forecast_row: Option<(i64, i64, i64)> = sqlx::query_as(
            "SELECT COUNT(DISTINCT bucket_ts / 86400),
                    COALESCE(SUM(net_rx_bps_avg * 3600), 0),
                    COALESCE(SUM(net_tx_bps_avg * 3600), 0)
             FROM node_metrics_rollup
             WHERE node_id = ? AND bucket_sec = 3600 AND bucket_ts >= ?",
        )
        .bind(id)
        .bind(seven_days_ago)
        .fetch_optional(db)
        .await
        .unwrap_or(None);

        let (daily_avg_bytes, projected_exceeds_quota, projected_exhaust_date) =
            if let Some((days_count, rx_7d, tx_7d)) = forecast_row {
                if days_count >= 3 {
                    let rx_d = (rx_7d.max(0) as u64) / (days_count as u64);
                    let tx_d = (tx_7d.max(0) as u64) / (days_count as u64);
                    let daily_avg = match meta.traffic_mode.as_str() {
                        "tx" => tx_d,
                        "rx" => rx_d,
                        "max" => rx_d.max(tx_d),
                        _ => rx_d.saturating_add(tx_d),
                    };
                    let (exceeds, exhaust_date) = if let Some(quota) = meta.traffic_quota_bytes {
                        if quota > 0 && daily_avg > 0 {
                            let remaining = quota.saturating_sub(cal_total);
                            let days_to_exhaust = remaining / daily_avg;
                            let next_reset = billing_period_start(
                                period_start + chrono::Duration::days(32),
                                meta.traffic_reset_day,
                            );
                            let days_to_reset = (next_reset - now).num_days().max(0) as u64;
                            let will_exceed = cal_total >= quota || days_to_exhaust < days_to_reset;
                            let ex_date = (now.date_naive()
                                + chrono::Duration::days(days_to_exhaust.min(3650) as i64))
                            .format("%Y-%m-%d")
                            .to_string();
                            (Some(will_exceed), Some(ex_date))
                        } else {
                            (None, None)
                        }
                    } else {
                        (None, None)
                    };
                    (Some(daily_avg), exceeds, exhaust_date)
                } else {
                    (None, None, None)
                }
            } else {
                (None, None, None)
            };

        map.insert(
            id.clone(),
            MonthlyTrafficSummary {
                period_start,
                rx_bytes: rx_u,
                tx_bytes: tx_u,
                total_bytes: rx_u.saturating_add(tx_u),
                rx_offset_bytes: rx_off,
                tx_offset_bytes: tx_off,
                total_offset_bytes: tot_off,
                calibrated_rx_bytes: cal_rx,
                calibrated_tx_bytes: cal_tx,
                calibrated_total_bytes: cal_total,
                daily_avg_bytes,
                projected_exceeds_quota,
                projected_exhaust_date,
            },
        );
    }
    Ok(map)
}

async fn read_setting_i64(db: &SqlitePool, key: &str, default_val: i64) -> i64 {
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(default_val)
}

pub async fn cleanup_expired_metrics(db: &SqlitePool, now: DateTime<Utc>) -> anyhow::Result<u64> {
    let raw_hours = read_setting_i64(db, "retention_raw_hours", DEFAULT_RETENTION_RAW_HOURS).await;
    let m1_hours = read_setting_i64(db, "retention_1m_hours", DEFAULT_RETENTION_1M_HOURS).await;
    let m5_days = read_setting_i64(db, "retention_5m_days", DEFAULT_RETENTION_5M_DAYS).await;
    let h1_days = read_setting_i64(db, "retention_1h_days", DEFAULT_RETENTION_1H_DAYS).await;

    let now_ts = now.timestamp();
    let mut deleted = 0u64;
    deleted += sqlx::query("DELETE FROM node_metrics_raw WHERE ts < ?")
        .bind(now_ts - raw_hours * 3600)
        .execute(db)
        .await?
        .rows_affected();
    deleted +=
        sqlx::query("DELETE FROM node_metrics_rollup WHERE bucket_sec = 60 AND bucket_ts < ?")
            .bind(now_ts - m1_hours * 3600)
            .execute(db)
            .await?
            .rows_affected();
    deleted +=
        sqlx::query("DELETE FROM node_metrics_rollup WHERE bucket_sec = 300 AND bucket_ts < ?")
            .bind(now_ts - m5_days * 86400)
            .execute(db)
            .await?
            .rows_affected();
    deleted +=
        sqlx::query("DELETE FROM node_metrics_rollup WHERE bucket_sec = 3600 AND bucket_ts < ?")
            .bind(now_ts - h1_days * 86400)
            .execute(db)
            .await?
            .rows_affected();
    deleted += sqlx::query("DELETE FROM node_sanwang_raw WHERE ts < ?")
        .bind(now_ts - raw_hours * 3600)
        .execute(db)
        .await?
        .rows_affected();
    deleted += sqlx::query("DELETE FROM node_sanwang_hourly WHERE bucket_ts < ?")
        .bind(now_ts - h1_days * 86400)
        .execute(db)
        .await?
        .rows_affected();
    Ok(deleted)
}

pub async fn record_sanwang_sample(
    db: &SqlitePool,
    node_id: &str,
    sanwang: &SanwangTelemetry,
) -> anyhow::Result<()> {
    let mut carriers: Vec<(&str, &SanwangCarrierStat)> = Vec::new();
    if sanwang.available {
        if let Some(ref s) = sanwang.ct {
            carriers.push(("ct", s));
        }
        if let Some(ref s) = sanwang.cu {
            carriers.push(("cu", s));
        }
        if let Some(ref s) = sanwang.cm {
            carriers.push(("cm", s));
        }
    }
    if sanwang.v6_available {
        if let Some(ref s) = sanwang.ct_v6 {
            carriers.push(("ct_v6", s));
        }
        if let Some(ref s) = sanwang.cu_v6 {
            carriers.push(("cu_v6", s));
        }
        if let Some(ref s) = sanwang.cm_v6 {
            carriers.push(("cm_v6", s));
        }
    }
    for (carrier, stat) in carriers {
        let ts = stat.observed_at.timestamp();
        // Deduplicate repeated heartbeats carrying the same 60s probe snapshot
        let exists: Option<(i64,)> = sqlx::query_as(
            "SELECT 1 FROM node_sanwang_raw WHERE node_id = ? AND carrier = ? AND ts = ? LIMIT 1",
        )
        .bind(node_id)
        .bind(carrier)
        .bind(ts)
        .fetch_optional(db)
        .await?;
        if exists.is_some() {
            continue;
        }
        sqlx::query(
            "INSERT INTO node_sanwang_raw(node_id, carrier, ts, avg_ms, min_ms, max_ms, loss_percent)
             VALUES(?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(node_id)
        .bind(carrier)
        .bind(ts)
        .bind(stat.avg_ms)
        .bind(stat.min_ms)
        .bind(stat.max_ms)
        .bind(stat.loss_percent)
        .execute(db)
        .await?;

        let bucket_ts = (ts / 3600) * 3600;
        sqlx::query(
            "INSERT INTO node_sanwang_hourly(node_id, carrier, bucket_ts, samples, avg_ms, loss_avg)
             VALUES(?, ?, ?, 1, ?, ?)
             ON CONFLICT(node_id, carrier, bucket_ts) DO UPDATE SET
                avg_ms = CASE
                    WHEN excluded.avg_ms IS NULL THEN node_sanwang_hourly.avg_ms
                    WHEN node_sanwang_hourly.avg_ms IS NULL THEN excluded.avg_ms
                    ELSE (node_sanwang_hourly.avg_ms * node_sanwang_hourly.samples + excluded.avg_ms) / (node_sanwang_hourly.samples + 1)
                END,
                loss_avg = (node_sanwang_hourly.loss_avg * node_sanwang_hourly.samples + excluded.loss_avg) / (node_sanwang_hourly.samples + 1),
                samples = node_sanwang_hourly.samples + 1",
        )
        .bind(node_id)
        .bind(carrier)
        .bind(bucket_ts)
        .bind(stat.avg_ms)
        .bind(stat.loss_percent)
        .execute(db)
        .await?;
    }
    Ok(())
}

pub async fn get_node_sanwang(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<MetricsQuery>,
) -> Result<Json<SanwangSeries>, StatusCode> {
    if !valid_node_id(&id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let exists: Option<(String,)> = sqlx::query_as("SELECT id FROM nodes WHERE id = ?")
        .bind(&id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if exists.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }

    let range = query.range.as_deref().unwrap_or("24h");
    let now_ts = Utc::now().timestamp();
    let (span_sec, bucket_sec) = match range {
        "1h" => (3600, 0),
        "6h" => (6 * 3600i64, 0i64),
        "24h" => (24 * 3600, 0),
        "7d" => (7 * 86400, 3600),
        "30d" => (30 * 86400, 3600),
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let since = now_ts - span_sec;

    let mut ct = Vec::new();
    let mut cu = Vec::new();
    let mut cm = Vec::new();
    let mut ct_v6 = Vec::new();
    let mut cu_v6 = Vec::new();
    let mut cm_v6 = Vec::new();

    if bucket_sec == 0 {
        let rows = sqlx::query_as::<_, (String, i64, Option<f64>, f64)>(
            "SELECT carrier, ts, avg_ms, loss_percent
             FROM node_sanwang_raw
             WHERE node_id = ? AND ts >= ?
             ORDER BY ts ASC
             LIMIT 8640",
        )
        .bind(&id)
        .bind(since)
        .fetch_all(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        for (carrier, ts, avg_ms, loss_percent) in rows {
            let pt = SanwangPoint {
                ts,
                avg_ms,
                loss_percent,
            };
            match carrier.as_str() {
                "ct" => ct.push(pt),
                "cu" => cu.push(pt),
                "cm" => cm.push(pt),
                "ct_v6" => ct_v6.push(pt),
                "cu_v6" => cu_v6.push(pt),
                "cm_v6" => cm_v6.push(pt),
                _ => {}
            }
        }
    } else {
        let rows = sqlx::query_as::<_, (String, i64, Option<f64>, f64)>(
            "SELECT carrier, bucket_ts, avg_ms, loss_avg
             FROM node_sanwang_hourly
             WHERE node_id = ? AND bucket_ts >= ?
             ORDER BY bucket_ts ASC
             LIMIT 4320",
        )
        .bind(&id)
        .bind(since)
        .fetch_all(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        for (carrier, ts, avg_ms, loss_percent) in rows {
            let pt = SanwangPoint {
                ts,
                avg_ms,
                loss_percent,
            };
            match carrier.as_str() {
                "ct" => ct.push(pt),
                "cu" => cu.push(pt),
                "cm" => cm.push(pt),
                "ct_v6" => ct_v6.push(pt),
                "cu_v6" => cu_v6.push(pt),
                "cm_v6" => cm_v6.push(pt),
                _ => {}
            }
        }
    }

    Ok(Json(SanwangSeries {
        node_id: id,
        range: range.to_owned(),
        bucket_seconds: bucket_sec,
        ct,
        cu,
        cm,
        ct_v6,
        cu_v6,
        cm_v6,
    }))
}

pub async fn clear_sanwang_history(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let raw_deleted = sqlx::query("DELETE FROM node_sanwang_raw")
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .rows_affected();
    let hourly_deleted = sqlx::query("DELETE FROM node_sanwang_hourly")
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .rows_affected();
    let _ = record_audit(
        &state.db,
        "admin",
        "sanwang.history_clear",
        "all",
        &peer.0,
        &format!("cleared {raw_deleted} raw and {hourly_deleted} hourly sanwang rows"),
    )
    .await;
    Ok(Json(serde_json::json!({
        "raw_deleted": raw_deleted,
        "hourly_deleted": hourly_deleted
    })))
}

pub async fn get_node_metrics(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<MetricsQuery>,
) -> Result<Json<MetricsSeries>, StatusCode> {
    if !valid_node_id(&id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let exists: Option<(String,)> = sqlx::query_as("SELECT id FROM nodes WHERE id = ?")
        .bind(&id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if exists.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }

    let range = query.range.as_deref().unwrap_or("1h");
    let now_ts = Utc::now().timestamp();
    let (span_sec, bucket_sec) = match range {
        "1h" => (3600i64, 0i64),
        "6h" => (6 * 3600, 60),
        "24h" => (24 * 3600, 300),
        "7d" => (7 * 86400, 3600),
        "30d" => (30 * 86400, 3600),
        _ => return Err(StatusCode::BAD_REQUEST),
    };
    let since = now_ts - span_sec;

    let points = if bucket_sec == 0 {
        let rows = sqlx::query_as::<_, (i64, f64, i64, i64, i64, i64, i64, i64,Option<i64>,Option<i64>)>(
            "SELECT ts, cpu_percent, mem_used, mem_total, disk_used, disk_total, net_rx_bps, net_tx_bps,io_read,io_write
             FROM node_metrics_raw
             WHERE node_id = ? AND ts >= ?
             ORDER BY ts ASC
             LIMIT 720",
        )
        .bind(&id)
        .bind(since)
        .fetch_all(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        rows.into_iter()
            .map(
                |(ts, cpu, mem_u, mem_t, disk_u, disk_t, rx, tx, io_read, io_write)| MetricPoint {
                    io_read,
                    io_write,
                    ts,
                    cpu_percent: cpu,
                    cpu_max: cpu,
                    mem_used_bytes: mem_u.max(0) as u64,
                    mem_total_bytes: mem_t.max(0) as u64,
                    disk_used_bytes: disk_u.max(0) as u64,
                    disk_total_bytes: disk_t.max(0) as u64,
                    net_rx_bps: rx.max(0) as u64,
                    net_tx_bps: tx.max(0) as u64,
                },
            )
            .collect()
    } else {
        let rows = sqlx::query_as::<_, (i64, f64, f64, i64, i64, i64, i64, i64, i64,Option<i64>,Option<i64>)>(
            "SELECT bucket_ts, cpu_avg, cpu_max, mem_used_avg, mem_total, disk_used_avg, disk_total, net_rx_bps_avg, net_tx_bps_avg,io_read,io_write
             FROM node_metrics_rollup
             WHERE node_id = ? AND bucket_sec = ? AND bucket_ts >= ?
             ORDER BY bucket_ts ASC
             LIMIT 720",
        )
        .bind(&id)
        .bind(bucket_sec)
        .bind(since)
        .fetch_all(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        rows.into_iter()
            .map(
                |(
                    ts,
                    cpu_avg,
                    cpu_max,
                    mem_u,
                    mem_t,
                    disk_u,
                    disk_t,
                    rx,
                    tx,
                    io_read,
                    io_write,
                )| MetricPoint {
                    io_read,
                    io_write,
                    ts,
                    cpu_percent: cpu_avg,
                    cpu_max,
                    mem_used_bytes: mem_u.max(0) as u64,
                    mem_total_bytes: mem_t.max(0) as u64,
                    disk_used_bytes: disk_u.max(0) as u64,
                    disk_total_bytes: disk_t.max(0) as u64,
                    net_rx_bps: rx.max(0) as u64,
                    net_tx_bps: tx.max(0) as u64,
                },
            )
            .collect()
    };

    Ok(Json(MetricsSeries {
        node_id: id,
        range: range.to_owned(),
        bucket_seconds: bucket_sec,
        points,
    }))
}

/// Computes a 7-day linear growth forecast for disk exhaustion.
/// Returns `None` when fewer than 2 distinct UTC days exist or growth is non-positive
/// (never fabricates fake predictions).
pub fn compute_disk_forecast(
    samples: &[(i64, u64, u64)],
    now: DateTime<Utc>,
) -> Option<nodvanta_common::DiskForecast> {
    use std::collections::BTreeMap;
    if samples.len() < 2 {
        return None;
    }
    let mut daily: BTreeMap<i64, (f64, usize, u64)> = BTreeMap::new();
    for &(ts, used, total) in samples {
        if total == 0 {
            continue;
        }
        let day = ts.div_euclid(86_400);
        let entry = daily.entry(day).or_insert((0.0, 0, total));
        entry.0 += used as f64;
        entry.1 += 1;
        entry.2 = total;
    }
    if daily.len() < 2 {
        return None;
    }
    let pts: Vec<(f64, f64)> = daily
        .iter()
        .map(|(&day, &(sum_used, cnt, _))| (day as f64, sum_used / cnt as f64))
        .collect();
    let last_total = daily.values().last()?.2 as f64;
    let last_used = pts.last()?.1;
    let n = pts.len() as f64;
    let mean_x = pts.iter().map(|(x, _)| *x).sum::<f64>() / n;
    let mean_y = pts.iter().map(|(_, y)| *y).sum::<f64>() / n;
    let denom: f64 = pts.iter().map(|(x, _)| (x - mean_x).powi(2)).sum();
    if denom <= f64::EPSILON {
        return None;
    }
    let slope: f64 = pts
        .iter()
        .map(|(x, y)| (x - mean_x) * (y - mean_y))
        .sum::<f64>()
        / denom;
    if !slope.is_finite() || slope <= 1024.0 {
        return None;
    }
    let remaining = (last_total - last_used).max(0.0);
    let days_raw = remaining / slope;
    let days_until_full = if days_raw.is_finite() && days_raw <= 3650.0 {
        Some(days_raw.ceil() as i64)
    } else {
        None
    };
    let projected_full_date =
        days_until_full.map(|d| (now.date_naive() + chrono::Duration::days(d)).to_string());
    Some(nodvanta_common::DiskForecast {
        growth_bytes_per_day: slope,
        days_until_full,
        projected_full_date,
        sample_days: daily.len(),
    })
}

pub async fn load_disk_forecast_map(
    db: &SqlitePool,
    now: DateTime<Utc>,
) -> HashMap<String, nodvanta_common::DiskForecast> {
    let since = now.timestamp() - 7 * 86_400;
    let rows = sqlx::query_as::<_, (String, i64, i64, i64)>(
        "SELECT node_id, bucket_ts, disk_used_avg, disk_total
         FROM node_metrics_rollup
         WHERE bucket_sec = 3600 AND bucket_ts >= ?
         ORDER BY node_id, bucket_ts ASC",
    )
    .bind(since)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let mut grouped: HashMap<String, Vec<(i64, u64, u64)>> = HashMap::new();
    for (node_id, ts, used, total) in rows {
        grouped
            .entry(node_id)
            .or_default()
            .push((ts, used.max(0) as u64, total.max(0) as u64));
    }
    let mut out = HashMap::new();
    for (node_id, samples) in grouped {
        if let Some(fc) = compute_disk_forecast(&samples, now) {
            out.insert(node_id, fc);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_forecast_predicts_linear_growth_and_skips_insufficient_data() {
        let now = Utc.with_ymd_and_hms(2026, 12, 21, 12, 0, 0).unwrap();
        let day0 = (now - chrono::Duration::days(4)).timestamp();
        let gib = 1024u64 * 1024 * 1024;
        // 1 day only -> None
        assert!(compute_disk_forecast(&[(day0, 10 * gib, 50 * gib)], now).is_none());
        // Steady / shrinking -> None
        let flat = vec![
            (day0, 20 * gib, 50 * gib),
            (day0 + 86_400, 20 * gib, 50 * gib),
        ];
        assert!(compute_disk_forecast(&flat, now).is_none());
        // Growing 2 GiB/day: 30 -> 32 -> 34 -> 36 -> 38 out of 50 GiB => 12 GiB left => 6 days
        let growing = vec![
            (day0, 30 * gib, 50 * gib),
            (day0 + 86_400, 32 * gib, 50 * gib),
            (day0 + 2 * 86_400, 34 * gib, 50 * gib),
            (day0 + 3 * 86_400, 36 * gib, 50 * gib),
            (day0 + 4 * 86_400, 38 * gib, 50 * gib),
        ];
        let fc = compute_disk_forecast(&growing, now).unwrap();
        assert_eq!(fc.sample_days, 5);
        assert_eq!(fc.days_until_full, Some(6));
        assert_eq!(fc.projected_full_date.as_deref(), Some("2026-12-27"));
    }

    #[test]
    fn billing_period_handles_short_months_and_rollover() {
        // March 15 with reset_day=31 -> previous period started Feb 28 (non-leap 2026)
        let mar15 = Utc.with_ymd_and_hms(2026, 3, 15, 12, 0, 0).unwrap();
        let start = billing_period_start(mar15, Some(31));
        assert_eq!(start, Utc.with_ymd_and_hms(2026, 2, 28, 0, 0, 0).unwrap());

        // March 31 with reset_day=31 -> starts March 31
        let mar31 = Utc.with_ymd_and_hms(2026, 3, 31, 8, 0, 0).unwrap();
        let start2 = billing_period_start(mar31, Some(31));
        assert_eq!(start2, Utc.with_ymd_and_hms(2026, 3, 31, 0, 0, 0).unwrap());

        // Jan 5 with reset_day=10 -> previous year Dec 10
        let jan5 = Utc.with_ymd_and_hms(2026, 1, 5, 0, 0, 0).unwrap();
        let start3 = billing_period_start(jan5, Some(10));
        assert_eq!(start3, Utc.with_ymd_and_hms(2025, 12, 10, 0, 0, 0).unwrap());
    }

    #[test]
    fn counter_delta_handles_normal_increase_and_reboot_reset() {
        assert_eq!(accumulate_counter_delta(0, 5000), 0);
        assert_eq!(accumulate_counter_delta(5000, 8000), 3000);
        assert_eq!(accumulate_counter_delta(8000, 1200), 1200);
    }

    #[test]
    fn traffic_calibration_and_modes_compute_correctly() {
        // Both directions + split offset + total offset
        let (rx, tx, total) = compute_accounted_traffic(100, 200, 50, 100, 25, "both");
        assert_eq!((rx, tx, total), (150, 300, 475));

        // TX only
        let (_, _, tx_only) = compute_accounted_traffic(100, 200, 50, 100, 0, "tx");
        assert_eq!(tx_only, 300);

        // RX only
        let (_, _, rx_only) = compute_accounted_traffic(100, 200, 50, 100, 0, "rx");
        assert_eq!(rx_only, 150);

        // Max direction
        let (_, _, max_dir) = compute_accounted_traffic(100, 200, 50, 100, 10, "max");
        assert_eq!(max_dir, 310);
    }
}
