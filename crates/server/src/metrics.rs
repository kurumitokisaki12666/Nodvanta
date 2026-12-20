use crate::AppState;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Utc};
use nodvanta_common::{valid_node_id, MonthlyTrafficSummary, NodeMetadata, Telemetry};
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
            net_rx_bps, net_tx_bps, net_rx_total, net_tx_total, load1
         ) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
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
    .execute(db)
    .await?;

    // Incremental tiered rollups: 1m (60s), 5m (300s), 1h (3600s)
    for bucket_sec in [60i64, 300i64, 3600i64] {
        let bucket_ts = (ts / bucket_sec) * bucket_sec;
        sqlx::query(
            "INSERT INTO node_metrics_rollup(
                node_id, bucket_sec, bucket_ts, samples, cpu_avg, cpu_max,
                mem_used_avg, mem_total, disk_used_avg, disk_total,
                net_rx_bps_avg, net_tx_bps_avg
             ) VALUES(?, ?, ?, 1, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(node_id, bucket_sec, bucket_ts) DO UPDATE SET
                cpu_avg = (cpu_avg * samples + excluded.cpu_avg) / (samples + 1),
                cpu_max = MAX(cpu_max, excluded.cpu_max),
                mem_used_avg = (mem_used_avg * samples + excluded.mem_used_avg) / (samples + 1),
                mem_total = excluded.mem_total,
                disk_used_avg = (disk_used_avg * samples + excluded.disk_used_avg) / (samples + 1),
                disk_total = excluded.disk_total,
                net_rx_bps_avg = (net_rx_bps_avg * samples + excluded.net_rx_bps_avg) / (samples + 1),
                net_tx_bps_avg = (net_tx_bps_avg * samples + excluded.net_tx_bps_avg) / (samples + 1),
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

pub async fn load_monthly_traffic_map(
    db: &SqlitePool,
    nodes_meta: &[(String, NodeMetadata)],
    now: DateTime<Utc>,
) -> anyhow::Result<HashMap<String, MonthlyTrafficSummary>> {
    let mut map = HashMap::new();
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
        if let Some((rx, tx)) = row {
            let rx_u = rx.max(0) as u64;
            let tx_u = tx.max(0) as u64;
            map.insert(
                id.clone(),
                MonthlyTrafficSummary {
                    period_start,
                    rx_bytes: rx_u,
                    tx_bytes: tx_u,
                    total_bytes: rx_u.saturating_add(tx_u),
                },
            );
        }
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
    Ok(deleted)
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
        let rows = sqlx::query_as::<_, (i64, f64, i64, i64, i64, i64, i64, i64)>(
            "SELECT ts, cpu_percent, mem_used, mem_total, disk_used, disk_total, net_rx_bps, net_tx_bps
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
                |(ts, cpu, mem_u, mem_t, disk_u, disk_t, rx, tx)| MetricPoint {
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
        let rows = sqlx::query_as::<_, (i64, f64, f64, i64, i64, i64, i64, i64, i64)>(
            "SELECT bucket_ts, cpu_avg, cpu_max, mem_used_avg, mem_total, disk_used_avg, disk_total, net_rx_bps_avg, net_tx_bps_avg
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
                |(ts, cpu_avg, cpu_max, mem_u, mem_t, disk_u, disk_t, rx, tx)| MetricPoint {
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
