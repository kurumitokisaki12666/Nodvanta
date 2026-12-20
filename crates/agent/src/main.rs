use anyhow::Result;
use chrono::Utc;
use nodvanta_common::Telemetry;
use std::{env, time::Duration};
use sysinfo::{Disks, Networks, System};

#[tokio::main]
async fn main() -> Result<()> {
    let endpoint = env::var("NODVANTA_SERVER").unwrap_or_else(|_| "http://127.0.0.1:8080".into());
    let node_id = env::var("NODVANTA_NODE_ID")
        .unwrap_or_else(|_| System::host_name().unwrap_or_else(|| "unnamed-node".into()));
    let interval = env::var("NODVANTA_INTERVAL_SECONDS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(30)
        .max(5);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;
    let mut system = System::new_all();

    loop {
        system.refresh_all();
        tokio::time::sleep(Duration::from_millis(300)).await;
        system.refresh_cpu_usage();
        let disks = Disks::new_with_refreshed_list();
        let disk_total_bytes = disks.iter().map(|d| d.total_space()).sum();
        let disk_used_bytes = disks
            .iter()
            .map(|d| d.total_space().saturating_sub(d.available_space()))
            .sum();
        let networks = Networks::new_with_refreshed_list();
        let network_rx_bytes = networks.iter().map(|(_, n)| n.total_received()).sum();
        let network_tx_bytes = networks.iter().map(|(_, n)| n.total_transmitted()).sum();
        let telemetry = Telemetry {
            hostname: System::host_name().unwrap_or_else(|| node_id.clone()),
            os_name: System::name().unwrap_or_else(|| "unknown".into()),
            cpu_percent: system.global_cpu_usage(),
            memory_total_bytes: system.total_memory(),
            memory_used_bytes: system.used_memory(),
            disk_total_bytes,
            disk_used_bytes,
            network_rx_bytes,
            network_tx_bytes,
            uptime_seconds: System::uptime(),
            observed_at: Utc::now(),
        };
        let url = format!(
            "{}/api/v1/nodes/{}/heartbeat",
            endpoint.trim_end_matches('/'),
            node_id
        );
        if let Err(error) = client
            .post(url)
            .json(&telemetry)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
        {
            eprintln!("heartbeat failed: {error:#}");
        }
        tokio::time::sleep(Duration::from_secs(interval)).await;
    }
}
