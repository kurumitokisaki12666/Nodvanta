use chrono::Utc;
use nodvanta_common::{
    DiagJobRequest, IpUnlockPayload, RouteHop, RouteTracePayload, UnlockServiceResult,
};
use reqwest::Url;
use std::process::Command;
use std::time::Duration;

pub async fn execute_and_report(
    client: reqwest::Client,
    server: String,
    node_id: String,
    token: String,
    job: DiagJobRequest,
) {
    let body = match job.kind.as_str() {
        "route_trace" => {
            let target = job.target.clone();
            let res = tokio::task::spawn_blocking(move || run_route_trace(&target)).await;
            match res {
                Ok(route) => serde_json::json!({
                    "status": if route.error.is_some() && route.hops.is_empty() { "failed" } else { "done" },
                    "route": route,
                }),
                Err(e) => serde_json::json!({
                    "status": "failed",
                    "error": format!("route task failed: {e}"),
                }),
            }
        }
        "ip_unlock" => {
            let unlock = run_ip_unlock().await;
            serde_json::json!({
                "status": "done",
                "unlock": unlock,
            })
        }
        _ => serde_json::json!({
            "status": "failed",
            "error": "unknown diag job kind",
        }),
    };

    if let Ok(mut url) = Url::parse(&server) {
        if let Ok(mut segs) = url.path_segments_mut() {
            segs.pop_if_empty()
                .push("api")
                .push("v1")
                .push("nodes")
                .push(&node_id)
                .push("diag-jobs")
                .push(&job.id.to_string());
        }
        let _ = client
            .post(url)
            .bearer_auth(&token)
            .json(&body)
            .send()
            .await;
    }
}

fn valid_target(target: &str) -> bool {
    let t = target.trim();
    !t.is_empty()
        && t.len() <= 128
        && !t.starts_with('-')
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-'))
}

pub fn run_route_trace(target: &str) -> RouteTracePayload {
    let trimmed = target.trim();
    if !valid_target(trimmed) {
        return RouteTracePayload {
            target: trimmed.to_owned(),
            tool: "none".to_owned(),
            hops: Vec::new(),
            route_type: String::new(),
            route_evidence: String::new(),
            error: Some("invalid trace target".to_owned()),
            tested_at: Utc::now(),
        };
    }

    let is_v6 = trimmed.contains(':');
    #[cfg(windows)]
    let candidates: Vec<(&str, Vec<&str>)> = if is_v6 {
        vec![(
            "tracert",
            vec!["-6", "-d", "-h", "20", "-w", "1500", trimmed],
        )]
    } else {
        vec![("tracert", vec!["-d", "-h", "20", "-w", "1500", trimmed])]
    };

    #[cfg(not(windows))]
    let candidates: Vec<(&str, Vec<&str>)> = if is_v6 {
        vec![
            ("mtr", vec!["-6", "-n", "-r", "-c", "3", "-w", trimmed]),
            (
                "traceroute",
                vec!["-6", "-n", "-m", "20", "-w", "2", "-q", "2", trimmed],
            ),
            (
                "traceroute6",
                vec!["-n", "-m", "20", "-w", "2", "-q", "2", trimmed],
            ),
        ]
    } else {
        vec![
            ("mtr", vec!["-4", "-n", "-r", "-c", "3", "-w", trimmed]),
            (
                "traceroute",
                vec!["-n", "-m", "20", "-w", "2", "-q", "2", trimmed],
            ),
        ]
    };

    // Fallback chain: mtr -> traceroute -> traceroute6 (or tracert on Windows) -> built-in UDP TTL probe
    let mut last_err: Option<String> = None;
    for (bin, args) in candidates {
        match Command::new(bin).args(&args).output() {
            Ok(out) => {
                let text = String::from_utf8_lossy(&out.stdout).to_string();
                let hops = parse_trace_output(&text);
                if !hops.is_empty() || out.status.success() {
                    return RouteTracePayload {
                        target: trimmed.to_owned(),
                        tool: bin.to_owned(),
                        hops,
                        route_type: String::new(),
                        route_evidence: String::new(),
                        error: if out.status.success() {
                            None
                        } else {
                            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
                            if stderr.is_empty() {
                                None
                            } else {
                                Some(stderr)
                            }
                        },
                        tested_at: Utc::now(),
                    };
                }
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
                last_err = Some(if stderr.is_empty() {
                    format!("{bin} returned empty output")
                } else {
                    format!("{bin}: {stderr}")
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                last_err = Some(format!("failed to execute {bin}: {e}"));
                continue;
            }
        }
    }

    // Pure-Rust built-in UDP TTL-stepping fallback (works without mtr/traceroute if raw ICMP recv is allowed)
    match builtin_udp_trace(trimmed, is_v6) {
        Ok(hops) if !hops.is_empty() => RouteTracePayload {
            target: trimmed.to_owned(),
            tool: "builtin-udp".to_owned(),
            hops,
            route_type: String::new(),
            route_evidence: String::new(),
            error: None,
            tested_at: Utc::now(),
        },
        Ok(_) => RouteTracePayload {
            target: trimmed.to_owned(),
            tool: "builtin-udp".to_owned(),
            hops: Vec::new(),
            route_type: String::new(),
            route_evidence: String::new(),
            error: Some(format!(
                "no hops captured ({}); install mtr/traceroute: apt install -y mtr-tiny traceroute",
                last_err.unwrap_or_else(|| "builtin-udp empty".to_owned())
            )),
            tested_at: Utc::now(),
        },
        Err(udp_err) => RouteTracePayload {
            target: trimmed.to_owned(),
            tool: "none".to_owned(),
            hops: Vec::new(),
            route_type: String::new(),
            route_evidence: String::new(),
            error: Some(format!(
                "route trace unavailable ({}; udp fallback: {udp_err}). Install: apt install -y mtr-tiny traceroute (or apk add mtr traceroute)",
                last_err.unwrap_or_else(|| "mtr/traceroute not installed".to_owned())
            )),
            tested_at: Utc::now(),
        },
    }
}

/// Built-in UDP TTL-stepping route probe fallback.
/// Sends UDP datagrams with TTL 1..=16 to high ports (33434+ttl) and captures
/// ICMP Time Exceeded / Destination Unreachable replies via raw ICMP socket.
fn builtin_udp_trace(target: &str, is_v6: bool) -> std::result::Result<Vec<RouteHop>, String> {
    use std::mem::MaybeUninit;
    use std::net::{IpAddr, SocketAddr, ToSocketAddrs, UdpSocket};
    use std::time::Instant;

    let dst_ip: IpAddr = if let Ok(ip) = target.parse::<IpAddr>() {
        ip
    } else {
        (target, 33434)
            .to_socket_addrs()
            .map_err(|e| format!("dns failed: {e}"))?
            .find(|a| a.is_ipv6() == is_v6)
            .map(|a| a.ip())
            .ok_or_else(|| "no matching address family".to_owned())?
    };

    if dst_ip.is_ipv6() {
        return Err("builtin UDP trace supports IPv4 only; install traceroute/mtr".to_owned());
    }
    let IpAddr::V4(target_v4) = dst_ip else {
        return Err("invalid IPv4 address".to_owned());
    };

    let icmp_sock = socket2::Socket::new(
        socket2::Domain::IPV4,
        socket2::Type::RAW,
        Some(socket2::Protocol::ICMPV4),
    )
    .map_err(|e| format!("raw ICMP socket unavailable ({e}; requires CAP_NET_RAW)"))?;
    icmp_sock
        .set_read_timeout(Some(Duration::from_millis(900)))
        .map_err(|e| format!("set_read_timeout failed: {e}"))?;

    let udp = UdpSocket::bind("0.0.0.0:0").map_err(|e| format!("udp bind failed: {e}"))?;
    let mut hops = Vec::new();
    let mut recv_buf = [MaybeUninit::<u8>::uninit(); 512];

    for ttl in 1u32..=16 {
        let _ = udp.set_ttl(ttl);
        let dst = SocketAddr::new(IpAddr::V4(target_v4), 33434 + ttl as u16);
        let started = Instant::now();
        let _ = udp.send_to(b"NODVANTA", dst);

        let mut found_ip: Option<String> = None;
        let mut rtt_ms: Option<f64> = None;
        let deadline = started + Duration::from_millis(900);
        while Instant::now() < deadline {
            match icmp_sock.recv_from(&mut recv_buf) {
                Ok((n, from)) => {
                    if n < 28 {
                        continue;
                    }
                    let raw =
                        unsafe { std::slice::from_raw_parts(recv_buf.as_ptr() as *const u8, n) };
                    let ihl = ((raw[0] & 0x0f) as usize) * 4;
                    if raw.len() < ihl + 8 {
                        continue;
                    }
                    let icmp_type = raw[ihl];
                    // 11 = Time Exceeded, 3 = Destination Unreachable (port unreachable at destination)
                    if icmp_type == 11 || icmp_type == 3 {
                        if let Some(addr) = from.as_socket_ipv4() {
                            found_ip = Some(addr.ip().to_string());
                            rtt_ms =
                                Some((started.elapsed().as_secs_f64() * 10000.0).round() / 10.0);
                            break;
                        }
                    }
                }
                Err(_) => break,
            }
        }

        let ip_str = found_ip.unwrap_or_else(|| "*".to_owned());
        let reached = ip_str == target_v4.to_string();
        hops.push(RouteHop {
            hop: ttl as u8,
            ip: ip_str,
            rtt_ms,
            asn: None,
            org: None,
            carrier: None,
        });
        if reached {
            break;
        }
    }

    Ok(hops)
}

pub fn parse_trace_output(raw: &str) -> Vec<RouteHop> {
    let mut hops = Vec::new();
    for line in raw.lines() {
        let s = line.trim();
        if s.is_empty() {
            continue;
        }
        // Match leading hop number (mtr: "1.|-- 10.0.0.1 ...", traceroute/tracert: "1  10.0.0.1 ...")
        let first_tok = s.split_whitespace().next().unwrap_or("");
        let hop_str = first_tok
            .trim_end_matches(".|--")
            .trim_end_matches('.')
            .trim_end_matches(':');
        let Ok(hop_num) = hop_str.parse::<u8>() else {
            continue;
        };
        if hop_num == 0 || hop_num > 64 {
            continue;
        }
        // Find first IP token in line
        let mut ip = String::from("*");
        let mut rtt_ms: Option<f64> = None;
        let tokens: Vec<&str> = s.split_whitespace().collect();
        for (idx, tok) in tokens.iter().enumerate().skip(1) {
            let cleaned = tok.trim_matches(|c| c == '(' || c == ')' || c == '[' || c == ']');
            if ip == "*" && cleaned.parse::<std::net::IpAddr>().is_ok() {
                ip = cleaned.to_owned();
            }
            // Extract RTT: either "<num> ms" or mtr numeric column after loss%
            if rtt_ms.is_none() {
                if let Some(ms_str) = cleaned.strip_suffix("ms") {
                    if let Ok(v) = ms_str.trim_start_matches('<').parse::<f64>() {
                        rtt_ms = Some(v);
                    }
                } else if *tok == "ms" && idx > 0 {
                    if let Ok(v) = tokens[idx - 1].trim_start_matches('<').parse::<f64>() {
                        rtt_ms = Some(v);
                    }
                }
            }
        }
        // mtr -r format: "1.|-- 10.0.0.1  0.0%  3  0.4  0.5  0.3  0.7  0.1" (Avg is col after Snt)
        if rtt_ms.is_none() && s.contains('%') {
            if let Some(pct_idx) = tokens.iter().position(|t| t.ends_with('%')) {
                // tokens[pct_idx + 2] is Last, tokens[pct_idx + 3] is Avg
                if let Some(avg_tok) = tokens.get(pct_idx + 3).or_else(|| tokens.get(pct_idx + 2)) {
                    if let Ok(v) = avg_tok.parse::<f64>() {
                        rtt_ms = Some(v);
                    }
                }
            }
        }
        hops.push(RouteHop {
            hop: hop_num,
            ip,
            rtt_ms,
            asn: None,
            org: None,
            carrier: None,
        });
    }
    hops
}

fn extract_trace_field(body: &str, key: &str) -> Option<String> {
    for line in body.lines() {
        if let Some(val) = line.trim().strip_prefix(key) {
            let v = val.trim();
            if !v.is_empty() {
                return Some(v.to_owned());
            }
        }
    }
    None
}

fn extract_between(hay: &str, start: &str, end: &str) -> Option<String> {
    let s = hay.find(start)? + start.len();
    let rest = &hay[s..];
    let e = rest.find(end)?;
    let v = rest[..e].trim();
    if v.is_empty() {
        None
    } else {
        Some(v.to_owned())
    }
}

pub async fn run_ip_unlock() -> IpUnlockPayload {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let egress_ip = match client.get("https://1.1.1.1/cdn-cgi/trace").send().await {
        Ok(r) => r
            .text()
            .await
            .ok()
            .and_then(|t| extract_trace_field(&t, "ip=")),
        Err(_) => None,
    };

    let (nf, dp, yt, gpt, claude, gemini, tt, sp, steam) = tokio::join!(
        probe_netflix(&client),
        probe_disney(&client),
        probe_youtube(&client),
        probe_chatgpt(&client),
        probe_claude(&client),
        probe_gemini(&client),
        probe_tiktok(&client),
        probe_spotify(&client),
        probe_steam(&client),
    );

    IpUnlockPayload {
        egress_ip,
        services: vec![nf, dp, yt, gpt, claude, gemini, tt, sp, steam],
        tested_at: Utc::now(),
    }
}

async fn probe_netflix(client: &reqwest::Client) -> UnlockServiceResult {
    // 81280792 = non-original licensed title; 80018499 = Netflix original
    let full = client
        .get("https://www.netflix.com/title/81280792")
        .send()
        .await;
    match full {
        Ok(resp) => {
            let code = resp.status().as_u16();
            let region = resp
                .headers()
                .get("x-originating-url")
                .and_then(|v| v.to_str().ok())
                .and_then(|u| {
                    let after = u.split("netflix.com/").nth(1)?;
                    let seg = after.split('/').next()?;
                    if seg.len() >= 2
                        && seg.chars().take(2).all(|c| c.is_ascii_alphabetic())
                        && seg != "title"
                    {
                        Some(seg.split('-').next().unwrap_or(seg).to_ascii_uppercase())
                    } else {
                        Some("US".to_owned())
                    }
                });
            if code == 200 {
                return UnlockServiceResult {
                    service: "Netflix".into(),
                    status: "unlocked".into(),
                    region,
                    detail: "Full catalog (81280792)".into(),
                };
            }
            if code == 404 {
                // Check Originals only
                if let Ok(orig) = client
                    .get("https://www.netflix.com/title/80018499")
                    .send()
                    .await
                {
                    if orig.status().as_u16() == 200 {
                        return UnlockServiceResult {
                            service: "Netflix".into(),
                            status: "originals_only".into(),
                            region,
                            detail: "Originals only (80018499)".into(),
                        };
                    }
                }
                return UnlockServiceResult {
                    service: "Netflix".into(),
                    status: "blocked".into(),
                    region: None,
                    detail: format!("HTTP {code}"),
                };
            }
            UnlockServiceResult {
                service: "Netflix".into(),
                status: if code == 403 {
                    "blocked".into()
                } else {
                    "unknown".into()
                },
                region: None,
                detail: format!("HTTP {code}"),
            }
        }
        Err(_) => UnlockServiceResult {
            service: "Netflix".into(),
            status: "unknown".into(),
            region: None,
            detail: "timeout/network".into(),
        },
    }
}

async fn probe_disney(client: &reqwest::Client) -> UnlockServiceResult {
    match client.get("https://www.disneyplus.com/").send().await {
        Ok(resp) => {
            let final_url = resp.url().as_str().to_owned();
            let code = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            if final_url.contains("unavailable")
                || body.contains("Disney+ is not available")
                || code == 403
            {
                return UnlockServiceResult {
                    service: "Disney+".into(),
                    status: "blocked".into(),
                    region: None,
                    detail: format!("HTTP {code}"),
                };
            }
            let region = extract_between(&body, "\"countryCode\":\"", "\"").or_else(|| {
                final_url
                    .split("disneyplus.com/")
                    .nth(1)
                    .and_then(|s| s.split('/').next())
                    .and_then(|seg| seg.split('-').nth(1))
                    .map(|r| r.to_ascii_uppercase())
            });
            if region.is_some() {
                UnlockServiceResult {
                    service: "Disney+".into(),
                    status: "unlocked".into(),
                    region,
                    detail: "Region verified".into(),
                }
            } else {
                UnlockServiceResult {
                    service: "Disney+".into(),
                    status: "unknown".into(),
                    region: None,
                    detail: format!("HTTP {code} (no region field)"),
                }
            }
        }
        Err(_) => UnlockServiceResult {
            service: "Disney+".into(),
            status: "unknown".into(),
            region: None,
            detail: "timeout/network".into(),
        },
    }
}

async fn probe_youtube(client: &reqwest::Client) -> UnlockServiceResult {
    match client.get("https://www.youtube.com/premium").send().await {
        Ok(resp) => {
            let body = resp.text().await.unwrap_or_default();
            let gl = extract_between(&body, "\"INNERTUBE_CONTEXT_GL\":\"", "\"");
            if body.contains("Premium is not available in your country")
                || body.contains("YouTube Premium is not available")
            {
                return UnlockServiceResult {
                    service: "YouTube Premium".into(),
                    status: "blocked".into(),
                    region: gl,
                    detail: "Country unsupported".into(),
                };
            }
            if let Some(r) = gl {
                UnlockServiceResult {
                    service: "YouTube Premium".into(),
                    status: "unlocked".into(),
                    region: Some(r),
                    detail: "GL verified".into(),
                }
            } else {
                UnlockServiceResult {
                    service: "YouTube Premium".into(),
                    status: "unknown".into(),
                    region: None,
                    detail: "No GL field".into(),
                }
            }
        }
        Err(_) => UnlockServiceResult {
            service: "YouTube Premium".into(),
            status: "unknown".into(),
            region: None,
            detail: "timeout/network".into(),
        },
    }
}

async fn probe_chatgpt(client: &reqwest::Client) -> UnlockServiceResult {
    let trace = client.get("https://chatgpt.com/cdn-cgi/trace").send().await;
    let loc = match trace {
        Ok(r) => r
            .text()
            .await
            .ok()
            .and_then(|t| extract_trace_field(&t, "loc=")),
        Err(_) => None,
    };
    let Some(region) = loc else {
        return UnlockServiceResult {
            service: "ChatGPT".into(),
            status: "unknown".into(),
            region: None,
            detail: "trace unreachable".into(),
        };
    };
    let blocked_regions = ["CN", "HK", "MO", "RU", "KP", "IR", "SY", "BY", "CU"];
    if blocked_regions.contains(&region.as_str()) {
        return UnlockServiceResult {
            service: "ChatGPT".into(),
            status: "blocked".into(),
            region: Some(region),
            detail: "Unsupported region".into(),
        };
    }
    UnlockServiceResult {
        service: "ChatGPT".into(),
        status: "unlocked".into(),
        region: Some(region),
        detail: "Trace loc verified".into(),
    }
}

async fn probe_claude(client: &reqwest::Client) -> UnlockServiceResult {
    let trace = client.get("https://claude.ai/cdn-cgi/trace").send().await;
    let loc = match trace {
        Ok(r) => r
            .text()
            .await
            .ok()
            .and_then(|t| extract_trace_field(&t, "loc=")),
        Err(_) => None,
    };
    let Some(region) = loc else {
        return UnlockServiceResult {
            service: "Claude".into(),
            status: "unknown".into(),
            region: None,
            detail: "trace unreachable".into(),
        };
    };
    let blocked_regions = ["CN", "HK", "MO", "RU", "KP", "IR", "SY", "BY", "CU"];
    if blocked_regions.contains(&region.as_str()) {
        return UnlockServiceResult {
            service: "Claude".into(),
            status: "blocked".into(),
            region: Some(region),
            detail: "Unsupported region".into(),
        };
    }
    UnlockServiceResult {
        service: "Claude".into(),
        status: "unlocked".into(),
        region: Some(region),
        detail: "Trace loc verified".into(),
    }
}

async fn probe_gemini(client: &reqwest::Client) -> UnlockServiceResult {
    match client.get("https://gemini.google.com/").send().await {
        Ok(resp) => {
            let body = resp.text().await.unwrap_or_default();
            let region = extract_between(&body, ",2,1,200,\"", "\"")
                .filter(|r| r.len() == 3 && r.chars().all(|c| c.is_ascii_uppercase()));
            if body.contains("45631641,null,true") {
                UnlockServiceResult {
                    service: "Gemini".into(),
                    status: "unlocked".into(),
                    region,
                    detail: "Feature flag verified".into(),
                }
            } else if body.contains("Gemini isn't currently supported")
                || body.contains("45631641,null,false")
            {
                UnlockServiceResult {
                    service: "Gemini".into(),
                    status: "blocked".into(),
                    region,
                    detail: "Region unsupported".into(),
                }
            } else {
                UnlockServiceResult {
                    service: "Gemini".into(),
                    status: "unknown".into(),
                    region,
                    detail: "Inconclusive response".into(),
                }
            }
        }
        Err(_) => UnlockServiceResult {
            service: "Gemini".into(),
            status: "unknown".into(),
            region: None,
            detail: "timeout/network".into(),
        },
    }
}

async fn probe_tiktok(client: &reqwest::Client) -> UnlockServiceResult {
    match client.get("https://www.tiktok.com/").send().await {
        Ok(resp) => {
            let code = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            if let Some(r) = extract_between(&body, "\"region\":\"", "\"") {
                if r == "CN" || r == "HK" {
                    return UnlockServiceResult {
                        service: "TikTok".into(),
                        status: "blocked".into(),
                        region: Some(r),
                        detail: "Blocked region".into(),
                    };
                }
                return UnlockServiceResult {
                    service: "TikTok".into(),
                    status: "unlocked".into(),
                    region: Some(r),
                    detail: "Region field verified".into(),
                };
            }
            UnlockServiceResult {
                service: "TikTok".into(),
                status: if code == 403 {
                    "blocked".into()
                } else {
                    "unknown".into()
                },
                region: None,
                detail: format!("HTTP {code}"),
            }
        }
        Err(_) => UnlockServiceResult {
            service: "TikTok".into(),
            status: "unknown".into(),
            region: None,
            detail: "timeout/network".into(),
        },
    }
}

async fn probe_spotify(client: &reqwest::Client) -> UnlockServiceResult {
    match client.get("https://www.spotify.com/").send().await {
        Ok(resp) => {
            let final_url = resp.url().as_str().to_owned();
            let code = resp.status().as_u16();
            let region = final_url
                .split("spotify.com/")
                .nth(1)
                .and_then(|s| s.split('/').next())
                .and_then(|seg| {
                    let r = seg.split('-').next().unwrap_or(seg);
                    if r.len() == 2 && r.chars().all(|c| c.is_ascii_alphabetic()) {
                        Some(r.to_ascii_uppercase())
                    } else {
                        None
                    }
                });
            if final_url.contains("not-available") || code == 403 {
                return UnlockServiceResult {
                    service: "Spotify".into(),
                    status: "blocked".into(),
                    region,
                    detail: format!("HTTP {code}"),
                };
            }
            if region.is_some() {
                UnlockServiceResult {
                    service: "Spotify".into(),
                    status: "unlocked".into(),
                    region,
                    detail: "Locale redirect verified".into(),
                }
            } else {
                UnlockServiceResult {
                    service: "Spotify".into(),
                    status: "unknown".into(),
                    region: None,
                    detail: format!("HTTP {code}"),
                }
            }
        }
        Err(_) => UnlockServiceResult {
            service: "Spotify".into(),
            status: "unknown".into(),
            region: None,
            detail: "timeout/network".into(),
        },
    }
}

async fn probe_steam(client: &reqwest::Client) -> UnlockServiceResult {
    match client
        .get("https://store.steampowered.com/app/730/")
        .send()
        .await
    {
        Ok(resp) => {
            let body = resp.text().await.unwrap_or_default();
            let currency = extract_between(&body, "itemprop=\"priceCurrency\" content=\"", "\"")
                .or_else(|| extract_between(&body, "\"currency\":\"", "\""));
            if let Some(cur) = currency {
                UnlockServiceResult {
                    service: "Steam".into(),
                    status: "unlocked".into(),
                    region: Some(cur),
                    detail: "Store currency verified".into(),
                }
            } else {
                UnlockServiceResult {
                    service: "Steam".into(),
                    status: "unknown".into(),
                    region: None,
                    detail: "No currency field".into(),
                }
            }
        }
        Err(_) => UnlockServiceResult {
            service: "Steam".into(),
            status: "unknown".into(),
            region: None,
            detail: "timeout/network".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mtr_and_traceroute_hops_accurately() {
        let mtr = "\
HOST: hk-vps                      Loss%   Snt   Last   Avg  Best  Wrst StDev
  1.|-- 10.0.0.1                   0.0%     3    0.4   0.5   0.3   0.7   0.1
  2.|-- ???                       100.0     3    0.0   0.0   0.0   0.0   0.0
  3.|-- 59.43.187.1                0.0%     3   11.2  11.4  11.0  11.9   0.4
";
        let hops = parse_trace_output(mtr);
        assert_eq!(hops.len(), 3);
        assert_eq!(hops[0].hop, 1);
        assert_eq!(hops[0].ip, "10.0.0.1");
        assert_eq!(hops[0].rtt_ms, Some(0.5));
        assert_eq!(hops[1].ip, "*");
        assert_eq!(hops[2].ip, "59.43.187.1");
        assert_eq!(hops[2].rtt_ms, Some(11.4));
    }
}
