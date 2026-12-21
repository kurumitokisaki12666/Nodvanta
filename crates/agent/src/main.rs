mod diag;

use anyhow::Result;
use chrono::{DateTime, Utc};
use nodvanta_common::{
    valid_node_id, ContainerStat, DiskMountTelemetry, HeartbeatResponse, SanwangCarrierStat,
    SanwangTargetsConfig, SanwangTelemetry, Telemetry, DEFAULT_SANWANG_INTERVAL_SEC,
};
use reqwest::Url;
use std::{
    collections::HashSet,
    env,
    io::ErrorKind,
    mem::MaybeUninit,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6, ToSocketAddrs, UdpSocket},
    sync::Arc,
    time::{Duration, Instant},
};
use sysinfo::{
    Components, CpuRefreshKind, Disks, MemoryRefreshKind, Networks, RefreshKind, System,
};
use tokio::sync::{Notify, RwLock};

const AGENT_VERSION: &str = env!("CARGO_PKG_VERSION");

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
    let token = env::var("NODVANTA_NODE_TOKEN")?;
    if !valid_node_id(&node_id) {
        anyhow::bail!(
            "NODVANTA_NODE_ID must contain lowercase letters, digits, '-' or '_' (max 63 chars)"
        );
    }
    let mut heartbeat_url = Url::parse(&endpoint)?;
    heartbeat_url
        .path_segments_mut()
        .map_err(|_| anyhow::anyhow!("NODVANTA_SERVER must be a hierarchical URL"))?
        .pop_if_empty()
        .extend(["api", "v1", "nodes", node_id.as_str(), "heartbeat"]);
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;

    probes::start(heartbeat_url.clone(), token.clone());
    let mut system = System::new_with_specifics(
        RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::everything())
            .with_memory(MemoryRefreshKind::everything()),
    );
    let mut disks = Disks::new_with_refreshed_list();
    let mut networks = Networks::new_with_refreshed_list();
    let mut components = Components::new_with_refreshed_list();

    // Short initial CPU warmup so first heartbeat has a real CPU reading
    tokio::time::sleep(Duration::from_millis(300)).await;

    let mut prev_net: Option<(u64, u64, Instant)> = None;
    let mut prev_disk_io: Option<(u64, u64, Instant)> =
        read_disk_io_bytes().map(|(r, w)| (r, w, Instant::now()));

    let static_os = System::long_os_version()
        .or_else(System::name)
        .unwrap_or_else(|| "unknown".into());
    let static_kernel = System::kernel_version().unwrap_or_default();
    let static_arch = std::env::consts::ARCH.to_owned();
    let docker_enabled = env::var("NODVANTA_ENABLE_DOCKER_STATS")
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let sanwang_enabled = env::var("NODVANTA_ENABLE_SANWANG")
        .map(|v| !v.eq_ignore_ascii_case("false"))
        .unwrap_or(true);
    let sanwang_interval_override = env::var("NODVANTA_SANWANG_INTERVAL_SECONDS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map(|v| v.max(5));

    let sanwang_targets = Arc::new(RwLock::new(SanwangTargetsConfig::default()));
    let sanwang_latest: Arc<RwLock<Option<SanwangTelemetry>>> = Arc::new(RwLock::new(None));
    let sanwang_notify = Arc::new(Notify::new());

    if sanwang_enabled {
        let mut init_snap = SanwangTelemetry::default();
        match check_icmp_capability() {
            Ok(kind) => {
                eprintln!("nodvanta-agent: ICMPv4 probe self-check OK (socket={kind})");
            }
            Err(reason) => {
                eprintln!(
                    "nodvanta-agent: ICMPv4 probe unavailable ({reason}). Grant CAP_NET_RAW (systemd AmbientCapabilities=CAP_NET_RAW or Docker --cap-add NET_RAW) or switch probe mode to tcp."
                );
                init_snap.available = false;
                init_snap.error = Some(reason);
            }
        }
        match check_icmpv6_capability() {
            Ok(kind) => {
                eprintln!("nodvanta-agent: ICMPv6 probe self-check OK (socket={kind})");
                init_snap.v6_available = true;
            }
            Err(reason) => {
                eprintln!("nodvanta-agent: ICMPv6 probe unavailable ({reason}).");
                init_snap.v6_available = false;
                init_snap.v6_error = Some(reason);
            }
        }
        if !init_snap.available || !init_snap.v6_available {
            *sanwang_latest.write().await = Some(init_snap);
        }
        let targets_bg = Arc::clone(&sanwang_targets);
        let latest_bg = Arc::clone(&sanwang_latest);
        let notify_bg = Arc::clone(&sanwang_notify);
        tokio::spawn(async move {
            sanwang_probe_loop(targets_bg, latest_bg, notify_bg, sanwang_interval_override).await;
        });
    }

    loop {
        let now = Instant::now();
        system.refresh_cpu_usage();
        system.refresh_memory();
        disks.refresh(true);
        networks.refresh(true);
        components.refresh(false);

        let raw_disks: Vec<DiskMountTelemetry> = disks
            .iter()
            .map(|d| {
                let mount_point = d.mount_point().to_string_lossy().into_owned();
                let raw_dev = d.name().to_string_lossy().into_owned();
                let device = canonicalize_device_name(&raw_dev);
                let (total, used) = statvfs_disk_usage(&mount_point).unwrap_or_else(|| {
                    let t = d.total_space();
                    let u = t.saturating_sub(d.available_space());
                    (t, u)
                });
                DiskMountTelemetry {
                    mount_point,
                    device,
                    fs_type: d.file_system().to_string_lossy().into_owned(),
                    total_bytes: total,
                    used_bytes: used.min(total),
                }
            })
            .collect();
        let deduped_disks = deduplicate_disks(raw_disks);
        let disk_total_bytes = deduped_disks.iter().map(|d| d.total_bytes).sum();
        let disk_used_bytes = deduped_disks.iter().map(|d| d.used_bytes).sum();

        let (network_rx_bytes, network_tx_bytes) = sum_network_bytes(&networks);
        let (network_rx_bps, network_tx_bps) = match prev_net {
            Some((prev_rx, prev_tx, prev_at)) => {
                let elapsed = now.duration_since(prev_at).as_secs_f64();
                (
                    compute_rate_bps(prev_rx, network_rx_bytes, elapsed),
                    compute_rate_bps(prev_tx, network_tx_bytes, elapsed),
                )
            }
            None => (0, 0),
        };
        prev_net = Some((network_rx_bytes, network_tx_bytes, now));

        let (disk_read_bps, disk_write_bps) = match (read_disk_io_bytes(), prev_disk_io) {
            (Some((r, w)), Some((pr, pw, prev_at))) => {
                let elapsed = now.duration_since(prev_at).as_secs_f64();
                prev_disk_io = Some((r, w, now));
                (
                    compute_rate_bps(pr, r, elapsed),
                    compute_rate_bps(pw, w, elapsed),
                )
            }
            (Some((r, w)), None) => {
                prev_disk_io = Some((r, w, now));
                (0, 0)
            }
            _ => (0, 0),
        };

        let cpu_cores: Vec<f32> = system
            .cpus()
            .iter()
            .map(|c| c.cpu_usage().clamp(0.0, 100.0))
            .collect();
        let cpu_percent = system.global_cpu_usage().clamp(0.0, 100.0);

        let load_avg = read_load_average();

        let sanwang = if sanwang_enabled {
            sanwang_latest.read().await.clone()
        } else {
            None
        };

        let telemetry = Telemetry {
            hostname: System::host_name().unwrap_or_else(|| node_id.clone()),
            os_name: static_os.clone(),
            cpu_percent,
            memory_total_bytes: system.total_memory(),
            memory_used_bytes: system.used_memory().min(system.total_memory()),
            disk_total_bytes,
            disk_used_bytes,
            network_rx_bytes,
            network_tx_bytes,
            uptime_seconds: System::uptime(),
            observed_at: Utc::now(),
            cpu_cores,
            load_avg,
            swap_total_bytes: system.total_swap(),
            swap_used_bytes: system.used_swap().min(system.total_swap()),
            disks: deduped_disks,
            network_rx_bps,
            network_tx_bps,
            disk_read_bps,
            disk_write_bps,
            process_count: count_processes(),
            temperature_celsius: read_temperature(&components),
            ipv4: detect_local_ip("0.0.0.0:0", "1.1.1.1:80"),
            ipv6: detect_local_ip("[::]:0", "[2606:4700:4700::1111]:80"),
            kernel_version: static_kernel.clone(),
            arch: static_arch.clone(),
            agent_version: AGENT_VERSION.to_owned(),
            containers: if docker_enabled {
                collect_docker_stats().await
            } else {
                Vec::new()
            },
            sanwang,
        };

        match client
            .post(heartbeat_url.clone())
            .bearer_auth(&token)
            .json(&telemetry)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
        {
            Ok(resp) => {
                if let Ok(hb) = resp.json::<HeartbeatResponse>().await {
                    let mut guard = sanwang_targets.write().await;
                    if *guard != hb.sanwang_targets {
                        *guard = hb.sanwang_targets;
                        drop(guard);
                        sanwang_notify.notify_one();
                    } else {
                        drop(guard);
                    }
                    for job in hb.diag_jobs {
                        let c = client.clone();
                        let s = endpoint.clone();
                        let nid = node_id.clone();
                        let tok = token.clone();
                        tokio::spawn(async move {
                            diag::execute_and_report(c, s, nid, tok, job).await;
                        });
                    }
                }
            }
            Err(error) => {
                eprintln!("heartbeat failed: {error:#}");
            }
        }
        tokio::time::sleep(Duration::from_secs(interval)).await;
    }
}

fn canonicalize_device_name(device: &str) -> String {
    #[cfg(unix)]
    {
        if device.starts_with("/dev/") {
            if let Ok(canon) = std::fs::canonicalize(device) {
                return canon.to_string_lossy().into_owned();
            }
        }
    }
    device.to_owned()
}

/// On Unix/Linux, compute df-compatible disk usage:
/// total = f_blocks * f_frsize, used = (f_blocks - f_bfree) * f_frsize.
/// Unlike sysinfo's (total - available), this excludes ext4 root-reserved blocks
/// from "used", matching `df -B1` output.
#[cfg(unix)]
fn statvfs_disk_usage(mount_point: &str) -> Option<(u64, u64)> {
    use std::ffi::CString;
    let c_path = CString::new(mount_point).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) };
    if rc != 0 {
        return None;
    }
    let frsize = if stat.f_frsize > 0 {
        stat.f_frsize as u64
    } else {
        stat.f_bsize as u64
    };
    let blocks = stat.f_blocks as u64;
    let bfree = stat.f_bfree as u64;
    let total = blocks.saturating_mul(frsize);
    let used = blocks.saturating_sub(bfree).saturating_mul(frsize);
    Some((total, used))
}

#[cfg(not(unix))]
fn statvfs_disk_usage(_mount_point: &str) -> Option<(u64, u64)> {
    None
}

fn is_pseudo_fs(fs_type: &str) -> bool {
    let lower = fs_type.to_ascii_lowercase();
    if lower.starts_with("fuse.") || lower.starts_with("cgroup") || lower.starts_with("nfs") {
        return true;
    }
    matches!(
        lower.as_str(),
        "tmpfs"
            | "devtmpfs"
            | "overlay"
            | "overlayfs"
            | "squashfs"
            | "proc"
            | "sysfs"
            | "ramfs"
            | "devfs"
            | "autofs"
            | "tracefs"
            | "debugfs"
            | "mqueue"
            | "hugetlbfs"
            | "pstore"
            | "securityfs"
            | "fusectl"
            | "configfs"
            | "nsfs"
            | "efivarfs"
            | "bpf"
            | "binfmt_misc"
            | "rpc_pipefs"
            | "cifs"
            | "smb3"
            | "smbfs"
            | "9p"
            | "iso9660"
            | "udf"
    )
}

fn is_excluded_mount(mount_point: &str, device: &str) -> bool {
    if device.starts_with("/dev/loop") {
        return true;
    }
    if mount_point == "/boot"
        || mount_point.starts_with("/boot/")
        || mount_point.starts_with("/snap/")
        || mount_point.starts_with("/run/")
        || mount_point.starts_with("/sys/")
        || mount_point.starts_with("/proc/")
        || mount_point.starts_with("/dev/")
        || mount_point.starts_with("/var/lib/docker/")
        || mount_point.starts_with("/var/lib/containerd/")
    {
        return true;
    }
    false
}

pub fn deduplicate_disks(mut disks: Vec<DiskMountTelemetry>) -> Vec<DiskMountTelemetry> {
    // Sort by mount_point length ascending so "/" wins over deeper bind mounts
    disks.sort_by(|a, b| {
        a.mount_point
            .len()
            .cmp(&b.mount_point.len())
            .then_with(|| a.mount_point.cmp(&b.mount_point))
    });
    let mut seen_devices = HashSet::new();
    let mut seen_mounts = HashSet::new();
    let mut result = Vec::new();
    for disk in disks {
        if disk.total_bytes == 0
            || is_pseudo_fs(&disk.fs_type)
            || is_excluded_mount(&disk.mount_point, &disk.device)
        {
            continue;
        }
        if !disk.device.is_empty() && !seen_devices.insert(disk.device.clone()) {
            continue;
        }
        if !seen_mounts.insert(disk.mount_point.clone()) {
            continue;
        }
        result.push(disk);
    }
    result
}

fn is_loopback_iface(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "lo" || lower.starts_with("lo0") || lower.contains("loopback")
}

fn sum_network_bytes(networks: &Networks) -> (u64, u64) {
    let mut rx = 0u64;
    let mut tx = 0u64;
    let mut non_loopback_found = false;
    for (name, data) in networks.iter() {
        if !is_loopback_iface(name) {
            non_loopback_found = true;
            rx = rx.saturating_add(data.total_received());
            tx = tx.saturating_add(data.total_transmitted());
        }
    }
    if !non_loopback_found {
        for data in networks.values() {
            rx = rx.saturating_add(data.total_received());
            tx = tx.saturating_add(data.total_transmitted());
        }
    }
    (rx, tx)
}

pub fn compute_rate_bps(prev: u64, current: u64, elapsed_secs: f64) -> u64 {
    if elapsed_secs <= 0.0 || !elapsed_secs.is_finite() || current < prev {
        return 0;
    }
    ((current - prev) as f64 / elapsed_secs).round() as u64
}

pub fn parse_proc_loadavg(content: &str) -> Option<[f64; 3]> {
    let mut parts = content.split_whitespace();
    let one: f64 = parts.next()?.parse().ok()?;
    let five: f64 = parts.next()?.parse().ok()?;
    let fifteen: f64 = parts.next()?.parse().ok()?;
    if [one, five, fifteen]
        .iter()
        .all(|v| v.is_finite() && *v >= 0.0)
    {
        Some([one, five, fifteen])
    } else {
        None
    }
}

fn read_load_average() -> Option<[f64; 3]> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(content) = std::fs::read_to_string("/proc/loadavg") {
            if let Some(parsed) = parse_proc_loadavg(&content) {
                return Some(parsed);
            }
        }
        // Fallback to libc::getloadavg checking exact return code (never fabricate [0,0,0])
        let mut avg = [0.0f64; 3];
        let rc = unsafe { libc::getloadavg(avg.as_mut_ptr(), 3) };
        if rc == 3 && avg.iter().all(|v| v.is_finite() && *v >= 0.0) {
            return Some(avg);
        }
        None
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let mut avg = [0.0f64; 3];
        let rc = unsafe { libc::getloadavg(avg.as_mut_ptr(), 3) };
        if rc == 3 && avg.iter().all(|v| v.is_finite() && *v >= 0.0) {
            Some(avg)
        } else {
            None
        }
    }
    #[cfg(not(unix))]
    {
        None
    }
}

fn count_processes() -> u32 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = std::fs::read_dir("/proc") {
            let count = entries
                .flatten()
                .filter(|e| {
                    e.file_name()
                        .to_str()
                        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                })
                .count();
            return count.min(u32::MAX as usize) as u32;
        }
        0
    }
    #[cfg(not(target_os = "linux"))]
    {
        let mut s = System::new();
        s.refresh_processes_specifics(
            sysinfo::ProcessesToUpdate::All,
            true,
            sysinfo::ProcessRefreshKind::nothing(),
        );
        s.processes().len().min(u32::MAX as usize) as u32
    }
}

fn read_temperature(components: &Components) -> Option<f32> {
    let mut best: Option<f32> = None;
    for comp in components.iter() {
        if let Some(temp) = comp.temperature() {
            if temp.is_finite() && (-40.0..=150.0).contains(&temp) && temp > 0.0 {
                let label = comp.label().to_ascii_lowercase();
                if label.contains("cpu") || label.contains("package") || label.contains("core") {
                    return Some(temp);
                }
                if best.is_none() {
                    best = Some(temp);
                }
            }
        }
    }
    best
}

fn detect_local_ip(bind_addr: &str, remote_addr: &str) -> Option<String> {
    let socket = UdpSocket::bind(bind_addr).ok()?;
    socket.connect(remote_addr).ok()?;
    let ip = socket.local_addr().ok()?.ip();
    if ip.is_loopback() || ip.is_unspecified() {
        return None;
    }
    if let IpAddr::V6(v6) = ip {
        if (v6.segments()[0] & 0xffc0) == 0xfe80 {
            return None;
        }
    }
    Some(ip.to_string())
}

fn read_disk_io_bytes() -> Option<(u64, u64)> {
    #[cfg(target_os = "linux")]
    {
        let content = std::fs::read_to_string("/proc/diskstats").ok()?;
        Some(parse_proc_diskstats(&content))
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

pub fn parse_proc_diskstats(content: &str) -> (u64, u64) {
    let mut read_sectors = 0u64;
    let mut write_sectors = 0u64;
    for line in content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 10 {
            continue;
        }
        let dev = parts[2];
        // Skip partitions and pseudo devices (loop, ram, dm-) to avoid double counting
        if dev.starts_with("loop") || dev.starts_with("ram") {
            continue;
        }
        let is_whole_disk = (dev.starts_with("sd")
            || dev.starts_with("vd")
            || dev.starts_with("xvd")
            || dev.starts_with("hd"))
            && dev.bytes().last().is_some_and(|b| b.is_ascii_alphabetic())
            || (dev.starts_with("nvme") && !dev.contains('p'));
        if !is_whole_disk {
            continue;
        }
        if let (Ok(r), Ok(w)) = (parts[5].parse::<u64>(), parts[9].parse::<u64>()) {
            read_sectors = read_sectors.saturating_add(r);
            write_sectors = write_sectors.saturating_add(w);
        }
    }
    (
        read_sectors.saturating_mul(512),
        write_sectors.saturating_mul(512),
    )
}

async fn collect_docker_stats() -> Vec<ContainerStat> {
    let output = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::process::Command::new("docker")
            .args([
                "stats",
                "--no-stream",
                "--format",
                "{{.ID}}\t{{.Name}}\t{{.CPUPerc}}\t{{.MemUsage}}",
            ])
            .output(),
    )
    .await;
    let Ok(Ok(out)) = output else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 4 {
                return None;
            }
            let cpu = parts[2]
                .trim()
                .trim_end_matches('%')
                .parse::<f32>()
                .unwrap_or(0.0);
            Some(ContainerStat {
                id: parts[0].trim().chars().take(12).collect(),
                name: parts[1].trim().chars().take(128).collect(),
                status: "running".into(),
                cpu_percent: cpu.clamp(0.0, 10000.0),
                mem_usage: parts[3].trim().chars().take(64).collect(),
            })
        })
        .take(64)
        .collect()
}

fn open_icmp_socket() -> std::result::Result<(socket2::Socket, bool), std::io::Error> {
    use socket2::{Domain, Protocol, Socket, Type};
    match Socket::new(Domain::IPV4, Type::RAW, Some(Protocol::ICMPV4)) {
        Ok(sock) => Ok((sock, true)),
        Err(raw_err) => {
            #[cfg(unix)]
            {
                if let Ok(sock) = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::ICMPV4)) {
                    return Ok((sock, false));
                }
            }
            Err(raw_err)
        }
    }
}

fn classify_icmp_error(err: &std::io::Error) -> String {
    let raw = err.raw_os_error();
    if err.kind() == ErrorKind::PermissionDenied || matches!(raw, Some(1) | Some(13) | Some(10013))
    {
        "missing CAP_NET_RAW (permission denied)".to_owned()
    } else {
        format!("ICMP socket unavailable: {err}")
    }
}

fn check_icmp_capability() -> std::result::Result<&'static str, String> {
    match open_icmp_socket() {
        Ok((_sock, true)) => Ok("raw"),
        Ok((_sock, false)) => Ok("dgram"),
        Err(err) => Err(classify_icmp_error(&err)),
    }
}

fn open_icmpv6_socket() -> std::result::Result<(socket2::Socket, bool), std::io::Error> {
    use socket2::{Domain, Protocol, Socket, Type};
    match Socket::new(Domain::IPV6, Type::RAW, Some(Protocol::ICMPV6)) {
        Ok(sock) => Ok((sock, true)),
        Err(raw_err) => {
            #[cfg(unix)]
            {
                if let Ok(sock) = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::ICMPV6)) {
                    return Ok((sock, false));
                }
            }
            Err(raw_err)
        }
    }
}

fn check_icmpv6_capability() -> std::result::Result<&'static str, String> {
    match open_icmpv6_socket() {
        Ok((_sock, true)) => Ok("raw"),
        Ok((_sock, false)) => Ok("dgram"),
        Err(err) => Err(classify_icmp_error(&err)),
    }
}

pub fn extract_host_for_icmp(target: &str) -> &str {
    let trimmed = target.trim();
    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some((host, _)) = rest.split_once(']') {
            return host;
        }
    }
    if trimmed.parse::<IpAddr>().is_ok() {
        return trimmed;
    }
    if let Some((host, port)) = trimmed.rsplit_once(':') {
        if !host.is_empty() && !host.contains(':') && port.chars().all(|c| c.is_ascii_digit()) {
            return host;
        }
    }
    trimmed
}

pub fn normalize_tcp_target(target: &str) -> String {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with('[') {
        if let Some((_, rest)) = trimmed.split_once(']') {
            if rest.starts_with(':')
                && rest.len() > 1
                && rest[1..].chars().all(|c| c.is_ascii_digit())
            {
                return trimmed.to_owned();
            }
            return format!("{trimmed}:53");
        }
    }
    if let Ok(v6) = trimmed.parse::<Ipv6Addr>() {
        return format!("[{v6}]:53");
    }
    if let Some((host, port)) = trimmed.rsplit_once(':') {
        if !host.is_empty()
            && !host.contains(':')
            && !port.is_empty()
            && port.chars().all(|c| c.is_ascii_digit())
        {
            return trimmed.to_owned();
        }
    }
    format!("{trimmed}:53")
}

pub fn icmp_checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < data.len() {
        sum += u32::from(u16::from_be_bytes([data[i], data[i + 1]]));
        i += 2;
    }
    if i < data.len() {
        sum += u32::from(u16::from_be_bytes([data[i], 0]));
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

pub fn build_icmp_echo_request(ident: u16, seq: u16) -> [u8; 16] {
    let mut pkt = [0u8; 16];
    pkt[0] = 8; // Echo Request
    pkt[1] = 0; // Code 0
    pkt[4..6].copy_from_slice(&ident.to_be_bytes());
    pkt[6..8].copy_from_slice(&seq.to_be_bytes());
    // 8-byte ASCII payload
    pkt[8..16].copy_from_slice(b"NODVANTA");
    let csum = icmp_checksum(&pkt);
    pkt[2..4].copy_from_slice(&csum.to_be_bytes());
    pkt
}

pub fn parse_icmp_echo_reply(
    buf: &[u8],
    strip_ip_header: bool,
    expected_ident: u16,
    expected_seq: u16,
) -> bool {
    let icmp = if strip_ip_header {
        if buf.len() < 20 {
            return false;
        }
        let version = buf[0] >> 4;
        let ihl = ((buf[0] & 0x0f) as usize) * 4;
        if version != 4 || ihl < 20 || buf.len() < ihl + 8 {
            return false;
        }
        &buf[ihl..]
    } else {
        if buf.len() < 8 {
            return false;
        }
        buf
    };
    if icmp[0] != 0 || icmp[1] != 0 {
        return false; // Not Echo Reply (type=0, code=0)
    }
    let ident = u16::from_be_bytes([icmp[4], icmp[5]]);
    let seq = u16::from_be_bytes([icmp[6], icmp[7]]);
    if strip_ip_header && ident != expected_ident {
        return false;
    }
    seq == expected_seq
}

fn resolve_ipv4(host: &str) -> Option<Ipv4Addr> {
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return Some(ip);
    }
    (host, 0)
        .to_socket_addrs()
        .ok()?
        .find_map(|addr| match addr {
            std::net::SocketAddr::V4(v4) => Some(*v4.ip()),
            std::net::SocketAddr::V6(_) => None,
        })
}

fn probe_carrier_icmp_blocking(
    target: &str,
    carrier_tag: u16,
    count: usize,
    interval: Duration,
    timeout: Duration,
) -> std::result::Result<SanwangCarrierStat, String> {
    let (sock, strip_ip_header) = open_icmp_socket().map_err(|e| classify_icmp_error(&e))?;
    let host = extract_host_for_icmp(target);
    let total = count.max(1);
    let Some(dst_ip) = resolve_ipv4(host) else {
        let samples = vec![None; total];
        return Ok(aggregate_tcping_samples(&samples, host, Utc::now()));
    };
    let dst_addr: socket2::SockAddr = SocketAddrV4::new(dst_ip, 0).into();
    let ident = ((std::process::id() as u16) & 0x0fff) | ((carrier_tag & 0x0f) << 12);

    let mut samples = Vec::with_capacity(total);
    let mut recv_buf = [MaybeUninit::<u8>::uninit(); 512];

    for i in 0..total {
        let seq = (i + 1) as u16;
        let pkt = build_icmp_echo_request(ident, seq);
        let started = Instant::now();
        let mut rtt_ms: Option<f64> = None;

        if sock.send_to(&pkt, &dst_addr).is_ok() {
            let deadline = started + timeout;
            loop {
                let now = Instant::now();
                if now >= deadline {
                    break;
                }
                let remaining = deadline.saturating_duration_since(now);
                let _ = sock.set_read_timeout(Some(remaining));
                match sock.recv_from(&mut recv_buf) {
                    Ok((n, from)) => {
                        let from_ok = from
                            .as_socket_ipv4()
                            .map(|v4| *v4.ip() == dst_ip)
                            .unwrap_or(false);
                        if !from_ok {
                            continue;
                        }
                        let data = unsafe {
                            std::slice::from_raw_parts(recv_buf.as_ptr() as *const u8, n)
                        };
                        if parse_icmp_echo_reply(data, strip_ip_header, ident, seq) {
                            rtt_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
                            break;
                        }
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                        ) =>
                    {
                        if e.kind() == ErrorKind::Interrupted {
                            continue;
                        }
                        break;
                    }
                    Err(_) => break,
                }
            }
        }

        samples.push(rtt_ms);
        if i + 1 < total && !interval.is_zero() {
            std::thread::sleep(interval);
        }
    }

    Ok(aggregate_tcping_samples(&samples, host, Utc::now()))
}

async fn probe_carrier_icmp(
    target: String,
    carrier_tag: u16,
) -> std::result::Result<Option<SanwangCarrierStat>, String> {
    let trimmed = target.trim().to_owned();
    if trimmed.is_empty() {
        return Ok(None);
    }
    tokio::task::spawn_blocking(move || {
        probe_carrier_icmp_blocking(
            &trimmed,
            carrier_tag,
            20,
            Duration::from_millis(200),
            Duration::from_secs(2),
        )
    })
    .await
    .map_err(|e| format!("ICMP probe task error: {e}"))?
    .map(Some)
}

pub fn build_icmpv6_echo_request(ident: u16, seq: u16) -> [u8; 16] {
    let mut pkt = [0u8; 16];
    pkt[0] = 128; // ICMPv6 Echo Request
    pkt[1] = 0; // Code 0
                // Checksum [2..4] is computed by the kernel for IPPROTO_ICMPV6 sockets (RFC 3542)
    pkt[4..6].copy_from_slice(&ident.to_be_bytes());
    pkt[6..8].copy_from_slice(&seq.to_be_bytes());
    pkt[8..16].copy_from_slice(b"NODVANTA");
    pkt
}

pub fn parse_icmpv6_echo_reply(
    buf: &[u8],
    check_ident: bool,
    expected_ident: u16,
    expected_seq: u16,
) -> bool {
    if buf.len() < 8 {
        return false;
    }
    if buf[0] != 129 || buf[1] != 0 {
        return false; // Not ICMPv6 Echo Reply (type=129, code=0)
    }
    let ident = u16::from_be_bytes([buf[4], buf[5]]);
    let seq = u16::from_be_bytes([buf[6], buf[7]]);
    if check_ident && ident != expected_ident {
        return false;
    }
    seq == expected_seq
}

fn resolve_ipv6(host: &str) -> Option<Ipv6Addr> {
    if let Ok(ip) = host.parse::<Ipv6Addr>() {
        return Some(ip);
    }
    (host, 0)
        .to_socket_addrs()
        .ok()?
        .find_map(|addr| match addr {
            std::net::SocketAddr::V6(v6) => Some(*v6.ip()),
            std::net::SocketAddr::V4(_) => None,
        })
}

fn probe_carrier_icmpv6_blocking(
    target: &str,
    carrier_tag: u16,
    count: usize,
    interval: Duration,
    timeout: Duration,
) -> std::result::Result<SanwangCarrierStat, String> {
    let (sock, check_ident) = open_icmpv6_socket().map_err(|e| classify_icmp_error(&e))?;
    let host = extract_host_for_icmp(target);
    let total = count.max(1);
    let Some(dst_ip) = resolve_ipv6(host) else {
        let samples = vec![None; total];
        return Ok(aggregate_tcping_samples(&samples, host, Utc::now()));
    };
    let dst_addr: socket2::SockAddr = SocketAddrV6::new(dst_ip, 0, 0, 0).into();
    let ident = ((std::process::id() as u16) & 0x0fff) | ((carrier_tag & 0x0f) << 12);

    let mut samples = Vec::with_capacity(total);
    let mut recv_buf = [MaybeUninit::<u8>::uninit(); 512];

    for i in 0..total {
        let seq = (i + 1) as u16;
        let pkt = build_icmpv6_echo_request(ident, seq);
        let started = Instant::now();
        let mut rtt_ms: Option<f64> = None;

        if sock.send_to(&pkt, &dst_addr).is_ok() {
            let deadline = started + timeout;
            loop {
                let now = Instant::now();
                if now >= deadline {
                    break;
                }
                let remaining = deadline.saturating_duration_since(now);
                let _ = sock.set_read_timeout(Some(remaining));
                match sock.recv_from(&mut recv_buf) {
                    Ok((n, from)) => {
                        let from_ok = from
                            .as_socket_ipv6()
                            .map(|v6| *v6.ip() == dst_ip)
                            .unwrap_or(false);
                        if !from_ok {
                            continue;
                        }
                        let data = unsafe {
                            std::slice::from_raw_parts(recv_buf.as_ptr() as *const u8, n)
                        };
                        if parse_icmpv6_echo_reply(data, check_ident, ident, seq) {
                            rtt_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
                            break;
                        }
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                        ) =>
                    {
                        if e.kind() == ErrorKind::Interrupted {
                            continue;
                        }
                        break;
                    }
                    Err(_) => break,
                }
            }
        }

        samples.push(rtt_ms);
        if i + 1 < total && !interval.is_zero() {
            std::thread::sleep(interval);
        }
    }

    Ok(aggregate_tcping_samples(&samples, host, Utc::now()))
}

async fn probe_carrier_icmpv6(
    target: String,
    carrier_tag: u16,
) -> std::result::Result<Option<SanwangCarrierStat>, String> {
    let trimmed = target.trim().to_owned();
    if trimmed.is_empty() {
        return Ok(None);
    }
    tokio::task::spawn_blocking(move || {
        probe_carrier_icmpv6_blocking(
            &trimmed,
            carrier_tag,
            20,
            Duration::from_millis(200),
            Duration::from_secs(2),
        )
    })
    .await
    .map_err(|e| format!("ICMPv6 probe task error: {e}"))?
    .map(Some)
}

async fn sanwang_probe_loop(
    targets: Arc<RwLock<SanwangTargetsConfig>>,
    latest: Arc<RwLock<Option<SanwangTelemetry>>>,
    notify: Arc<Notify>,
    interval_override: Option<u64>,
) {
    loop {
        let cfg = targets.read().await.clone();
        let wait_sec = interval_override.unwrap_or(cfg.interval_sec.max(10)).max(5);
        let use_tcp = cfg.mode.eq_ignore_ascii_case("tcp");
        let has_ipv4 = detect_local_ip("0.0.0.0:0", "1.1.1.1:80").is_some();
        let has_ipv6 = detect_local_ip("[::]:0", "[2606:4700:4700::1111]:80").is_some();

        let v4_fut = async {
            if !has_ipv4 {
                return (
                    None,
                    None,
                    None,
                    false,
                    Some("no IPv4 connectivity".to_owned()),
                );
            }
            if use_tcp {
                let (ct, cu, cm) = tokio::join!(
                    probe_carrier_if_configured(&cfg.ct),
                    probe_carrier_if_configured(&cfg.cu),
                    probe_carrier_if_configured(&cfg.cm),
                );
                (ct, cu, cm, true, None)
            } else {
                let (ct_res, cu_res, cm_res) = tokio::join!(
                    probe_carrier_icmp(cfg.ct.clone(), 1),
                    probe_carrier_icmp(cfg.cu.clone(), 2),
                    probe_carrier_icmp(cfg.cm.clone(), 3),
                );
                match (ct_res, cu_res, cm_res) {
                    (Ok(ct), Ok(cu), Ok(cm)) => (ct, cu, cm, true, None),
                    (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
                        eprintln!("nodvanta-agent: ICMPv4 probe unavailable: {e}");
                        (None, None, None, false, Some(e))
                    }
                }
            }
        };

        let v6_fut = async {
            if !has_ipv6 {
                return (
                    None,
                    None,
                    None,
                    false,
                    Some("no IPv6 connectivity".to_owned()),
                );
            }
            if use_tcp {
                let (ct, cu, cm) = tokio::join!(
                    probe_carrier_if_configured(&cfg.ct_v6),
                    probe_carrier_if_configured(&cfg.cu_v6),
                    probe_carrier_if_configured(&cfg.cm_v6),
                );
                (ct, cu, cm, true, None)
            } else {
                let (ct_res, cu_res, cm_res) = tokio::join!(
                    probe_carrier_icmpv6(cfg.ct_v6.clone(), 5),
                    probe_carrier_icmpv6(cfg.cu_v6.clone(), 6),
                    probe_carrier_icmpv6(cfg.cm_v6.clone(), 7),
                );
                match (ct_res, cu_res, cm_res) {
                    (Ok(ct), Ok(cu), Ok(cm)) => (ct, cu, cm, true, None),
                    (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
                        eprintln!("nodvanta-agent: ICMPv6 probe unavailable: {e}");
                        (None, None, None, false, Some(e))
                    }
                }
            }
        };

        let ((ct, cu, cm, available, error), (ct_v6, cu_v6, cm_v6, v6_available, v6_error)) =
            tokio::join!(v4_fut, v6_fut);

        let snapshot = SanwangTelemetry {
            ct,
            cu,
            cm,
            ct_v6,
            cu_v6,
            cm_v6,
            mode: if use_tcp { "tcp".into() } else { "icmp".into() },
            available,
            error,
            v6_available,
            v6_error,
        };
        *latest.write().await = Some(snapshot);

        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(wait_sec.max(DEFAULT_SANWANG_INTERVAL_SEC.min(wait_sec)))) => {}
            _ = notify.notified() => {}
        }
    }
}

async fn probe_carrier_if_configured(target: &str) -> Option<SanwangCarrierStat> {
    let normalized = normalize_tcp_target(target);
    if normalized.is_empty() {
        return None;
    }
    Some(
        probe_carrier_tcping(
            &normalized,
            20,
            Duration::from_millis(200),
            Duration::from_secs(2),
        )
        .await,
    )
}

pub async fn probe_carrier_tcping(
    target: &str,
    count: usize,
    interval: Duration,
    timeout: Duration,
) -> SanwangCarrierStat {
    let total = count.max(1);
    let mut samples = Vec::with_capacity(total);
    for i in 0..total {
        let started = Instant::now();
        let sample =
            match tokio::time::timeout(timeout, tokio::net::TcpStream::connect(target)).await {
                Ok(Ok(stream)) => {
                    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
                    drop(stream);
                    Some(elapsed_ms)
                }
                _ => None,
            };
        samples.push(sample);
        if i + 1 < total && !interval.is_zero() {
            tokio::time::sleep(interval).await;
        }
    }
    aggregate_tcping_samples(&samples, target, Utc::now())
}

pub fn aggregate_tcping_samples(
    samples: &[Option<f64>],
    target: &str,
    observed_at: DateTime<Utc>,
) -> SanwangCarrierStat {
    let total = samples.len();
    let ok_vals: Vec<f64> = samples
        .iter()
        .filter_map(|v| v.filter(|x| x.is_finite() && *x >= 0.0))
        .collect();
    let round1 = |v: f64| (v * 10.0).round() / 10.0;
    if total == 0 || ok_vals.is_empty() {
        return SanwangCarrierStat {
            target: target.to_owned(),
            avg_ms: None,
            min_ms: None,
            max_ms: None,
            loss_percent: 100.0,
            observed_at,
        };
    }
    let received = ok_vals.len();
    let lost = total.saturating_sub(received);
    let loss_percent = round1((lost as f64 / total as f64) * 100.0);
    let sum: f64 = ok_vals.iter().sum();
    let avg = round1(sum / received as f64);
    let min = ok_vals.iter().copied().fold(f64::INFINITY, f64::min);
    let max = ok_vals.iter().copied().fold(0.0f64, f64::max);
    SanwangCarrierStat {
        target: target.to_owned(),
        avg_ms: Some(avg),
        min_ms: Some(round1(min)),
        max_ms: Some(round1(max)),
        loss_percent,
        observed_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_id_is_encoded_as_one_url_segment() {
        let mut url = Url::parse("https://example.test/base/").unwrap();
        url.path_segments_mut().unwrap().pop_if_empty().extend([
            "api",
            "v1",
            "nodes",
            "node_1-alpha",
            "heartbeat",
        ]);
        assert_eq!(url.path(), "/base/api/v1/nodes/node_1-alpha/heartbeat");
    }

    #[test]
    fn rejects_invalid_node_ids() {
        assert!(valid_node_id("node-1"));
        assert!(!valid_node_id("../other"));
        assert!(!valid_node_id("UPPER"));
        assert!(!valid_node_id(""));
    }

    #[test]
    fn deduplicates_bind_mounts_and_skips_pseudo_fs() {
        let input = vec![
            DiskMountTelemetry {
                mount_point: "/var/lib/docker/overlay2".into(),
                device: "/dev/vda1".into(),
                fs_type: "ext4".into(),
                total_bytes: 50_000,
                used_bytes: 20_000,
            },
            DiskMountTelemetry {
                mount_point: "/".into(),
                device: "/dev/vda1".into(),
                fs_type: "ext4".into(),
                total_bytes: 50_000,
                used_bytes: 20_000,
            },
            DiskMountTelemetry {
                mount_point: "/run".into(),
                device: "tmpfs".into(),
                fs_type: "tmpfs".into(),
                total_bytes: 10_000,
                used_bytes: 1_000,
            },
            DiskMountTelemetry {
                mount_point: "/data".into(),
                device: "/dev/vdb1".into(),
                fs_type: "xfs".into(),
                total_bytes: 100_000,
                used_bytes: 30_000,
            },
            DiskMountTelemetry {
                mount_point: "/boot/efi".into(),
                device: "/dev/vda15".into(),
                fs_type: "vfat".into(),
                total_bytes: 512_000,
                used_bytes: 64_000,
            },
            DiskMountTelemetry {
                mount_point: "/boot".into(),
                device: "/dev/vda2".into(),
                fs_type: "ext4".into(),
                total_bytes: 1_000_000,
                used_bytes: 200_000,
            },
            DiskMountTelemetry {
                mount_point: "/snap/core20/1".into(),
                device: "/dev/loop0".into(),
                fs_type: "squashfs".into(),
                total_bytes: 64_000,
                used_bytes: 64_000,
            },
            DiskMountTelemetry {
                mount_point: "/var/lib/lxcfs".into(),
                device: "lxcfs".into(),
                fs_type: "fuse.lxcfs".into(),
                total_bytes: 10_000,
                used_bytes: 0,
            },
        ];
        let out = deduplicate_disks(input);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].mount_point, "/");
        assert_eq!(out[1].mount_point, "/data");
    }

    #[test]
    fn computes_network_and_disk_rates_safely() {
        assert_eq!(compute_rate_bps(1000, 4000, 3.0), 1000);
        // Counter reset returns 0 instead of underflowing
        assert_eq!(compute_rate_bps(5000, 100, 5.0), 0);
        assert_eq!(compute_rate_bps(100, 500, 0.0), 0);
    }

    #[test]
    fn parses_proc_loadavg_and_rejects_malformed() {
        assert_eq!(
            parse_proc_loadavg("0.42 0.35 0.28 1/128 4567\n"),
            Some([0.42, 0.35, 0.28])
        );
        assert_eq!(parse_proc_loadavg(""), None);
        assert_eq!(parse_proc_loadavg("NaN 0.1 0.2"), None);
        assert_eq!(parse_proc_loadavg("-1.0 0.1 0.2"), None);
    }

    #[test]
    fn parses_linux_diskstats_whole_disks_only() {
        let sample = "\
 252       0 vda 100 0 2000 0 50 0 4000 0 0 0 0
 252       1 vda1 90 0 1800 0 40 0 3800 0 0 0 0
   7       0 loop0 10 0 200 0 0 0 0 0 0 0 0
 259       0 nvme0n1 10 0 1000 0 20 0 2000 0 0 0 0
 259       1 nvme0n1p1 10 0 1000 0 20 0 2000 0 0 0 0
";
        let (r, w) = parse_proc_diskstats(sample);
        assert_eq!(r, (2000 + 1000) * 512);
        assert_eq!(w, (4000 + 2000) * 512);
    }

    #[test]
    fn aggregates_tcping_samples_including_full_loss() {
        let now = Utc::now();
        let all_ok = aggregate_tcping_samples(
            &[Some(10.0), Some(20.0), Some(30.0)],
            "202.96.209.5:53",
            now,
        );
        assert_eq!(all_ok.avg_ms, Some(20.0));
        assert_eq!(all_ok.min_ms, Some(10.0));
        assert_eq!(all_ok.max_ms, Some(30.0));
        assert_eq!(all_ok.loss_percent, 0.0);

        let partial = aggregate_tcping_samples(
            &[Some(50.0), None, Some(100.0), None],
            "210.22.70.3:53",
            now,
        );
        assert_eq!(partial.avg_ms, Some(75.0));
        assert_eq!(partial.loss_percent, 50.0);

        let full_loss = aggregate_tcping_samples(&[None, None, None], "192.0.2.1:53", now);
        assert_eq!(full_loss.avg_ms, None);
        assert_eq!(full_loss.min_ms, None);
        assert_eq!(full_loss.max_ms, None);
        assert_eq!(full_loss.loss_percent, 100.0);
    }

    #[tokio::test]
    async fn tcping_measures_open_port_and_reports_100_percent_loss_on_closed_port() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let accept_task = tokio::spawn(async move {
            for _ in 0..3 {
                let _ = listener.accept().await;
            }
        });
        let ok_stat = probe_carrier_tcping(
            &addr.to_string(),
            3,
            Duration::from_millis(10),
            Duration::from_millis(500),
        )
        .await;
        let _ = accept_task.await;
        assert_eq!(ok_stat.loss_percent, 0.0);
        assert!(ok_stat.avg_ms.is_some());

        // Bind then drop to obtain an immediately closed port
        let closed_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed_addr = closed_listener.local_addr().unwrap();
        drop(closed_listener);
        let lost_stat = probe_carrier_tcping(
            &closed_addr.to_string(),
            2,
            Duration::from_millis(10),
            Duration::from_millis(300),
        )
        .await;
        assert_eq!(lost_stat.loss_percent, 100.0);
        assert_eq!(lost_stat.avg_ms, None);
    }

    #[test]
    fn icmp_packet_checksum_and_reply_parsing_work() {
        let req = build_icmp_echo_request(0x1234, 7);
        assert_eq!(req[0], 8);
        assert_eq!(req[1], 0);
        // Valid RFC 1071 checksum verifies to 0 over the whole packet
        assert_eq!(icmp_checksum(&req), 0);

        // Build synthetic Echo Reply (type=0) wrapped in a 20-byte IPv4 header
        let mut reply = req;
        reply[0] = 0;
        reply[2] = 0;
        reply[3] = 0;
        let csum = icmp_checksum(&reply);
        reply[2..4].copy_from_slice(&csum.to_be_bytes());

        let mut raw_ipv4 = vec![0u8; 20];
        raw_ipv4[0] = 0x45; // IPv4, IHL=5 (20 bytes)
        raw_ipv4.extend_from_slice(&reply);

        assert!(parse_icmp_echo_reply(&raw_ipv4, true, 0x1234, 7));
        assert!(!parse_icmp_echo_reply(&raw_ipv4, true, 0x9999, 7)); // wrong ident
        assert!(!parse_icmp_echo_reply(&raw_ipv4, true, 0x1234, 8)); // wrong seq
        assert!(!parse_icmp_echo_reply(&req, false, 0x1234, 7)); // Echo Request, not Reply
                                                                 // DGRAM mode ignores ident (kernel demuxes) and matches seq
        assert!(parse_icmp_echo_reply(&reply, false, 0x9999, 7));
        assert!(!parse_icmp_echo_reply(&reply, false, 0x1234, 9));
    }

    #[test]
    fn target_normalization_handles_icmp_and_tcp_modes() {
        assert_eq!(extract_host_for_icmp("202.96.209.5:53"), "202.96.209.5");
        assert_eq!(extract_host_for_icmp("221.5.203.98"), "221.5.203.98");
        assert_eq!(extract_host_for_icmp("240e:1f:1::1"), "240e:1f:1::1");
        assert_eq!(extract_host_for_icmp("[240e:1f:1::1]:443"), "240e:1f:1::1");
        assert_eq!(normalize_tcp_target("202.96.209.5"), "202.96.209.5:53");
        assert_eq!(normalize_tcp_target("202.96.209.5:443"), "202.96.209.5:443");
        assert_eq!(normalize_tcp_target("240e:1f:1::1"), "[240e:1f:1::1]:53");
        assert_eq!(
            normalize_tcp_target("[240e:1f:1::1]:443"),
            "[240e:1f:1::1]:443"
        );
    }

    #[test]
    fn icmpv6_packet_and_reply_parsing_work() {
        let req = build_icmpv6_echo_request(0x5234, 9);
        assert_eq!(req[0], 128);
        assert_eq!(req[1], 0);
        assert_eq!(&req[8..16], b"NODVANTA");

        let mut reply = req;
        reply[0] = 129; // ICMPv6 Echo Reply
        assert!(parse_icmpv6_echo_reply(&reply, true, 0x5234, 9));
        assert!(!parse_icmpv6_echo_reply(&reply, true, 0x9999, 9));
        assert!(!parse_icmpv6_echo_reply(&reply, true, 0x5234, 10));
        assert!(!parse_icmpv6_echo_reply(&req, false, 0x5234, 9));
        assert!(parse_icmpv6_echo_reply(&reply, false, 0x9999, 9));
    }

    #[test]
    fn ipv6_bracketed_server_url_builds_heartbeat_endpoint() {
        let mut url = Url::parse("https://[2001:db8::1]:8443").unwrap();
        url.path_segments_mut().unwrap().pop_if_empty().extend([
            "api",
            "v1",
            "nodes",
            "ipv6-node",
            "heartbeat",
        ]);
        assert_eq!(
            url.as_str(),
            "https://[2001:db8::1]:8443/api/v1/nodes/ipv6-node/heartbeat"
        );
    }
}

mod probes;
