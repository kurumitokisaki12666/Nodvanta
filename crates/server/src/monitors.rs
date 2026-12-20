use crate::{alerts, record_audit, AppState, PeerIp};
use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use rustls::pki_types::ServerName;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::net::TcpStream;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceCheck {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub target: String,
    pub interval_sec: i64,
    pub timeout_sec: i64,
    pub expected_status: Option<i64>,
    pub keyword: String,
    pub ssl_warn_days: i64,
    pub public: bool,
    pub enabled: bool,
    pub last_status: String,
    pub last_latency_ms: Option<i64>,
    pub last_ssl_days: Option<i64>,
    pub last_message: String,
    pub last_checked_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertServiceCheck {
    pub name: String,
    pub kind: String,
    pub target: String,
    #[serde(default = "default_interval")]
    pub interval_sec: i64,
    #[serde(default = "default_timeout")]
    pub timeout_sec: i64,
    pub expected_status: Option<i64>,
    #[serde(default)]
    pub keyword: String,
    #[serde(default = "default_ssl_warn")]
    pub ssl_warn_days: i64,
    #[serde(default)]
    pub public: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_interval() -> i64 {
    60
}
fn default_timeout() -> i64 {
    10
}
fn default_ssl_warn() -> i64 {
    14
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckResultPoint {
    pub ts: i64,
    pub ok: bool,
    pub latency_ms: i64,
    pub status_code: Option<i64>,
    pub ssl_days_left: Option<i64>,
    pub message: String,
}

pub fn is_private_or_reserved_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_private_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_private_v4(mapped);
            }
            is_private_v6(v6)
        }
    }
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.is_multicast()
        // CGNAT 100.64.0.0/10
        || (o[0] == 100 && (o[1] & 0b1100_0000) == 64)
        // Reserved 0.0.0.0/8 & 240.0.0.0/4
        || o[0] == 0
        || o[0] >= 240
}

fn is_private_v6(ip: Ipv6Addr) -> bool {
    let seg = ip.segments();
    // NAT64 well-known prefix 64:ff9b::/96 wrapping an IPv4 address
    if seg[0] == 0x0064
        && seg[1] == 0xff9b
        && seg[2] == 0
        && seg[3] == 0
        && seg[4] == 0
        && seg[5] == 0
    {
        let v4 = Ipv4Addr::new(
            (seg[6] >> 8) as u8,
            (seg[6] & 0xff) as u8,
            (seg[7] >> 8) as u8,
            (seg[7] & 0xff) as u8,
        );
        if is_private_v4(v4) {
            return true;
        }
    }
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        // Unique Local fc00::/7
        || (seg[0] & 0xfe00) == 0xfc00
        // Link-local fe80::/10
        || (seg[0] & 0xffc0) == 0xfe80
        // Deprecated Site-local fec0::/10
        || (seg[0] & 0xffc0) == 0xfec0
        // Documentation 2001:db8::/32
        || (seg[0] == 0x2001 && seg[1] == 0x0db8)
        // Discard-Only 100::/64
        || (seg[0] == 0x0100 && seg[1] == 0 && seg[2] == 0 && seg[3] == 0)
}

pub async fn allow_private_checks(db: &SqlitePool) -> bool {
    if std::env::var("NODVANTA_ALLOW_PRIVATE_CHECKS")
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        return true;
    }
    sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key = 'allow_private_checks'")
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

async fn resolve_and_validate_ssrf(
    host: &str,
    port: u16,
    allow_private: bool,
) -> Result<SocketAddr, String> {
    let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|e| format!("DNS resolution failed: {e}"))?
        .collect();
    if addrs.is_empty() {
        return Err("DNS returned no addresses".into());
    }
    if !allow_private {
        for addr in &addrs {
            if is_private_or_reserved_ip(addr.ip()) {
                return Err(format!(
                    "SSRF blocked: {} resolved to private/reserved IP {}",
                    host,
                    addr.ip()
                ));
            }
        }
    }
    Ok(addrs[0])
}

fn validate_check(input: &UpsertServiceCheck) -> Result<(), &'static str> {
    if input.name.trim().is_empty()
        || input.name.len() > 120
        || input.name.chars().any(char::is_control)
    {
        return Err("name");
    }
    if !matches!(input.kind.as_str(), "http" | "tcp" | "ping" | "dns" | "ssl") {
        return Err("kind");
    }
    if input.target.trim().is_empty()
        || input.target.len() > 512
        || input.target.chars().any(char::is_control)
    {
        return Err("target");
    }
    if input.interval_sec < 10 || input.interval_sec > 86_400 {
        return Err("interval_sec");
    }
    if input.timeout_sec < 1 || input.timeout_sec > 60 {
        return Err("timeout_sec");
    }
    if input.keyword.len() > 256 {
        return Err("keyword");
    }
    Ok(())
}

pub async fn execute_check_by_id(
    db: &SqlitePool,
    check_id: i64,
) -> anyhow::Result<CheckResultPoint> {
    let row = sqlx::query_as::<_, (i64, String, String, String, i64, Option<i64>, String, i64)>(
        "SELECT id, name, kind, target, timeout_sec, expected_status, keyword, ssl_warn_days
         FROM service_checks WHERE id = ?",
    )
    .bind(check_id)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| anyhow::anyhow!("check not found"))?;

    let allow_private = allow_private_checks(db).await;
    let outcome = run_single_check(
        &row.2,
        &row.3,
        row.4 as u64,
        row.5,
        &row.6,
        row.7,
        allow_private,
    )
    .await;

    let now_ts = Utc::now().timestamp();
    let status_str = if outcome.ok { "up" } else { "down" };

    sqlx::query(
        "INSERT INTO service_check_results(check_id, ts, ok, latency_ms, status_code, ssl_days_left, message)
         VALUES(?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(check_id)
    .bind(now_ts)
    .bind(if outcome.ok { 1 } else { 0 })
    .bind(outcome.latency_ms)
    .bind(outcome.status_code)
    .bind(outcome.ssl_days_left)
    .bind(&outcome.message)
    .execute(db)
    .await?;

    sqlx::query(
        "UPDATE service_checks
         SET last_status = ?, last_latency_ms = ?, last_ssl_days = ?, last_message = ?, last_checked_at = ?
         WHERE id = ?",
    )
    .bind(status_str)
    .bind(outcome.latency_ms)
    .bind(outcome.ssl_days_left)
    .bind(&outcome.message)
    .bind(now_ts)
    .bind(check_id)
    .execute(db)
    .await?;

    let target_key = format!("check:{check_id}");
    if outcome.ok {
        let _ =
            alerts::resolve_external_alert(db, &row.1, &format!("check.{}", row.2), &target_key)
                .await;
    } else {
        let _ = alerts::trigger_external_alert(
            db,
            &row.1,
            &format!("check.{}", row.2),
            &target_key,
            &format!("Service check '{}' failed: {}", row.1, outcome.message),
        )
        .await;
    }

    Ok(CheckResultPoint {
        ts: now_ts,
        ok: outcome.ok,
        latency_ms: outcome.latency_ms,
        status_code: outcome.status_code,
        ssl_days_left: outcome.ssl_days_left,
        message: outcome.message,
    })
}

pub async fn run_due_checks(db: &SqlitePool) -> anyhow::Result<usize> {
    let now_ts = Utc::now().timestamp();
    let due = sqlx::query_as::<_, (i64,)>(
        "SELECT id FROM service_checks
         WHERE enabled = 1 AND (last_checked_at IS NULL OR (? - last_checked_at) >= interval_sec)",
    )
    .bind(now_ts)
    .fetch_all(db)
    .await?;

    let mut count = 0usize;
    for (id,) in due {
        let _ = execute_check_by_id(db, id).await;
        count += 1;
    }
    Ok(count)
}

struct CheckOutcome {
    ok: bool,
    latency_ms: i64,
    status_code: Option<i64>,
    ssl_days_left: Option<i64>,
    message: String,
}

async fn run_single_check(
    kind: &str,
    target: &str,
    timeout_sec: u64,
    expected_status: Option<i64>,
    keyword: &str,
    ssl_warn_days: i64,
    allow_private: bool,
) -> CheckOutcome {
    let start = Instant::now();
    let timeout = Duration::from_secs(timeout_sec.clamp(1, 60));

    match kind {
        "http" => {
            let parsed = match url::Url::parse(target) {
                Ok(u) if u.scheme() == "http" || u.scheme() == "https" => u,
                _ => {
                    return CheckOutcome {
                        ok: false,
                        latency_ms: 0,
                        status_code: None,
                        ssl_days_left: None,
                        message: "invalid HTTP(S) URL".into(),
                    };
                }
            };
            let host = match parsed.host_str() {
                Some(h) => h.trim_matches(['[', ']']).to_owned(),
                None => {
                    return CheckOutcome {
                        ok: false,
                        latency_ms: 0,
                        status_code: None,
                        ssl_days_left: None,
                        message: "URL missing host".into(),
                    };
                }
            };
            let port = parsed.port_or_known_default().unwrap_or(80);
            if let Err(err) = resolve_and_validate_ssrf(&host, port, allow_private).await {
                return CheckOutcome {
                    ok: false,
                    latency_ms: start.elapsed().as_millis() as i64,
                    status_code: None,
                    ssl_days_left: None,
                    message: err,
                };
            }
            let client = match reqwest::Client::builder()
                .timeout(timeout)
                .redirect(reqwest::redirect::Policy::none())
                .build()
            {
                Ok(c) => c,
                Err(e) => {
                    return CheckOutcome {
                        ok: false,
                        latency_ms: start.elapsed().as_millis() as i64,
                        status_code: None,
                        ssl_days_left: None,
                        message: format!("client error: {e}"),
                    };
                }
            };
            match client.get(target).send().await {
                Ok(resp) => {
                    let code = i64::from(resp.status().as_u16());
                    let body = resp.text().await.unwrap_or_default();
                    let latency = start.elapsed().as_millis() as i64;
                    let status_ok = match expected_status {
                        Some(exp) => code == exp,
                        None => (200..400).contains(&code),
                    };
                    let kw_ok = keyword.is_empty() || body.contains(keyword);
                    let ok = status_ok && kw_ok;
                    let msg = if !status_ok {
                        format!("unexpected HTTP status {code}")
                    } else if !kw_ok {
                        format!("HTTP {code} missing keyword")
                    } else {
                        format!("HTTP {code} OK ({latency}ms)")
                    };
                    CheckOutcome {
                        ok,
                        latency_ms: latency,
                        status_code: Some(code),
                        ssl_days_left: None,
                        message: msg,
                    }
                }
                Err(e) => CheckOutcome {
                    ok: false,
                    latency_ms: start.elapsed().as_millis() as i64,
                    status_code: None,
                    ssl_days_left: None,
                    message: format!("HTTP error: {e}"),
                },
            }
        }
        "tcp" => {
            let (host, port) = parse_host_port(target, 80);
            let addr = match resolve_and_validate_ssrf(&host, port, allow_private).await {
                Ok(a) => a,
                Err(e) => {
                    return CheckOutcome {
                        ok: false,
                        latency_ms: start.elapsed().as_millis() as i64,
                        status_code: None,
                        ssl_days_left: None,
                        message: e,
                    };
                }
            };
            match tokio::time::timeout(timeout, TcpStream::connect(addr)).await {
                Ok(Ok(_)) => {
                    let latency = start.elapsed().as_millis() as i64;
                    CheckOutcome {
                        ok: true,
                        latency_ms: latency,
                        status_code: None,
                        ssl_days_left: None,
                        message: format!("TCP connected ({latency}ms)"),
                    }
                }
                Ok(Err(e)) => CheckOutcome {
                    ok: false,
                    latency_ms: start.elapsed().as_millis() as i64,
                    status_code: None,
                    ssl_days_left: None,
                    message: format!("TCP connect failed: {e}"),
                },
                Err(_) => CheckOutcome {
                    ok: false,
                    latency_ms: start.elapsed().as_millis() as i64,
                    status_code: None,
                    ssl_days_left: None,
                    message: "TCP connect timeout".into(),
                },
            }
        }
        "ping" => {
            let (host, port) = parse_host_port(target, 443);
            let addr = match resolve_and_validate_ssrf(&host, port, allow_private).await {
                Ok(a) => a,
                Err(e) => {
                    return CheckOutcome {
                        ok: false,
                        latency_ms: start.elapsed().as_millis() as i64,
                        status_code: None,
                        ssl_days_left: None,
                        message: e,
                    };
                }
            };
            // Try TCP ping fallback directly when ICMP is unavailable or unprivileged
            match tokio::time::timeout(timeout, TcpStream::connect(addr)).await {
                Ok(Ok(_)) => {
                    let latency = start.elapsed().as_millis() as i64;
                    CheckOutcome {
                        ok: true,
                        latency_ms: latency,
                        status_code: None,
                        ssl_days_left: None,
                        message: format!("Reachable via TCP ping ({latency}ms)"),
                    }
                }
                Ok(Err(e)) => CheckOutcome {
                    ok: false,
                    latency_ms: start.elapsed().as_millis() as i64,
                    status_code: None,
                    ssl_days_left: None,
                    message: format!("Ping/TCP unreachable: {e}"),
                },
                Err(_) => CheckOutcome {
                    ok: false,
                    latency_ms: start.elapsed().as_millis() as i64,
                    status_code: None,
                    ssl_days_left: None,
                    message: "Ping/TCP timeout".into(),
                },
            }
        }
        "dns" => {
            let (host, port) = parse_host_port(target, 80);
            match tokio::time::timeout(
                timeout,
                resolve_and_validate_ssrf(&host, port, allow_private),
            )
            .await
            {
                Ok(Ok(addr)) => {
                    let latency = start.elapsed().as_millis() as i64;
                    CheckOutcome {
                        ok: true,
                        latency_ms: latency,
                        status_code: None,
                        ssl_days_left: None,
                        message: format!("Resolved {} ({latency}ms)", addr.ip()),
                    }
                }
                Ok(Err(e)) => CheckOutcome {
                    ok: false,
                    latency_ms: start.elapsed().as_millis() as i64,
                    status_code: None,
                    ssl_days_left: None,
                    message: e,
                },
                Err(_) => CheckOutcome {
                    ok: false,
                    latency_ms: start.elapsed().as_millis() as i64,
                    status_code: None,
                    ssl_days_left: None,
                    message: "DNS lookup timeout".into(),
                },
            }
        }
        "ssl" => {
            let (host, port) = parse_host_port(target, 443);
            let addr = match resolve_and_validate_ssrf(&host, port, allow_private).await {
                Ok(a) => a,
                Err(e) => {
                    return CheckOutcome {
                        ok: false,
                        latency_ms: start.elapsed().as_millis() as i64,
                        status_code: None,
                        ssl_days_left: None,
                        message: e,
                    };
                }
            };
            match check_ssl_expiry(&host, addr, timeout).await {
                Ok(days_left) => {
                    let latency = start.elapsed().as_millis() as i64;
                    let ok = days_left > ssl_warn_days;
                    let msg = if ok {
                        format!("SSL valid: {days_left} days remaining ({latency}ms)")
                    } else {
                        format!("SSL expiring soon: {days_left} days remaining (warn <= {ssl_warn_days}d)")
                    };
                    CheckOutcome {
                        ok,
                        latency_ms: latency,
                        status_code: None,
                        ssl_days_left: Some(days_left),
                        message: msg,
                    }
                }
                Err(e) => CheckOutcome {
                    ok: false,
                    latency_ms: start.elapsed().as_millis() as i64,
                    status_code: None,
                    ssl_days_left: None,
                    message: format!("SSL check failed: {e}"),
                },
            }
        }
        other => CheckOutcome {
            ok: false,
            latency_ms: 0,
            status_code: None,
            ssl_days_left: None,
            message: format!("unsupported check kind: {other}"),
        },
    }
}

pub fn parse_host_port(target: &str, default_port: u16) -> (String, u16) {
    let trimmed = target
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let host_port = trimmed.split('/').next().unwrap_or(trimmed);
    if let Some(rest) = host_port.strip_prefix('[') {
        if let Some((host, after)) = rest.split_once(']') {
            if let Some(port_str) = after.strip_prefix(':') {
                if let Ok(port) = port_str.parse::<u16>() {
                    return (host.to_owned(), port);
                }
            }
            return (host.to_owned(), default_port);
        }
    }
    // Bare IPv6 (or IPv4) literal without port
    if host_port.parse::<IpAddr>().is_ok() {
        return (host_port.to_owned(), default_port);
    }
    if let Some((h, p)) = host_port.rsplit_once(':') {
        if !h.contains(':') {
            if let Ok(port) = p.parse::<u16>() {
                return (h.to_owned(), port);
            }
        }
    }
    (host_port.trim_matches(['[', ']']).to_owned(), default_port)
}

async fn check_ssl_expiry(host: &str, addr: SocketAddr, timeout: Duration) -> Result<i64, String> {
    let mut root_store = rustls::RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS config error: {e}"))?
        .with_root_certificates(root_store)
        .with_no_client_auth();
    let connector = tokio_rustls::TlsConnector::from(Arc::new(config));
    let server_name =
        ServerName::try_from(host.to_owned()).map_err(|_| "invalid TLS server name".to_owned())?;

    let tcp = tokio::time::timeout(timeout, TcpStream::connect(addr))
        .await
        .map_err(|_| "TLS TCP timeout".to_owned())?
        .map_err(|e| format!("TLS TCP error: {e}"))?;

    let tls = tokio::time::timeout(timeout, connector.connect(server_name, tcp))
        .await
        .map_err(|_| "TLS handshake timeout".to_owned())?
        .map_err(|e| format!("TLS handshake error: {e}"))?;

    let (_, conn) = tls.get_ref();
    let certs = conn
        .peer_certificates()
        .ok_or_else(|| "no peer certificate presented".to_owned())?;
    let leaf = certs
        .first()
        .ok_or_else(|| "empty certificate chain".to_owned())?;
    let not_after = parse_x509_not_after_utc(leaf.as_ref())
        .ok_or_else(|| "could not parse certificate Validity.notAfter".to_owned())?;
    Ok((not_after - Utc::now()).num_days())
}

/// Minimal ASN.1 DER parser to extract X.509 TBSCertificate.validity.notAfter.
/// Scans for the Validity SEQUENCE containing two consecutive UTCTime (0x17) or GeneralizedTime (0x18) fields.
pub fn parse_x509_not_after_utc(der: &[u8]) -> Option<DateTime<Utc>> {
    let mut i = 0usize;
    while i + 4 < der.len() {
        if der[i] == 0x30 {
            if let Some((seq_len, hdr_len)) = read_der_len(&der[i + 1..]) {
                let start = i + 1 + hdr_len;
                let end = start.saturating_add(seq_len);
                if end <= der.len() && (26..=40).contains(&seq_len) {
                    if let Some((_, not_after)) = parse_validity_pair(&der[start..end]) {
                        return Some(not_after);
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn read_der_len(buf: &[u8]) -> Option<(usize, usize)> {
    let first = *buf.first()?;
    if first < 0x80 {
        Some((usize::from(first), 1))
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > 4 || buf.len() < 1 + count {
            return None;
        }
        let mut len = 0usize;
        for &b in &buf[1..=count] {
            len = (len << 8) | usize::from(b);
        }
        Some((len, 1 + count))
    }
}

fn parse_validity_pair(slice: &[u8]) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let (t1, consumed) = parse_der_time(slice)?;
    let (t2, consumed2) = parse_der_time(&slice[consumed..])?;
    if consumed + consumed2 == slice.len() {
        Some((t1, t2))
    } else {
        None
    }
}

fn parse_der_time(slice: &[u8]) -> Option<(DateTime<Utc>, usize)> {
    let tag = *slice.first()?;
    let (len, hdr) = read_der_len(&slice[1..])?;
    let start = 1 + hdr;
    let end = start + len;
    if end > slice.len() {
        return None;
    }
    let text = std::str::from_utf8(&slice[start..end]).ok()?;
    let dt = match tag {
        // UTCTime: YYMMDDHHMMSSZ
        0x17 if text.len() == 13 && text.ends_with('Z') => {
            let yy: i32 = text[0..2].parse().ok()?;
            let year = if yy >= 50 { 1900 + yy } else { 2000 + yy };
            let month: u32 = text[2..4].parse().ok()?;
            let day: u32 = text[4..6].parse().ok()?;
            let hour: u32 = text[6..8].parse().ok()?;
            let min: u32 = text[8..10].parse().ok()?;
            let sec: u32 = text[10..12].parse().ok()?;
            let date = NaiveDate::from_ymd_opt(year, month, day)?;
            let time = NaiveTime::from_hms_opt(hour, min, sec)?;
            DateTime::<Utc>::from_naive_utc_and_offset(NaiveDateTime::new(date, time), Utc)
        }
        // GeneralizedTime: YYYYMMDDHHMMSSZ
        0x18 if text.len() == 15 && text.ends_with('Z') => {
            let year: i32 = text[0..4].parse().ok()?;
            let month: u32 = text[4..6].parse().ok()?;
            let day: u32 = text[6..8].parse().ok()?;
            let hour: u32 = text[8..10].parse().ok()?;
            let min: u32 = text[10..12].parse().ok()?;
            let sec: u32 = text[12..14].parse().ok()?;
            let date = NaiveDate::from_ymd_opt(year, month, day)?;
            let time = NaiveTime::from_hms_opt(hour, min, sec)?;
            DateTime::<Utc>::from_naive_utc_and_offset(NaiveDateTime::new(date, time), Utc)
        }
        _ => return None,
    };
    Some((dt, end))
}

pub async fn list_checks(
    State(state): State<AppState>,
) -> Result<Json<Vec<ServiceCheck>>, StatusCode> {
    let rows = sqlx::query_as::<
        _,
        (
            i64,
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
            String,
            Option<i64>,
            Option<i64>,
            String,
            Option<i64>,
        ),
    >(
        "SELECT id, name, kind, target, interval_sec, timeout_sec, expected_status, keyword,
                ssl_warn_days, public, enabled, last_status, last_latency_ms, last_ssl_days,
                last_message, last_checked_at
         FROM service_checks ORDER BY id ASC",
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
                    kind,
                    target,
                    interval_sec,
                    timeout_sec,
                    expected_status,
                    keyword,
                    ssl_warn_days,
                    public,
                    enabled,
                    last_status,
                    last_latency_ms,
                    last_ssl_days,
                    last_message,
                    last_checked_at,
                )| ServiceCheck {
                    id,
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
                    last_status,
                    last_latency_ms,
                    last_ssl_days,
                    last_message,
                    last_checked_at,
                },
            )
            .collect(),
    ))
}

pub async fn create_check(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Json(input): Json<UpsertServiceCheck>,
) -> Result<(StatusCode, Json<ServiceCheck>), StatusCode> {
    if validate_check(&input).is_err() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "INSERT INTO service_checks(
            name, kind, target, interval_sec, timeout_sec, expected_status, keyword,
            ssl_warn_days, public, enabled, created_at, updated_at
         ) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&input.name)
    .bind(&input.kind)
    .bind(&input.target)
    .bind(input.interval_sec)
    .bind(input.timeout_sec)
    .bind(input.expected_status)
    .bind(&input.keyword)
    .bind(input.ssl_warn_days)
    .bind(if input.public { 1 } else { 0 })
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
        "check.create",
        &id.to_string(),
        &peer.0,
        &format!("{} ({})", input.name, input.kind),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(ServiceCheck {
            id,
            name: input.name,
            kind: input.kind,
            target: input.target,
            interval_sec: input.interval_sec,
            timeout_sec: input.timeout_sec,
            expected_status: input.expected_status,
            keyword: input.keyword,
            ssl_warn_days: input.ssl_warn_days,
            public: input.public,
            enabled: input.enabled,
            last_status: "pending".into(),
            last_latency_ms: None,
            last_ssl_days: None,
            last_message: String::new(),
            last_checked_at: None,
        }),
    ))
}

pub async fn update_check(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<i64>,
    Json(input): Json<UpsertServiceCheck>,
) -> Result<StatusCode, StatusCode> {
    if validate_check(&input).is_err() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "UPDATE service_checks
         SET name = ?, kind = ?, target = ?, interval_sec = ?, timeout_sec = ?,
             expected_status = ?, keyword = ?, ssl_warn_days = ?, public = ?, enabled = ?, updated_at = ?
         WHERE id = ?",
    )
    .bind(&input.name)
    .bind(&input.kind)
    .bind(&input.target)
    .bind(input.interval_sec)
    .bind(input.timeout_sec)
    .bind(input.expected_status)
    .bind(&input.keyword)
    .bind(input.ssl_warn_days)
    .bind(if input.public { 1 } else { 0 })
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
        "check.update",
        &id.to_string(),
        &peer.0,
        &input.name,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_check(
    State(state): State<AppState>,
    Extension(peer): Extension<PeerIp>,
    Path(id): Path<i64>,
) -> Result<StatusCode, StatusCode> {
    let res = sqlx::query("DELETE FROM service_checks WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    for metric in ["locations.any", "locations.all"] {
        let _ = alerts::resolve_external_alert(
            &state.db,
            "Deleted check",
            metric,
            &format!("locations:{id}"),
        )
        .await;
    }
    let _ = sqlx::query("DELETE FROM service_check_results WHERE check_id = ?")
        .bind(id)
        .execute(&state.db)
        .await;
    let _ = record_audit(
        &state.db,
        "admin",
        "check.delete",
        &id.to_string(),
        &peer.0,
        "deleted",
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn run_check_now(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<CheckResultPoint>, StatusCode> {
    execute_check_by_id(&state.db, id)
        .await
        .map(Json)
        .map_err(|_| StatusCode::NOT_FOUND)
}

pub async fn check_history(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<CheckResultPoint>>, StatusCode> {
    let rows = sqlx::query_as::<_, (i64, i64, i64, Option<i64>, Option<i64>, String)>(
        "SELECT ts, ok, latency_ms, status_code, ssl_days_left, message
         FROM service_check_results
         WHERE check_id = ?
         ORDER BY ts DESC
         LIMIT 200",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut list: Vec<CheckResultPoint> = rows
        .into_iter()
        .map(
            |(ts, ok, latency_ms, status_code, ssl_days_left, message)| CheckResultPoint {
                ts,
                ok: ok != 0,
                latency_ms,
                status_code,
                ssl_days_left,
                message,
            },
        )
        .collect();
    list.reverse();
    Ok(Json(list))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssrf_blocks_loopback_private_link_local_and_allows_public() {
        assert!(is_private_or_reserved_ip("127.0.0.1".parse().unwrap()));
        assert!(is_private_or_reserved_ip("10.0.0.5".parse().unwrap()));
        assert!(is_private_or_reserved_ip("172.16.0.1".parse().unwrap()));
        assert!(is_private_or_reserved_ip("192.168.1.1".parse().unwrap()));
        assert!(is_private_or_reserved_ip(
            "169.254.169.254".parse().unwrap()
        ));
        assert!(is_private_or_reserved_ip("100.64.0.1".parse().unwrap()));
        assert!(is_private_or_reserved_ip("::1".parse().unwrap()));
        assert!(is_private_or_reserved_ip("fc00::1".parse().unwrap()));
        assert!(is_private_or_reserved_ip("fe80::1".parse().unwrap()));
        assert!(is_private_or_reserved_ip(
            "::ffff:127.0.0.1".parse().unwrap()
        ));

        assert!(!is_private_or_reserved_ip("1.1.1.1".parse().unwrap()));
        assert!(!is_private_or_reserved_ip("8.8.8.8".parse().unwrap()));
        assert!(!is_private_or_reserved_ip(
            "2606:4700:4700::1111".parse().unwrap()
        ));
    }

    #[test]
    fn parses_x509_der_validity_utctime_and_generalized_time() {
        // Construct a minimal DER Validity SEQUENCE:
        // 30 1E  (SEQUENCE, 30 bytes)
        //   17 0D "260101000000Z" (UTCTime)
        //   17 0D "270615120000Z" (UTCTime)
        let mut der = vec![0x00, 0x30, 0x1e, 0x17, 0x0d];
        der.extend_from_slice(b"260101000000Z");
        der.extend_from_slice(&[0x17, 0x0d]);
        der.extend_from_slice(b"270615120000Z");
        let parsed = parse_x509_not_after_utc(&der).unwrap();
        assert_eq!(
            parsed.format("%Y-%m-%d %H:%M:%S").to_string(),
            "2027-06-15 12:00:00"
        );
    }

    #[test]
    fn parse_host_port_handles_ipv6_literals_and_brackets() {
        assert_eq!(
            parse_host_port("240e:1f:1::1", 443),
            ("240e:1f:1::1".to_owned(), 443)
        );
        assert_eq!(
            parse_host_port("[240e:1f:1::1]:8443", 443),
            ("240e:1f:1::1".to_owned(), 8443)
        );
        assert_eq!(
            parse_host_port("[::1]:8080/health", 80),
            ("::1".to_owned(), 8080)
        );
        assert_eq!(parse_host_port("::1", 80), ("::1".to_owned(), 80));
        assert_eq!(
            parse_host_port("example.com:8443", 443),
            ("example.com".to_owned(), 8443)
        );
    }

    #[tokio::test]
    async fn ipv6_ssrf_blocks_loopback_link_local_ula_and_allows_when_opted_in() {
        for target in [
            "http://[::1]:8080/health",
            "http://[fe80::1]/",
            "http://[fc00::1]/",
            "http://[fd12:3456::1]/",
            "http://[::ffff:127.0.0.1]/",
            "http://[64:ff9b::127.0.0.1]/",
        ] {
            let outcome = run_single_check("http", target, 2, None, "", 14, false).await;
            assert!(!outcome.ok, "expected SSRF block for {target}");
            assert!(
                outcome.message.contains("SSRF blocked"),
                "unexpected message for {target}: {}",
                outcome.message
            );
        }

        if let Ok(listener) = tokio::net::TcpListener::bind("[::1]:0").await {
            let port = listener.local_addr().unwrap().port();
            let accept_task = tokio::spawn(async move {
                let _ = listener.accept().await;
            });
            let target = format!("[::1]:{port}");
            let blocked = run_single_check("tcp", &target, 2, None, "", 14, false).await;
            assert!(!blocked.ok);
            assert!(blocked.message.contains("SSRF blocked"));

            let allowed = run_single_check("tcp", &target, 2, None, "", 14, true).await;
            let _ = accept_task.await;
            assert!(
                allowed.ok,
                "expected IPv6 TCP check to succeed: {}",
                allowed.message
            );
        }
    }
}
