use crate::{record_audit, AppState, PeerIp};
use axum::{
    extract::{Extension, Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use nodvanta_common::{
    valid_node_id, DiagJobRequest, IpUnlockPayload, RouteHop, RouteTracePayload,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::BTreeMap;

#[derive(Debug, Deserialize)]
pub struct CreateRouteJobInput {
    pub target: String,
}

#[derive(Debug, Deserialize)]
pub struct ListDiagJobsQuery {
    pub node_id: Option<String>,
    pub kind: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeDiagJobView {
    pub id: i64,
    pub node_id: String,
    pub kind: String,
    pub target: String,
    pub status: String,
    pub result: Option<serde_json::Value>,
    pub created_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AgentDiagReport {
    pub status: String,
    #[serde(default)]
    pub route: Option<RouteTracePayload>,
    #[serde(default)]
    pub unlock: Option<IpUnlockPayload>,
    #[serde(default)]
    pub error: Option<String>,
}

pub fn validate_diag_target(target: &str) -> bool {
    let t = target.trim();
    !t.is_empty()
        && t.len() <= 128
        && !t.starts_with('-')
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-'))
}

/// Identifies carrier routing class (CN2 GIA / CN2 GT / 163 / 9929 / 169 / CMIN2 / CMI)
/// strictly from hop IPs and ASN metadata, returning (route_type, evidence).
pub fn classify_route_from_hops(hops: &[RouteHop]) -> (String, String) {
    let mut has_cn2 = None;
    let mut has_163 = None;
    let mut has_9929 = None;
    let mut has_169 = None;
    let mut has_cmin2 = None;
    let mut has_cmi = None;
    let mut has_cernet = None;

    for h in hops {
        let asn = h.asn.as_deref().unwrap_or("");
        let org = h.org.as_deref().unwrap_or("").to_ascii_uppercase();
        let ip = h.ip.as_str();
        let ev = format!(
            "hop {}: {} ({})",
            h.hop,
            ip,
            if asn.is_empty() { "prefix" } else { asn }
        );
        if has_cn2.is_none() && (ip.starts_with("59.43.") || asn == "AS4809" || org.contains("CN2"))
        {
            has_cn2 = Some(ev.clone());
        }
        if has_163.is_none() && (ip.starts_with("202.97.") || asn == "AS4134" || asn == "AS4812") {
            has_163 = Some(ev.clone());
        }
        if has_9929.is_none()
            && (ip.starts_with("218.105.")
                || ip.starts_with("210.51.")
                || asn == "AS9929"
                || asn == "AS10099")
        {
            has_9929 = Some(ev.clone());
        }
        if has_169.is_none()
            && matches!(asn, "AS4837" | "AS17621" | "AS17622" | "AS17623" | "AS4808")
        {
            has_169 = Some(ev.clone());
        }
        if has_cmin2.is_none()
            && (asn == "AS58807" || ip.starts_with("223.120.19.") || org.contains("CMIN2"))
        {
            has_cmin2 = Some(ev.clone());
        }
        if has_cmi.is_none()
            && matches!(
                asn,
                "AS58453" | "AS9808" | "AS56040" | "AS24400" | "AS56048"
            )
        {
            has_cmi = Some(ev.clone());
        }
        if has_cernet.is_none() && asn == "AS4538" {
            has_cernet = Some(ev);
        }
    }

    if let Some(ev) = has_cn2 {
        if let Some(ev163) = has_163 {
            return (
                "电信 CN2 GT (AS4809+AS4134)".to_owned(),
                format!("{ev}; {ev163}"),
            );
        }
        return ("电信 CN2 GIA (AS4809)".to_owned(), ev);
    }
    if let Some(ev) = has_9929 {
        return ("联通 9929 / CUG (AS9929)".to_owned(), ev);
    }
    if let Some(ev) = has_cmin2 {
        return ("移动 CMIN2 (AS58807)".to_owned(), ev);
    }
    if let Some(ev) = has_163 {
        return ("电信 163 骨干 (AS4134)".to_owned(), ev);
    }
    if let Some(ev) = has_169 {
        return ("联通 169 骨干 (AS4837)".to_owned(), ev);
    }
    if let Some(ev) = has_cmi {
        return ("移动 CMI / CMNET (AS58453/AS9808)".to_owned(), ev);
    }
    if let Some(ev) = has_cernet {
        return ("教育网 CERNET (AS4538)".to_owned(), ev);
    }
    ("普通直连 / 未识别特征 ASN".to_owned(), String::new())
}

async fn enrich_hops_asn(hops: &mut [RouteHop]) {
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(2))
        .build()
    {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut cache: BTreeMap<String, (Option<String>, Option<String>)> = BTreeMap::new();
    for h in hops.iter_mut().take(24) {
        let ip = h.ip.trim();
        if ip.is_empty() || ip == "*" {
            continue;
        }
        if let Ok(parsed) = ip.parse::<std::net::IpAddr>() {
            let is_priv = match parsed {
                std::net::IpAddr::V4(v4) => {
                    v4.is_private() || v4.is_loopback() || v4.is_link_local()
                }
                std::net::IpAddr::V6(v6) => {
                    v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00
                }
            };
            if is_priv {
                h.org = Some("LAN / Private".to_owned());
                continue;
            }
        }
        if let Some((asn, org)) = cache.get(ip) {
            h.asn = asn.clone();
            h.org = org.clone();
            continue;
        }
        let url = format!(
            "https://stat.ripe.net/data/prefix-overview/data.json?resource={}",
            ip
        );
        let mut found_asn = None;
        let mut found_org = None;
        if let Ok(resp) = client.get(&url).send().await {
            if let Ok(val) = resp.json::<serde_json::Value>().await {
                if let Some(a) = val
                    .get("data")
                    .and_then(|d| d.get("asns"))
                    .and_then(|a| a.as_array())
                    .and_then(|arr| arr.first())
                {
                    if let Some(num) = a.get("asn").and_then(|v| v.as_u64()) {
                        found_asn = Some(format!("AS{num}"));
                    }
                    if let Some(holder) = a.get("holder").and_then(|v| v.as_str()) {
                        found_org = Some(holder.chars().take(64).collect());
                    }
                }
            }
        }
        cache.insert(ip.to_owned(), (found_asn.clone(), found_org.clone()));
        h.asn = found_asn;
        h.org = found_org;
    }
}

pub async fn claim_pending_jobs(db: &SqlitePool, node_id: &str) -> Vec<DiagJobRequest> {
    let rows = sqlx::query_as::<_, (i64, String, String)>(
        "SELECT id, kind, target FROM node_diag_jobs
         WHERE node_id = ? AND status = 'pending'
         ORDER BY id ASC LIMIT 3",
    )
    .bind(node_id)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let mut out = Vec::with_capacity(rows.len());
    for (id, kind, target) in rows {
        let _ = sqlx::query("UPDATE node_diag_jobs SET status = 'running' WHERE id = ?")
            .bind(id)
            .execute(db)
            .await;
        out.push(DiagJobRequest { id, kind, target });
    }
    out
}

pub async fn enqueue_route_trace(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(node_id): Path<String>,
    Json(input): Json<CreateRouteJobInput>,
) -> Result<(StatusCode, Json<NodeDiagJobView>), StatusCode> {
    if !valid_node_id(&node_id) || !validate_diag_target(&input.target) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let exists: Option<(String,)> = sqlx::query_as("SELECT id FROM nodes WHERE id = ?")
        .bind(&node_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if exists.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }
    let now = Utc::now().to_rfc3339();
    let target = input.target.trim().to_owned();
    let res = sqlx::query(
        "INSERT INTO node_diag_jobs(node_id, kind, target, status, created_at)
         VALUES(?, 'route_trace', ?, 'pending', ?)",
    )
    .bind(&node_id)
    .bind(&target)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let id = res.last_insert_rowid();
    let _ = record_audit(
        &state.db,
        "admin",
        "diag.route_trace_enqueue",
        &node_id,
        &peer.0,
        &format!("target={target}"),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(NodeDiagJobView {
            id,
            node_id,
            kind: "route_trace".to_owned(),
            target,
            status: "pending".to_owned(),
            result: None,
            created_at: now,
            completed_at: None,
        }),
    ))
}

pub async fn enqueue_ip_unlock(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(node_id): Path<String>,
) -> Result<(StatusCode, Json<NodeDiagJobView>), StatusCode> {
    if !valid_node_id(&node_id) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let exists: Option<(String,)> = sqlx::query_as("SELECT id FROM nodes WHERE id = ?")
        .bind(&node_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if exists.is_none() {
        return Err(StatusCode::NOT_FOUND);
    }
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "INSERT INTO node_diag_jobs(node_id, kind, target, status, created_at)
         VALUES(?, 'ip_unlock', 'default', 'pending', ?)",
    )
    .bind(&node_id)
    .bind(&now)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let id = res.last_insert_rowid();
    let _ = record_audit(
        &state.db,
        "admin",
        "diag.ip_unlock_enqueue",
        &node_id,
        &peer.0,
        "queued node ip unlock check",
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(NodeDiagJobView {
            id,
            node_id,
            kind: "ip_unlock".to_owned(),
            target: "default".to_owned(),
            status: "pending".to_owned(),
            result: None,
            created_at: now,
            completed_at: None,
        }),
    ))
}

pub async fn list_diag_jobs(
    State(state): State<AppState>,
    Query(q): Query<ListDiagJobsQuery>,
) -> Result<Json<Vec<NodeDiagJobView>>, StatusCode> {
    let limit = q.limit.unwrap_or(30).clamp(1, 100);
    let rows = sqlx::query_as::<
        _,
        (
            i64,
            String,
            String,
            String,
            String,
            Option<String>,
            String,
            Option<String>,
        ),
    >(
        "SELECT id, node_id, kind, target, status, result_json, created_at, completed_at
         FROM node_diag_jobs
         WHERE (?1 IS NULL OR node_id = ?1)
           AND (?2 IS NULL OR kind = ?2)
         ORDER BY id DESC LIMIT ?3",
    )
    .bind(q.node_id.as_deref().filter(|s| !s.is_empty()))
    .bind(q.kind.as_deref().filter(|s| !s.is_empty()))
    .bind(limit)
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let out = rows
        .into_iter()
        .map(
            |(id, node_id, kind, target, status, result_json, created_at, completed_at)| {
                NodeDiagJobView {
                    id,
                    node_id,
                    kind,
                    target,
                    status,
                    result: result_json.and_then(|s| serde_json::from_str(&s).ok()),
                    created_at,
                    completed_at,
                }
            },
        )
        .collect();
    Ok(Json(out))
}

pub async fn get_node_unlock(
    State(state): State<AppState>,
    Path(node_id): Path<String>,
) -> Result<Json<Option<IpUnlockPayload>>, StatusCode> {
    if !valid_node_id(&node_id) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let raw: Option<(String,)> =
        sqlx::query_as("SELECT result_json FROM node_unlock_latest WHERE node_id = ?")
            .bind(&node_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(raw.and_then(|(s,)| {
        serde_json::from_str::<IpUnlockPayload>(&s).ok()
    })))
}

pub async fn submit_agent_diag_result(
    State(state): State<AppState>,
    Path((node_id, job_id)): Path<(String, i64)>,
    Json(report): Json<AgentDiagReport>,
) -> Result<StatusCode, StatusCode> {
    if !valid_node_id(&node_id) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let row: Option<(String,)> =
        sqlx::query_as("SELECT kind FROM node_diag_jobs WHERE id = ? AND node_id = ?")
            .bind(job_id)
            .bind(&node_id)
            .fetch_optional(&state.db)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let Some((kind,)) = row else {
        return Err(StatusCode::NOT_FOUND);
    };

    let now = Utc::now().to_rfc3339();
    let final_status = if report.status == "done" {
        "done"
    } else {
        "failed"
    };

    let result_json = if kind == "route_trace" {
        if let Some(mut route) = report.route {
            if route.hops.iter().any(|h| h.asn.is_none()) {
                enrich_hops_asn(&mut route.hops).await;
            }
            let (rtype, evidence) = classify_route_from_hops(&route.hops);
            route.route_type = rtype;
            route.route_evidence = evidence;
            serde_json::to_string(&route).ok()
        } else {
            Some(serde_json::json!({ "error": report.error.unwrap_or_default() }).to_string())
        }
    } else if kind == "ip_unlock" {
        if let Some(unlock) = report.unlock {
            let serialized = serde_json::to_string(&unlock).ok();
            if let Some(ref s) = serialized {
                // Save latest unlock snapshot for this node
                let _ = sqlx::query(
                    "INSERT INTO node_unlock_latest(node_id, result_json, updated_at)
                     VALUES(?, ?, ?)
                     ON CONFLICT(node_id) DO UPDATE SET result_json = excluded.result_json, updated_at = excluded.updated_at",
                )
                .bind(&node_id)
                .bind(s)
                .bind(&now)
                .execute(&state.db)
                .await;
            }
            serialized
        } else {
            Some(serde_json::json!({ "error": report.error.unwrap_or_default() }).to_string())
        }
    } else {
        None
    };

    sqlx::query(
        "UPDATE node_diag_jobs SET status = ?, result_json = ?, completed_at = ?
         WHERE id = ? AND node_id = ?",
    )
    .bind(final_status)
    .bind(&result_json)
    .bind(&now)
    .bind(job_id)
    .bind(&node_id)
    .execute(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_fx_rates(
    State(state): State<AppState>,
) -> Result<Json<BTreeMap<String, f64>>, StatusCode> {
    let rows = sqlx::query_as::<_, (String, f64)>(
        "SELECT currency, rate_to_cny FROM fx_rates ORDER BY currency",
    )
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(rows.into_iter().collect()))
}

pub async fn update_fx_rates(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<BTreeMap<String, f64>>,
) -> Result<Json<BTreeMap<String, f64>>, StatusCode> {
    if input.len() > 32 {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now().to_rfc3339();
    for (cur, rate) in &input {
        if cur.is_empty()
            || cur.len() > 8
            || !cur.chars().all(|c| c.is_ascii_alphabetic())
            || !rate.is_finite()
            || *rate <= 0.0
            || *rate > 1_000_000.0
        {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        sqlx::query(
            "INSERT INTO fx_rates(currency, rate_to_cny, updated_at) VALUES(?, ?, ?)
             ON CONFLICT(currency) DO UPDATE SET rate_to_cny = excluded.rate_to_cny, updated_at = excluded.updated_at",
        )
        .bind(cur.to_ascii_uppercase())
        .bind(rate)
        .bind(&now)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }
    let _ = record_audit(
        &state.db,
        "admin",
        "ledger.fx_rates_update",
        "fx_rates",
        &peer.0,
        &format!("updated {} currencies", input.len()),
    )
    .await;
    get_fx_rates(State(state)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_classifier_identifies_cn2_gia_gt_163_9929_169_cmin2_cmi() {
        let gia = vec![
            RouteHop {
                hop: 1,
                ip: "10.0.0.1".into(),
                rtt_ms: Some(1.0),
                asn: None,
                org: None,
                carrier: None,
            },
            RouteHop {
                hop: 4,
                ip: "59.43.187.1".into(),
                rtt_ms: Some(12.0),
                asn: Some("AS4809".into()),
                org: Some("CN2".into()),
                carrier: None,
            },
        ];
        let (t, ev) = classify_route_from_hops(&gia);
        assert!(t.contains("CN2 GIA"), "got {t}");
        assert!(ev.contains("59.43.187.1"));

        let gt = vec![
            RouteHop {
                hop: 3,
                ip: "202.97.50.1".into(),
                rtt_ms: Some(8.0),
                asn: Some("AS4134".into()),
                org: None,
                carrier: None,
            },
            RouteHop {
                hop: 5,
                ip: "59.43.80.1".into(),
                rtt_ms: Some(20.0),
                asn: Some("AS4809".into()),
                org: None,
                carrier: None,
            },
        ];
        let (t2, _) = classify_route_from_hops(&gt);
        assert!(t2.contains("CN2 GT"), "got {t2}");

        let cu9929 = vec![RouteHop {
            hop: 4,
            ip: "218.105.2.1".into(),
            rtt_ms: Some(15.0),
            asn: Some("AS9929".into()),
            org: None,
            carrier: None,
        }];
        assert!(classify_route_from_hops(&cu9929).0.contains("9929"));

        let cmin2 = vec![RouteHop {
            hop: 5,
            ip: "223.120.19.5".into(),
            rtt_ms: Some(18.0),
            asn: Some("AS58807".into()),
            org: None,
            carrier: None,
        }];
        assert!(classify_route_from_hops(&cmin2).0.contains("CMIN2"));
    }
}
