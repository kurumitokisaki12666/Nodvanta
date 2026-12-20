use reqwest::{Client, Url};
use serde::Deserialize;
use std::time::{Duration, Instant};
use tokio::{
    net::{lookup_host, TcpStream},
    time::{sleep, timeout},
};

#[derive(Deserialize)]
struct Job {
    id: i64,
    issued: i64,
    kind: String,
    target: String,
    timeout_sec: u64,
    expected_status: Option<u16>,
    keyword: String,
}
async fn run(j: &Job, c: &Client) -> anyhow::Result<bool> {
    let target = &j.target;
    Ok(match j.kind.as_str() {
        "http" => {
            let mut res = c.get(target).send().await?;
            if !j
                .expected_status
                .map_or_else(|| res.status().is_success(), |code| res.status() == code)
            {
                return Ok(false);
            }
            if j.keyword.is_empty() {
                return Ok(true);
            }
            let mut body = Vec::new();
            while let Some(chunk) = res.chunk().await? {
                if body.len() + chunk.len() > 1048576 {
                    return Ok(false);
                }
                body.extend_from_slice(&chunk);
            }
            String::from_utf8_lossy(&body).contains(&j.keyword)
        }
        "dns" => lookup_host((super::extract_host_for_icmp(target), 0))
            .await?
            .next()
            .is_some(),
        "tcp" => TcpStream::connect(super::normalize_tcp_target(target))
            .await
            .is_ok(),
        "ping" => {
            let host = super::extract_host_for_icmp(target);
            let res = if host.parse::<std::net::Ipv6Addr>().is_ok() {
                super::probe_carrier_icmpv6(target.clone(), 8).await
            } else {
                super::probe_carrier_icmp(target.clone(), 4).await
            };
            matches!(res, Ok(Some(stat)) if stat.loss_percent < 100.0)
        }
        _ => false,
    })
}
pub fn start(mut url: Url, token: String) {
    let Ok(allowed) = std::env::var("NODVANTA_CHECK_TARGETS") else {
        return;
    };
    if allowed.trim().is_empty() {
        return;
    }
    url.path_segments_mut()
        .expect("heartbeat URL")
        .pop()
        .push("probes");
    tokio::spawn(async move {
        let Ok(client) = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(65))
            .build()
        else {
            return;
        };
        loop {
            sleep(Duration::from_secs(5)).await;
            let Ok(response) = client.get(url.clone()).bearer_auth(&token).send().await else {
                continue;
            };
            if !response.status().is_success() {
                continue;
            }
            let Ok(jobs) = response.json::<Vec<Job>>().await else {
                continue;
            };
            for j in jobs {
                let key = format!("{}:{}", j.kind, j.target);
                if !allowed.split(',').any(|a| a.trim() == key) {
                    continue;
                }
                let start = Instant::now();
                let ok = matches!(
                    timeout(
                        Duration::from_secs(j.timeout_sec.clamp(1, 60)),
                        run(&j, &client)
                    )
                    .await,
                    Ok(Ok(true))
                );
                let body = serde_json::json!({"id":j.id,"issued":j.issued,"ok":ok,"latency":start.elapsed().as_millis()});
                let _ = client
                    .post(url.clone())
                    .bearer_auth(&token)
                    .json(&body)
                    .send()
                    .await;
            }
        }
    });
}
