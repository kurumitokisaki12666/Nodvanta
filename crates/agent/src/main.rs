use anyhow::Result;
use chrono::Utc;
use nodvanta_common::{valid_node_id, ContainerStat, DiskMountTelemetry, Telemetry};
use reqwest::Url;
use std::{
    collections::HashSet,
    env,
    net::UdpSocket,
    time::{Duration, Instant},
};
use sysinfo::{
    Components, CpuRefreshKind, Disks, MemoryRefreshKind, Networks, RefreshKind, System,
};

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
        };

        if let Err(error) = client
            .post(heartbeat_url.clone())
            .bearer_auth(&token)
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
}
