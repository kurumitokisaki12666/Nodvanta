use crate::{
    metrics,
    notify::{dispatch_to_all_enabled_channels, NotificationMessage},
    record_audit, AppState, PeerIp,
};
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use nodvanta_common::{valid_node_id, NodeMetadata, Telemetry};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::HashMap;

pub const DEFAULT_HEARTBEAT_INTERVAL_SEC: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeLiveness {
    Pending,
    Online,
    Suspected,
    Offline,
}

impl NodeLiveness {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Online => "online",
            Self::Suspected => "suspected",
            Self::Offline => "offline",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "online" => Self::Online,
            "suspected" => Self::Suspected,
            "offline" => Self::Offline,
            _ => Self::Pending,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LivenessTransition {
    BecameOffline,
    Recovered,
}

/// Debounced offline state machine based on heartbeat interval:
/// - elapsed <= 2 * interval => Online (if previously Offline -> Recovered)
/// - 2 * interval < elapsed <= 3 * interval => Suspected (debounce window)
/// - elapsed > 3 * interval => Offline (if previously not Offline -> BecameOffline)
pub fn evaluate_node_liveness(
    prev: NodeLiveness,
    last_seen_ts: Option<i64>,
    now_ts: i64,
    interval_sec: i64,
) -> (NodeLiveness, Option<LivenessTransition>) {
    let Some(seen) = last_seen_ts else {
        return (NodeLiveness::Pending, None);
    };
    let interval = interval_sec.max(5);
    let elapsed = (now_ts - seen).max(0);
    if elapsed <= interval * 2 {
        let transition = if prev == NodeLiveness::Offline {
            Some(LivenessTransition::Recovered)
        } else {
            None
        };
        (NodeLiveness::Online, transition)
    } else if elapsed <= interval * 3 {
        // Stay offline if already offline; otherwise debounce in suspected state
        if prev == NodeLiveness::Offline {
            (NodeLiveness::Offline, None)
        } else {
            (NodeLiveness::Suspected, None)
        }
    } else {
        let transition = if prev != NodeLiveness::Offline {
            Some(LivenessTransition::BecameOffline)
        } else {
            None
        };
        (NodeLiveness::Offline, transition)
    }
}

pub fn days_until_expiry(expires_on: &str, today: NaiveDate) -> Option<i64> {
    let date = NaiveDate::parse_from_str(expires_on, "%Y-%m-%d").ok()?;
    Some(date.signed_duration_since(today).num_days())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertRule {
    pub id: i64,
    pub name: String,
    pub metric: String,
    pub node_id: Option<String>,
    pub threshold: f64,
    pub duration_sec: i64,
    pub cooldown_sec: i64,
    pub enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertAlertRule {
    pub name: String,
    pub metric: String,
    pub node_id: Option<String>,
    #[serde(default)]
    pub threshold: f64,
    #[serde(default)]
    pub duration_sec: i64,
    #[serde(default = "default_cooldown")]
    pub cooldown_sec: i64,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_cooldown() -> i64 {
    300
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertEvent {
    pub id: i64,
    pub rule_id: Option<i64>,
    pub rule_name: String,
    pub metric: String,
    pub target_key: String,
    pub status: String,
    pub severity: String,
    pub message: String,
    pub triggered_at: String,
    pub resolved_at: Option<String>,
    pub acknowledged_at: Option<String>,
    pub silenced_until: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SilenceRequest {
    pub hours: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertSummary {
    pub active_count: i64,
    pub firing_count: i64,
    pub acknowledged_count: i64,
}

fn validate_rule(input: &UpsertAlertRule) -> Result<(), &'static str> {
    if input.name.trim().is_empty()
        || input.name.len() > 120
        || input.name.chars().any(char::is_control)
    {
        return Err("name");
    }
    if !matches!(
        input.metric.as_str(),
        "offline"
            | "cpu_high"
            | "memory_high"
            | "disk_high"
            | "disk_forecast_days"
            | "traffic_quota"
            | "expiry_soon"
            | "ip_change"
            | "sanwang_ct_latency"
            | "sanwang_cu_latency"
            | "sanwang_cm_latency"
            | "sanwang_any_latency"
            | "sanwang_ct_loss"
            | "sanwang_cu_loss"
            | "sanwang_cm_loss"
            | "sanwang_any_loss"
    ) {
        return Err("metric");
    }
    if let Some(ref node_id) = input.node_id {
        if !node_id.is_empty() && !valid_node_id(node_id) {
            return Err("node_id");
        }
    }
    if !input.threshold.is_finite() || input.threshold < -1.0 || input.threshold > 10_000.0 {
        return Err("threshold");
    }
    if input.duration_sec < 0 || input.duration_sec > 86_400 {
        return Err("duration_sec");
    }
    if input.cooldown_sec < 0 || input.cooldown_sec > 86_400 * 7 {
        return Err("cooldown_sec");
    }
    Ok(())
}

pub async fn load_node_statuses(db: &SqlitePool) -> HashMap<String, String> {
    sqlx::query_as::<_, (String, String)>("SELECT node_id, status FROM node_runtime_state")
        .fetch_all(db)
        .await
        .unwrap_or_default()
        .into_iter()
        .collect()
}

pub async fn mark_node_online_on_heartbeat(
    db: &SqlitePool,
    node_id: &str,
    now: DateTime<Utc>,
) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO node_runtime_state(node_id, status, suspected_since, offline_since, updated_at)
         VALUES(?, 'online', NULL, NULL, ?)
         ON CONFLICT(node_id) DO UPDATE SET
            status = 'online',
            suspected_since = NULL,
            offline_since = NULL,
            updated_at = excluded.updated_at",
    )
    .bind(node_id)
    .bind(now.to_rfc3339())
    .execute(db)
    .await?;
    Ok(())
}

pub async fn check_and_alert_ip_change(
    db: &SqlitePool,
    node_id: &str,
    node_name: &str,
    new_ipv4: Option<&str>,
    new_ipv6: Option<&str>,
    now: DateTime<Utc>,
) -> anyhow::Result<()> {
    let clean_v4 = new_ipv4.map(str::trim).filter(|s| !s.is_empty());
    let clean_v6 = new_ipv6.map(str::trim).filter(|s| !s.is_empty());

    let prev: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT last_ipv4, last_ipv6 FROM node_ip_state WHERE node_id = ?")
            .bind(node_id)
            .fetch_optional(db)
            .await?;

    let mut changes = Vec::new();
    if let Some((prev_v4, prev_v6)) = &prev {
        if let (Some(old), Some(cur)) = (prev_v4.as_deref(), clean_v4) {
            if old != cur {
                changes.push(format!("IPv4: {old} -> {cur}"));
            }
        }
        if let (Some(old), Some(cur)) = (prev_v6.as_deref(), clean_v6) {
            if old != cur {
                changes.push(format!("IPv6: {old} -> {cur}"));
            }
        }
    }

    let next_v4 = clean_v4
        .map(str::to_owned)
        .or_else(|| prev.as_ref().and_then(|p| p.0.clone()));
    let next_v6 = clean_v6
        .map(str::to_owned)
        .or_else(|| prev.as_ref().and_then(|p| p.1.clone()));

    sqlx::query(
        "INSERT INTO node_ip_state(node_id, last_ipv4, last_ipv6, updated_at)
         VALUES(?, ?, ?, ?)
         ON CONFLICT(node_id) DO UPDATE SET
            last_ipv4 = excluded.last_ipv4,
            last_ipv6 = excluded.last_ipv6,
            updated_at = excluded.updated_at",
    )
    .bind(node_id)
    .bind(&next_v4)
    .bind(&next_v6)
    .bind(now.to_rfc3339())
    .execute(db)
    .await?;

    if changes.is_empty() {
        return Ok(());
    }
    let detail = changes.join(" | ");
    let _ = crate::record_audit(db, "system", "node.ip_change", node_id, "", &detail).await;

    let rules = sqlx::query_as::<_, (i64, String, Option<String>)>(
        "SELECT id, name, node_id FROM alert_rules WHERE enabled = 1 AND metric = 'ip_change'",
    )
    .fetch_all(db)
    .await?;

    for (_rule_id, rule_name, rule_node) in rules {
        if let Some(ref target_node) = rule_node {
            if !target_node.is_empty() && target_node != node_id {
                continue;
            }
        }
        let target_key = format!("ip_change:{node_id}:{}", now.timestamp());
        let label = if node_name.is_empty() {
            node_id
        } else {
            node_name
        };
        let _ = trigger_external_alert(
            db,
            &rule_name,
            "ip_change",
            &target_key,
            &format!("Node '{label}' ({node_id}) IP changed: {detail}"),
        )
        .await;
    }
    Ok(())
}

pub async fn evaluate_all_alerts(
    db: &SqlitePool,
    now: DateTime<Utc>,
    interval_sec: i64,
) -> anyhow::Result<()> {
    let now_ts = now.timestamp();
    let now_str = now.to_rfc3339();
    let today = now.date_naive();

    let node_rows = sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        "SELECT id, metadata, payload, last_seen FROM nodes ORDER BY id",
    )
    .fetch_all(db)
    .await?;

    let prev_states: HashMap<String, String> = load_node_statuses(db).await;

    let mut node_data: Vec<(String, NodeMetadata, Option<Telemetry>, NodeLiveness)> =
        Vec::with_capacity(node_rows.len());
    let mut meta_pairs = Vec::with_capacity(node_rows.len());

    for (id, meta_json, payload_json, last_seen_str) in node_rows {
        let meta: NodeMetadata = serde_json::from_str(&meta_json).unwrap_or_default();
        let telemetry: Option<Telemetry> = payload_json
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok());
        let last_seen_ts = last_seen_str
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.timestamp());

        let prev = prev_states
            .get(&id)
            .map(|s| NodeLiveness::parse(s))
            .unwrap_or(NodeLiveness::Pending);
        let (next_status, _transition) =
            evaluate_node_liveness(prev, last_seen_ts, now_ts, interval_sec);

        let suspected_since = if next_status == NodeLiveness::Suspected {
            Some(now_ts)
        } else {
            None
        };
        let offline_since = if next_status == NodeLiveness::Offline {
            Some(now_ts)
        } else {
            None
        };

        sqlx::query(
            "INSERT INTO node_runtime_state(node_id, status, suspected_since, offline_since, updated_at)
             VALUES(?, ?, ?, ?, ?)
             ON CONFLICT(node_id) DO UPDATE SET
                status = excluded.status,
                suspected_since = COALESCE(node_runtime_state.suspected_since, excluded.suspected_since),
                offline_since = COALESCE(node_runtime_state.offline_since, excluded.offline_since),
                updated_at = excluded.updated_at",
        )
        .bind(&id)
        .bind(next_status.as_str())
        .bind(suspected_since)
        .bind(offline_since)
        .bind(&now_str)
        .execute(db)
        .await?;

        if next_status == NodeLiveness::Online {
            let _ = sqlx::query(
                "UPDATE node_runtime_state SET suspected_since = NULL, offline_since = NULL WHERE node_id = ?",
            )
            .bind(&id)
            .execute(db)
            .await;
        }

        meta_pairs.push((id.clone(), meta.clone()));
        node_data.push((id, meta, telemetry, next_status));
    }

    let traffic_map = metrics::load_monthly_traffic_map(db, &meta_pairs, now)
        .await
        .unwrap_or_default();

    let rules = sqlx::query_as::<_, (i64, String, String, Option<String>, f64, i64, i64)>(
        "SELECT id, name, metric, node_id, threshold, duration_sec, cooldown_sec
         FROM alert_rules WHERE enabled = 1 ORDER BY id ASC",
    )
    .fetch_all(db)
    .await?;

    for (rule_id, rule_name, metric, scope_node, threshold, duration_sec, cooldown_sec) in rules {
        for (node_id, meta, telemetry, liveness) in &node_data {
            if let Some(ref target_node) = scope_node {
                if !target_node.is_empty() && target_node != node_id {
                    continue;
                }
            }
            // Suppress alerts while node is inside an active maintenance window
            if meta
                .maintenance_until
                .as_deref()
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .is_some_and(|dt| dt.with_timezone(&Utc) > now)
            {
                continue;
            }

            let breach_msg: Option<String> = match metric.as_str() {
                "offline" => {
                    if *liveness == NodeLiveness::Offline {
                        Some(format!("Node '{}' is offline.", node_id))
                    } else {
                        None
                    }
                }
                "cpu_high" => telemetry.as_ref().and_then(|t| {
                    if *liveness == NodeLiveness::Online && f64::from(t.cpu_percent) >= threshold {
                        Some(format!(
                            "Node '{}' CPU is {:.1}% (threshold {:.1}%).",
                            node_id, t.cpu_percent, threshold
                        ))
                    } else {
                        None
                    }
                }),
                "memory_high" => telemetry.as_ref().and_then(|t| {
                    if *liveness == NodeLiveness::Online && t.memory_total_bytes > 0 {
                        let pct =
                            (t.memory_used_bytes as f64 / t.memory_total_bytes as f64) * 100.0;
                        if pct >= threshold {
                            return Some(format!(
                                "Node '{}' memory is {:.1}% (threshold {:.1}%).",
                                node_id, pct, threshold
                            ));
                        }
                    }
                    None
                }),
                "disk_high" => telemetry.as_ref().and_then(|t| {
                    if *liveness == NodeLiveness::Online && t.disk_total_bytes > 0 {
                        let pct = (t.disk_used_bytes as f64 / t.disk_total_bytes as f64) * 100.0;
                        if pct >= threshold {
                            return Some(format!(
                                "Node '{}' disk is {:.1}% (threshold {:.1}%).",
                                node_id, pct, threshold
                            ));
                        }
                    }
                    None
                }),
                "disk_forecast_days" => {
                    if *liveness == NodeLiveness::Online {
                        let forecast_map = crate::metrics::load_disk_forecast_map(db, now).await;
                        forecast_map.get(node_id).and_then(|fc| {
                            let days = fc.days_until_full?;
                            if days as f64 <= threshold {
                                Some(format!(
                                    "Node '{}' disk is projected to fill in {} days (threshold <= {} days, growth {:.1} MB/day).",
                                    node_id,
                                    days,
                                    threshold as i64,
                                    fc.growth_bytes_per_day / (1024.0 * 1024.0)
                                ))
                            } else {
                                None
                            }
                        })
                    } else {
                        None
                    }
                }
                "traffic_quota" => {
                    if let (Some(quota), Some(used)) =
                        (meta.traffic_quota_bytes, traffic_map.get(node_id))
                    {
                        if quota > 0 {
                            let effective_used = if used.calibrated_total_bytes > 0 {
                                used.calibrated_total_bytes
                            } else {
                                used.total_bytes
                            };
                            let pct = (effective_used as f64 / quota as f64) * 100.0;
                            if pct >= threshold {
                                Some(format!(
                                    "Node '{}' monthly traffic reached {:.1}% of quota (threshold {:.1}%).",
                                    node_id, pct, threshold
                                ))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }
                "expiry_soon" => meta.expires_on.as_deref().and_then(|exp| {
                    let days = days_until_expiry(exp, today)?;
                    if days as f64 <= threshold {
                        Some(format!(
                            "Node '{}' expires on {} ({} days remaining, threshold {} days).",
                            node_id, exp, days, threshold as i64
                        ))
                    } else {
                        None
                    }
                }),
                "sanwang_ct_latency"
                | "sanwang_cu_latency"
                | "sanwang_cm_latency"
                | "sanwang_any_latency" => telemetry.as_ref().and_then(|t| {
                    if *liveness != NodeLiveness::Online {
                        return None;
                    }
                    let sw = t.sanwang.as_ref()?;
                    if !sw.available {
                        return None;
                    }
                    let mode_label = sw.mode.to_ascii_uppercase();
                    let candidates: [(&str, Option<&nodvanta_common::SanwangCarrierStat>); 3] =
                        match metric.as_str() {
                            "sanwang_ct_latency" => {
                                [("电信", sw.ct.as_ref()), ("", None), ("", None)]
                            }
                            "sanwang_cu_latency" => {
                                [("联通", sw.cu.as_ref()), ("", None), ("", None)]
                            }
                            "sanwang_cm_latency" => {
                                [("移动", sw.cm.as_ref()), ("", None), ("", None)]
                            }
                            _ => [
                                ("电信", sw.ct.as_ref()),
                                ("联通", sw.cu.as_ref()),
                                ("移动", sw.cm.as_ref()),
                            ],
                        };
                    for (label, stat_opt) in candidates {
                        if let Some(stat) = stat_opt {
                            if let Some(avg) = stat.avg_ms {
                                if avg > threshold {
                                    return Some(format!(
                                        "Node '{}' {} {} latency is {:.1}ms (threshold > {:.1}ms).",
                                        node_id, label, mode_label, avg, threshold
                                    ));
                                }
                            }
                        }
                    }
                    None
                }),
                "sanwang_ct_loss" | "sanwang_cu_loss" | "sanwang_cm_loss" | "sanwang_any_loss" => {
                    if *liveness != NodeLiveness::Online {
                        None
                    } else if telemetry
                        .as_ref()
                        .and_then(|t| t.sanwang.as_ref())
                        .is_some_and(|sw| sw.available)
                    {
                        let roll_map = crate::status::load_node_sanwang_rolling_5m(
                            db,
                            node_id,
                            now.timestamp(),
                        )
                        .await;
                        let sw = telemetry.as_ref().unwrap().sanwang.as_ref().unwrap();
                        let min_samples = if duration_sec >= 120 { 3 } else { 1 };
                        let candidates: [(&str, &str, Option<&nodvanta_common::SanwangCarrierStat>);
                            3] = match metric.as_str() {
                            "sanwang_ct_loss" => [
                                ("ct", "电信", sw.ct.as_ref()),
                                ("", "", None),
                                ("", "", None),
                            ],
                            "sanwang_cu_loss" => [
                                ("cu", "联通", sw.cu.as_ref()),
                                ("", "", None),
                                ("", "", None),
                            ],
                            "sanwang_cm_loss" => [
                                ("cm", "移动", sw.cm.as_ref()),
                                ("", "", None),
                                ("", "", None),
                            ],
                            _ => [
                                ("ct", "电信", sw.ct.as_ref()),
                                ("cu", "联通", sw.cu.as_ref()),
                                ("cm", "移动", sw.cm.as_ref()),
                            ],
                        };
                        let mut found = None;
                        for (key, label, stat_opt) in candidates {
                            if let Some(stat) = stat_opt {
                                if let Some(roll) = roll_map.get(key) {
                                    if roll.samples >= min_samples && roll.loss_percent > threshold
                                    {
                                        found = Some(format!(
                                            "Node '{}' {} 5分钟滚动丢包率 {:.1}%（样本 {} 轮，当前单轮 {:.1}%，阈值 > {:.1}%）。",
                                            node_id,
                                            label,
                                            roll.loss_percent,
                                            roll.samples,
                                            stat.loss_percent,
                                            threshold
                                        ));
                                        break;
                                    }
                                }
                            }
                        }
                        found
                    } else {
                        None
                    }
                }
                _ => None,
            };

            let target_key = format!("node:{node_id}");
            process_rule_condition(
                db,
                rule_id,
                &rule_name,
                &metric,
                &target_key,
                duration_sec,
                cooldown_sec,
                breach_msg,
                now,
            )
            .await?;
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn process_rule_condition(
    db: &SqlitePool,
    rule_id: i64,
    rule_name: &str,
    metric: &str,
    target_key: &str,
    duration_sec: i64,
    cooldown_sec: i64,
    breach_msg: Option<String>,
    now: DateTime<Utc>,
) -> anyhow::Result<()> {
    let now_ts = now.timestamp();
    let now_str = now.to_rfc3339();

    if let Some(message) = breach_msg {
        // Track breach duration
        let existing_breach: Option<(i64,)> = sqlx::query_as(
            "SELECT breach_started_at FROM alert_rule_breaches WHERE rule_id = ? AND target_key = ?",
        )
        .bind(rule_id)
        .bind(target_key)
        .fetch_optional(db)
        .await?;

        let started_at = match existing_breach {
            Some((ts,)) => ts,
            None => {
                sqlx::query(
                    "INSERT INTO alert_rule_breaches(rule_id, target_key, breach_started_at) VALUES(?, ?, ?)",
                )
                .bind(rule_id)
                .bind(target_key)
                .bind(now_ts)
                .execute(db)
                .await?;
                now_ts
            }
        };

        if now_ts - started_at < duration_sec {
            return Ok(());
        }

        // Check if an active (firing/acknowledged) event already exists (deduplication)
        let active: Option<(i64, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT id, silenced_until, last_notified_at
             FROM alert_events
             WHERE rule_id = ? AND target_key = ? AND status IN ('firing', 'acknowledged')
             ORDER BY id DESC LIMIT 1",
        )
        .bind(rule_id)
        .bind(target_key)
        .fetch_optional(db)
        .await?;

        match active {
            Some((event_id, silenced_until, last_notified_at)) => {
                let is_silenced = silenced_until
                    .as_deref()
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .is_some_and(|until| until.with_timezone(&Utc) > now);
                if is_silenced {
                    return Ok(());
                }
                let in_cooldown = last_notified_at
                    .as_deref()
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .is_some_and(|last| {
                        (now - last.with_timezone(&Utc)).num_seconds() < cooldown_sec
                    });
                if !in_cooldown && cooldown_sec > 0 {
                    // Keep message updated without spamming
                    let _ = sqlx::query("UPDATE alert_events SET message = ? WHERE id = ?")
                        .bind(&message)
                        .bind(event_id)
                        .execute(db)
                        .await;
                }
            }
            None => {
                // Respect cooldown since last resolved event if recently flapped
                let recent_resolved: Option<(Option<String>,)> = sqlx::query_as(
                    "SELECT last_notified_at FROM alert_events
                     WHERE rule_id = ? AND target_key = ? AND status = 'resolved'
                     ORDER BY id DESC LIMIT 1",
                )
                .bind(rule_id)
                .bind(target_key)
                .fetch_optional(db)
                .await?;
                let skip_notify = recent_resolved
                    .and_then(|(s,)| s)
                    .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                    .is_some_and(|last| {
                        (now - last.with_timezone(&Utc)).num_seconds() < cooldown_sec
                    });

                let res = sqlx::query(
                    "INSERT INTO alert_events(
                        rule_id, rule_name, metric, target_key, status, severity, message, triggered_at, last_notified_at
                     ) VALUES(?, ?, ?, ?, 'firing', 'warning', ?, ?, ?)",
                )
                .bind(rule_id)
                .bind(rule_name)
                .bind(metric)
                .bind(target_key)
                .bind(&message)
                .bind(&now_str)
                .bind(if skip_notify { None } else { Some(&now_str) })
                .execute(db)
                .await?;
                let event_id = res.last_insert_rowid();

                if !skip_notify {
                    let msg = NotificationMessage {
                        event_type: "alert.firing".into(),
                        rule_name: rule_name.to_owned(),
                        metric: metric.to_owned(),
                        target: target_key.to_owned(),
                        status: "firing".into(),
                        message,
                        timestamp: now_str,
                    };
                    let _ = dispatch_to_all_enabled_channels(db, Some(event_id), &msg).await;
                }
            }
        }
    } else {
        // Condition cleared: remove breach state and resolve any active event with recovery notification
        let _ = sqlx::query("DELETE FROM alert_rule_breaches WHERE rule_id = ? AND target_key = ?")
            .bind(rule_id)
            .bind(target_key)
            .execute(db)
            .await;

        let active_events = sqlx::query_as::<_, (i64, Option<String>)>(
            "SELECT id, silenced_until FROM alert_events
             WHERE rule_id = ? AND target_key = ? AND status IN ('firing', 'acknowledged')",
        )
        .bind(rule_id)
        .bind(target_key)
        .fetch_all(db)
        .await?;

        for (event_id, silenced_until) in active_events {
            sqlx::query(
                "UPDATE alert_events SET status = 'resolved', resolved_at = ? WHERE id = ?",
            )
            .bind(&now_str)
            .bind(event_id)
            .execute(db)
            .await?;

            let is_silenced = silenced_until
                .as_deref()
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .is_some_and(|until| until.with_timezone(&Utc) > now);
            if !is_silenced {
                let msg = NotificationMessage {
                    event_type: "alert.resolved".into(),
                    rule_name: rule_name.to_owned(),
                    metric: metric.to_owned(),
                    target: target_key.to_owned(),
                    status: "resolved".into(),
                    message: format!("Resolved: {} on {}", rule_name, target_key),
                    timestamp: now_str.clone(),
                };
                let _ = dispatch_to_all_enabled_channels(db, Some(event_id), &msg).await;
            }
        }
    }

    Ok(())
}

pub async fn trigger_external_alert(
    db: &SqlitePool,
    rule_name: &str,
    metric: &str,
    target_key: &str,
    message: &str,
) -> anyhow::Result<()> {
    let now_str = Utc::now().to_rfc3339();
    let active: Option<(i64,)> = sqlx::query_as(
        "SELECT id FROM alert_events
         WHERE rule_id IS NULL AND metric = ? AND target_key = ? AND status IN ('firing', 'acknowledged')
         LIMIT 1",
    )
    .bind(metric)
    .bind(target_key)
    .fetch_optional(db)
    .await?;

    if active.is_some() {
        return Ok(());
    }

    let res = sqlx::query(
        "INSERT INTO alert_events(
            rule_id, rule_name, metric, target_key, status, severity, message, triggered_at, last_notified_at
         ) VALUES(NULL, ?, ?, ?, 'firing', ?, ?, ?, ?)",
    )
    .bind(rule_name)
    .bind(metric)
    .bind(target_key)
.bind(if metric=="locations.all"{"critical"}else{"warning"})
.bind(message)
    .bind(&now_str)
    .bind(&now_str)
    .execute(db)
    .await?;
    let event_id = res.last_insert_rowid();

    let msg = NotificationMessage {
        event_type: "alert.firing".into(),
        rule_name: rule_name.to_owned(),
        metric: metric.to_owned(),
        target: target_key.to_owned(),
        status: "firing".into(),
        message: message.to_owned(),
        timestamp: now_str,
    };
    let _ = dispatch_to_all_enabled_channels(db, Some(event_id), &msg).await;
    Ok(())
}

pub async fn resolve_external_alert(
    db: &SqlitePool,
    rule_name: &str,
    metric: &str,
    target_key: &str,
) -> anyhow::Result<()> {
    let now_str = Utc::now().to_rfc3339();
    let active = sqlx::query_as::<_, (i64,)>(
        "SELECT id FROM alert_events
         WHERE rule_id IS NULL AND metric = ? AND target_key = ? AND status IN ('firing', 'acknowledged')",
    )
    .bind(metric)
    .bind(target_key)
    .fetch_all(db)
    .await?;

    for (event_id,) in active {
        sqlx::query("UPDATE alert_events SET status = 'resolved', resolved_at = ? WHERE id = ?")
            .bind(&now_str)
            .bind(event_id)
            .execute(db)
            .await?;

        let msg = NotificationMessage {
            event_type: "alert.resolved".into(),
            rule_name: rule_name.to_owned(),
            metric: metric.to_owned(),
            target: target_key.to_owned(),
            status: "resolved".into(),
            message: format!("Resolved: {} ({})", rule_name, target_key),
            timestamp: now_str.clone(),
        };
        let _ = dispatch_to_all_enabled_channels(db, Some(event_id), &msg).await;
    }
    Ok(())
}

pub async fn list_rules(State(state): State<AppState>) -> Result<Json<Vec<AlertRule>>, StatusCode> {
    let rows = sqlx::query_as::<_, (i64, String, String, Option<String>, f64, i64, i64, i64, String, String)>(
        "SELECT id, name, metric, node_id, threshold, duration_sec, cooldown_sec, enabled, created_at, updated_at
         FROM alert_rules ORDER BY id ASC",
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
                    metric,
                    node_id,
                    threshold,
                    duration_sec,
                    cooldown_sec,
                    enabled,
                    created_at,
                    updated_at,
                )| {
                    AlertRule {
                        id,
                        name,
                        metric,
                        node_id,
                        threshold,
                        duration_sec,
                        cooldown_sec,
                        enabled: enabled != 0,
                        created_at,
                        updated_at,
                    }
                },
            )
            .collect(),
    ))
}

pub async fn create_rule(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<UpsertAlertRule>,
) -> Result<(StatusCode, Json<AlertRule>), StatusCode> {
    if validate_rule(&input).is_err() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now().to_rfc3339();
    let scope = input.node_id.filter(|s| !s.is_empty());
    let res = sqlx::query(
        "INSERT INTO alert_rules(name, metric, node_id, threshold, duration_sec, cooldown_sec, enabled, created_at, updated_at)
         VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&input.name)
    .bind(&input.metric)
    .bind(&scope)
    .bind(input.threshold)
    .bind(input.duration_sec)
    .bind(input.cooldown_sec)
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
        "alert_rule.create",
        &id.to_string(),
        &peer.0,
        &format!("{} ({})", input.name, input.metric),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(AlertRule {
            id,
            name: input.name,
            metric: input.metric,
            node_id: scope,
            threshold: input.threshold,
            duration_sec: input.duration_sec,
            cooldown_sec: input.cooldown_sec,
            enabled: input.enabled,
            created_at: now.clone(),
            updated_at: now,
        }),
    ))
}

pub async fn update_rule(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<i64>,
    Json(input): Json<UpsertAlertRule>,
) -> Result<StatusCode, StatusCode> {
    if validate_rule(&input).is_err() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now().to_rfc3339();
    let scope = input.node_id.filter(|s| !s.is_empty());
    let res = sqlx::query(
        "UPDATE alert_rules SET name = ?, metric = ?, node_id = ?, threshold = ?, duration_sec = ?, cooldown_sec = ?, enabled = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&input.name)
    .bind(&input.metric)
    .bind(&scope)
    .bind(input.threshold)
    .bind(input.duration_sec)
    .bind(input.cooldown_sec)
    .bind(if input.enabled { 1 } else { 0 })
    .bind(&now)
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
        "alert_rule.update",
        &id.to_string(),
        &peer.0,
        &input.name,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_rule(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let res = sqlx::query("DELETE FROM alert_rules WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    let _ = sqlx::query("DELETE FROM alert_rule_breaches WHERE rule_id = ?")
        .bind(id)
        .execute(&state.db)
        .await;
    let _ = record_audit(
        &state.db,
        "admin",
        "alert_rule.delete",
        &id.to_string(),
        &peer.0,
        "deleted",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_events(
    State(state): State<AppState>,
) -> Result<Json<Vec<AlertEvent>>, StatusCode> {
    let rows = sqlx::query_as::<
        _,
        (
            i64,
            Option<i64>,
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
        ),
    >(
        "SELECT id, rule_id, rule_name, metric, target_key, status, severity, message,
                triggered_at, resolved_at, acknowledged_at, silenced_until
         FROM alert_events
         ORDER BY id DESC
         LIMIT 200",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(
        rows.into_iter()
            .map(
                |(
                    id,
                    rule_id,
                    rule_name,
                    metric,
                    target_key,
                    status,
                    severity,
                    message,
                    triggered_at,
                    resolved_at,
                    acknowledged_at,
                    silenced_until,
                )| AlertEvent {
                    id,
                    rule_id,
                    rule_name,
                    metric,
                    target_key,
                    status,
                    severity,
                    message,
                    triggered_at,
                    resolved_at,
                    acknowledged_at,
                    silenced_until,
                },
            )
            .collect(),
    ))
}

pub async fn alert_summary(
    State(state): State<AppState>,
) -> Result<Json<AlertSummary>, StatusCode> {
    let firing_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM alert_events WHERE status = 'firing'")
            .fetch_one(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let acknowledged_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM alert_events WHERE status = 'acknowledged'")
            .fetch_one(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(AlertSummary {
        active_count: firing_count + acknowledged_count,
        firing_count,
        acknowledged_count,
    }))
}

pub async fn ack_event(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "UPDATE alert_events SET status = 'acknowledged', acknowledged_at = ?
         WHERE id = ? AND status = 'firing'",
    )
    .bind(&now)
    .bind(id)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn silence_event(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<SilenceRequest>,
) -> Result<StatusCode, StatusCode> {
    let hours = input.hours.clamp(1, 24 * 30);
    let until = (Utc::now() + Duration::hours(hours)).to_rfc3339();
    let res = sqlx::query("UPDATE alert_events SET silenced_until = ? WHERE id = ?")
        .bind(&until)
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

pub fn compute_rolling_loss(
    samples: &[(i64, f64)],
    now_ts: i64,
    window_sec: i64,
) -> Option<(f64, usize)> {
    let since = now_ts - window_sec;
    let mut sum = 0.0;
    let mut count = 0usize;
    for &(ts, loss) in samples {
        if ts >= since && loss.is_finite() {
            sum += loss;
            count += 1;
        }
    }
    if count == 0 {
        None
    } else {
        Some((((sum / count as f64) * 10.0).round() / 10.0, count))
    }
}

pub fn should_trigger_rolling_loss(
    samples: &[(i64, f64)],
    now_ts: i64,
    window_sec: i64,
    threshold: f64,
    min_samples: usize,
) -> Option<(f64, usize)> {
    let (avg, count) = compute_rolling_loss(samples, now_ts, window_sec)?;
    if count >= min_samples && avg > threshold {
        Some((avg, count))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_state_machine_debounces_and_recovers() {
        let interval = 30;
        // Never seen -> Pending
        assert_eq!(
            evaluate_node_liveness(NodeLiveness::Pending, None, 1000, interval),
            (NodeLiveness::Pending, None)
        );
        // Fresh heartbeat -> Online
        assert_eq!(
            evaluate_node_liveness(NodeLiveness::Pending, Some(990), 1000, interval),
            (NodeLiveness::Online, None)
        );
        // 65s (> 2*30, <= 3*30) -> Suspected (no offline alert yet)
        assert_eq!(
            evaluate_node_liveness(NodeLiveness::Online, Some(935), 1000, interval),
            (NodeLiveness::Suspected, None)
        );
        // 95s (> 3*30) -> Offline + BecameOffline transition
        assert_eq!(
            evaluate_node_liveness(NodeLiveness::Suspected, Some(905), 1000, interval),
            (
                NodeLiveness::Offline,
                Some(LivenessTransition::BecameOffline)
            )
        );
        // Still offline -> no duplicate transition
        assert_eq!(
            evaluate_node_liveness(NodeLiveness::Offline, Some(905), 1100, interval),
            (NodeLiveness::Offline, None)
        );
        // Heartbeat arrives -> Online + Recovered transition
        assert_eq!(
            evaluate_node_liveness(NodeLiveness::Offline, Some(1095), 1100, interval),
            (NodeLiveness::Online, Some(LivenessTransition::Recovered))
        );
    }

    #[test]
    fn expiry_days_calculation_is_exact() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        assert_eq!(days_until_expiry("2026-12-21", today), Some(1));
        assert_eq!(days_until_expiry("2026-12-23", today), Some(3));
        assert_eq!(days_until_expiry("2026-12-27", today), Some(7));
        assert_eq!(days_until_expiry("2027-01-19", today), Some(30));
        assert_eq!(days_until_expiry("2026-12-19", today), Some(-1));
        assert_eq!(days_until_expiry("invalid", today), None);
    }

    #[test]
    fn rolling_loss_window_filters_spikes_and_averages_accurately() {
        let now_ts = 1_000;
        let samples = vec![
            (600, 100.0), // outside 5m window
            (800, 0.0),
            (860, 0.0),
            (920, 30.0), // single-round spike -> rolling avg = 10.0%
        ];
        let (avg, cnt) = compute_rolling_loss(&samples, now_ts, 300).unwrap();
        assert_eq!(cnt, 3);
        assert!((avg - 10.0).abs() < 0.05);
        // Should NOT exceed 10% threshold on single 30% spike
        assert!(should_trigger_rolling_loss(&samples, now_ts, 300, 10.0, 3).is_none());
        // With only 2 samples, min_samples=3 suppresses alert
        let few = vec![(900, 50.0), (960, 50.0)];
        assert!(should_trigger_rolling_loss(&few, now_ts, 300, 10.0, 3).is_none());
        // Sustained 3 rounds > 10% triggers with exact window average
        let sustained = vec![(800, 20.0), (860, 15.0), (920, 25.0)];
        let (s_avg, s_cnt) = should_trigger_rolling_loss(&sustained, now_ts, 300, 10.0, 3).unwrap();
        assert_eq!(s_cnt, 3);
        assert!((s_avg - 20.0).abs() < 0.05);
    }
}
