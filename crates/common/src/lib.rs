use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiskMountTelemetry {
    pub mount_point: String,
    pub device: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MonthlyTrafficSummary {
    pub period_start: DateTime<Utc>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub total_bytes: u64,
    #[serde(default)]
    pub rx_offset_bytes: u64,
    #[serde(default)]
    pub tx_offset_bytes: u64,
    #[serde(default)]
    pub total_offset_bytes: u64,
    #[serde(default)]
    pub calibrated_rx_bytes: u64,
    #[serde(default)]
    pub calibrated_tx_bytes: u64,
    #[serde(default)]
    pub calibrated_total_bytes: u64,
    #[serde(default)]
    pub daily_avg_bytes: Option<u64>,
    #[serde(default)]
    pub projected_exceeds_quota: Option<bool>,
    #[serde(default)]
    pub projected_exhaust_date: Option<String>,
}

/// Default three-carrier targets (Node -> Mainland China), grouped by same-city bundle.
/// Policy: Every default target MUST be double-verified before changing:
///   1) Authoritative single-carrier ASN / RIPEstat ownership in the SAME city/metro (never Anycast DNS)
///   2) Verified ICMP / ICMPv6 reachability from overseas (non-Mainland China) nodes.
///   3) If a carrier has no verified overseas-reachable IPv6 target in that city, leave it empty ("")
///      so the agent skips it and the UI shows "—" instead of substituting another city or faking 100% loss.
///
/// Default city bundle: Guangzhou / Greater Bay Area (`guangzhou`)
/// IPv4 (all verified 0% loss from overseas + HK):
/// - CT: 202.96.128.86  (AS4134 CHINANET-Guangzhou, Guangzhou)
/// - CU: 210.21.4.130   (AS17622 CNCGROUP-GZ, Guangzhou)
/// - CM: 211.136.192.6  (AS56040 CMNET-GuangDong, Guangzhou)
///
/// IPv6 (verified via RIPEstat BGP prefix-overview + live overseas ICMPv6):
/// - CT v6: 240e:1f:1::1           (AS58543 CHINATELECOM-Guangdong-IDC, Guangdong)
/// - CU v6: ""                     (AS17622/17623/17816 public IPv6 timed out overseas; intentionally omitted)
/// - CM v6: 2409:8057:5c00:30::6   (AS56040 CMNET-GuangDong, Guangdong)
pub const DEFAULT_SANWANG_CITY: &str = "guangzhou";
pub const DEFAULT_SANWANG_CT_TARGET: &str = "202.96.128.86";
pub const DEFAULT_SANWANG_CU_TARGET: &str = "210.21.4.130";
pub const DEFAULT_SANWANG_CM_TARGET: &str = "211.136.192.6";
pub const DEFAULT_SANWANG_CT_V6_TARGET: &str = "240e:1f:1::1";
pub const DEFAULT_SANWANG_CU_V6_TARGET: &str = "";
pub const DEFAULT_SANWANG_CM_V6_TARGET: &str = "2409:8057:5c00:30::6";
pub const DEFAULT_SANWANG_MODE: &str = "icmp";
pub const DEFAULT_SANWANG_INTERVAL_SEC: u64 = 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SanwangCarrierStat {
    pub avg_ms: Option<f64>,
    pub min_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub loss_percent: f64,
    pub target: String,
    pub observed_at: DateTime<Utc>,
}

fn default_sanwang_mode() -> String {
    DEFAULT_SANWANG_MODE.to_owned()
}

fn default_true_bool() -> bool {
    true
}

fn default_ct_v6_target() -> String {
    DEFAULT_SANWANG_CT_V6_TARGET.to_owned()
}
fn default_cu_v6_target() -> String {
    DEFAULT_SANWANG_CU_V6_TARGET.to_owned()
}
fn default_cm_v6_target() -> String {
    DEFAULT_SANWANG_CM_V6_TARGET.to_owned()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SanwangTelemetry {
    pub ct: Option<SanwangCarrierStat>,
    pub cu: Option<SanwangCarrierStat>,
    pub cm: Option<SanwangCarrierStat>,
    #[serde(default)]
    pub ct_v6: Option<SanwangCarrierStat>,
    #[serde(default)]
    pub cu_v6: Option<SanwangCarrierStat>,
    #[serde(default)]
    pub cm_v6: Option<SanwangCarrierStat>,
    #[serde(default = "default_sanwang_mode")]
    pub mode: String,
    #[serde(default = "default_true_bool")]
    pub available: bool,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub v6_available: bool,
    #[serde(default)]
    pub v6_error: Option<String>,
}

impl Default for SanwangTelemetry {
    fn default() -> Self {
        Self {
            ct: None,
            cu: None,
            cm: None,
            ct_v6: None,
            cu_v6: None,
            cm_v6: None,
            mode: default_sanwang_mode(),
            available: true,
            error: None,
            v6_available: false,
            v6_error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SanwangTargetsConfig {
    pub ct: String,
    pub cu: String,
    pub cm: String,
    #[serde(default = "default_ct_v6_target")]
    pub ct_v6: String,
    #[serde(default = "default_cu_v6_target")]
    pub cu_v6: String,
    #[serde(default = "default_cm_v6_target")]
    pub cm_v6: String,
    #[serde(default = "default_sanwang_mode")]
    pub mode: String,
    #[serde(default = "default_sanwang_interval")]
    pub interval_sec: u64,
}

fn default_sanwang_interval() -> u64 {
    DEFAULT_SANWANG_INTERVAL_SEC
}

impl Default for SanwangTargetsConfig {
    fn default() -> Self {
        Self {
            ct: DEFAULT_SANWANG_CT_TARGET.to_owned(),
            cu: DEFAULT_SANWANG_CU_TARGET.to_owned(),
            cm: DEFAULT_SANWANG_CM_TARGET.to_owned(),
            ct_v6: DEFAULT_SANWANG_CT_V6_TARGET.to_owned(),
            cu_v6: DEFAULT_SANWANG_CU_V6_TARGET.to_owned(),
            cm_v6: DEFAULT_SANWANG_CM_V6_TARGET.to_owned(),
            mode: default_sanwang_mode(),
            interval_sec: DEFAULT_SANWANG_INTERVAL_SEC,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiagJobRequest {
    pub id: i64,
    pub kind: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RouteHop {
    pub hop: u8,
    pub ip: String,
    pub rtt_ms: Option<f64>,
    #[serde(default)]
    pub asn: Option<String>,
    #[serde(default)]
    pub org: Option<String>,
    #[serde(default)]
    pub carrier: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RouteTracePayload {
    pub target: String,
    pub tool: String,
    #[serde(default)]
    pub hops: Vec<RouteHop>,
    #[serde(default)]
    pub route_type: String,
    #[serde(default)]
    pub route_evidence: String,
    #[serde(default)]
    pub error: Option<String>,
    pub tested_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnlockServiceResult {
    pub service: String,
    /// "unlocked" | "originals_only" | "blocked" | "unknown"
    pub status: String,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IpUnlockPayload {
    #[serde(default)]
    pub egress_ip: Option<String>,
    #[serde(default)]
    pub services: Vec<UnlockServiceResult>,
    pub tested_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeartbeatResponse {
    pub sanwang_targets: SanwangTargetsConfig,
    #[serde(default)]
    pub diag_jobs: Vec<DiagJobRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContainerStat {
    pub id: String,
    pub name: String,
    pub status: String,
    pub cpu_percent: f32,
    pub mem_usage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Telemetry {
    pub hostname: String,
    pub os_name: String,
    pub cpu_percent: f32,
    pub memory_total_bytes: u64,
    pub memory_used_bytes: u64,
    pub disk_total_bytes: u64,
    pub disk_used_bytes: u64,
    pub network_rx_bytes: u64,
    pub network_tx_bytes: u64,
    pub uptime_seconds: u64,
    pub observed_at: DateTime<Utc>,

    #[serde(default)]
    pub cpu_cores: Vec<f32>,
    #[serde(default)]
    pub load_avg: Option<[f64; 3]>,
    #[serde(default)]
    pub swap_total_bytes: u64,
    #[serde(default)]
    pub swap_used_bytes: u64,
    #[serde(default)]
    pub disks: Vec<DiskMountTelemetry>,
    #[serde(default)]
    pub network_rx_bps: u64,
    #[serde(default)]
    pub network_tx_bps: u64,
    #[serde(default)]
    pub disk_read_bps: u64,
    #[serde(default)]
    pub disk_write_bps: u64,
    #[serde(default)]
    pub process_count: u32,
    #[serde(default)]
    pub temperature_celsius: Option<f32>,
    #[serde(default)]
    pub ipv4: Option<String>,
    #[serde(default)]
    pub ipv6: Option<String>,
    #[serde(default)]
    pub kernel_version: String,
    #[serde(default)]
    pub arch: String,
    #[serde(default)]
    pub agent_version: String,
    #[serde(default)]
    pub containers: Vec<ContainerStat>,
    #[serde(default)]
    pub sanwang: Option<SanwangTelemetry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DiskForecast {
    pub growth_bytes_per_day: f64,
    pub days_until_full: Option<i64>,
    pub projected_full_date: Option<String>,
    pub sample_days: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RollingLossStat {
    pub loss_percent: f64,
    pub samples: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CarrierCityMeta {
    pub city: String,
    pub distance_km: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeSnapshot {
    pub id: String,
    pub metadata: NodeMetadata,
    pub telemetry: Option<Telemetry>,
    pub last_seen: Option<DateTime<Utc>>,
    #[serde(default)]
    pub monthly_traffic: Option<MonthlyTrafficSummary>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub sanwang_sparklines: std::collections::BTreeMap<String, Vec<Option<f64>>>,
    #[serde(default)]
    pub sanwang_rolling_5m: std::collections::BTreeMap<String, RollingLossStat>,
    #[serde(default)]
    pub sanwang_cities: std::collections::BTreeMap<String, CarrierCityMeta>,
    #[serde(default)]
    pub disk_forecast: Option<DiskForecast>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NodeMetadata {
    pub name: String,
    pub group_name: String,
    pub tags: Vec<String>,
    pub region: String,
    pub provider: String,
    pub price_amount: Option<f64>,
    pub currency: String,
    pub billing_cycle: String,
    pub expires_on: Option<String>,
    pub traffic_quota_bytes: Option<u64>,
    pub traffic_reset_day: Option<u8>,
    pub traffic_mode: String,
    pub sort_order: i32,
    pub maintenance_until: Option<String>,
    pub notes: String,
    pub public: bool,
}

impl NodeMetadata {
    pub fn validate(&self) -> Result<(), &'static str> {
        for (field, value, max) in [
            ("name", self.name.as_str(), 120),
            ("group_name", self.group_name.as_str(), 120),
            ("region", self.region.as_str(), 120),
            ("provider", self.provider.as_str(), 120),
            ("currency", self.currency.as_str(), 8),
            ("billing_cycle", self.billing_cycle.as_str(), 32),
            ("notes", self.notes.as_str(), 2000),
        ] {
            if value.len() > max || value.chars().any(char::is_control) {
                return Err(field);
            }
        }
        if self.tags.len() > 32
            || self
                .tags
                .iter()
                .any(|tag| tag.len() > 48 || tag.chars().any(char::is_control))
        {
            return Err("tags");
        }
        if self
            .price_amount
            .is_some_and(|price| !price.is_finite() || price < 0.0)
        {
            return Err("price_amount");
        }
        if self
            .traffic_reset_day
            .is_some_and(|day| !(1..=31).contains(&day))
        {
            return Err("traffic_reset_day");
        }
        if let Some(date) = &self.expires_on {
            if chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err() {
                return Err("expires_on");
            }
        }
        if !matches!(
            self.traffic_mode.as_str(),
            "" | "both" | "tx" | "rx" | "max"
        ) {
            return Err("traffic_mode");
        }
        if let Some(maint) = &self.maintenance_until {
            if !maint.is_empty() && DateTime::parse_from_rfc3339(maint).is_err() {
                return Err("maintenance_until");
            }
        }
        Ok(())
    }
}

pub fn valid_node_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 63
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
        && (id.as_bytes()[0].is_ascii_lowercase() || id.as_bytes()[0].is_ascii_digit())
}

impl Telemetry {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.hostname.trim().is_empty()
            || self.hostname.len() > 255
            || self.hostname.chars().any(char::is_control)
        {
            return Err("hostname");
        }
        if self.os_name.is_empty()
            || self.os_name.len() > 128
            || self.os_name.chars().any(char::is_control)
        {
            return Err("os_name");
        }
        if !self.cpu_percent.is_finite() || !(0.0..=100.0).contains(&self.cpu_percent) {
            return Err("cpu_percent");
        }
        if self.cpu_cores.len() > 1024
            || self
                .cpu_cores
                .iter()
                .any(|c| !c.is_finite() || !(0.0..=100.0).contains(c))
        {
            return Err("cpu_cores");
        }
        if let Some(load) = self.load_avg {
            if load.iter().any(|v| !v.is_finite() || *v < 0.0) {
                return Err("load_avg");
            }
        }
        if self.memory_used_bytes > self.memory_total_bytes {
            return Err("memory_used_bytes");
        }
        if self.swap_used_bytes > self.swap_total_bytes {
            return Err("swap_used_bytes");
        }
        if self.disk_used_bytes > self.disk_total_bytes {
            return Err("disk_used_bytes");
        }
        if self.disks.len() > 128
            || self.disks.iter().any(|d| {
                d.used_bytes > d.total_bytes
                    || d.mount_point.len() > 255
                    || d.device.len() > 255
                    || d.fs_type.len() > 64
                    || d.mount_point.chars().any(char::is_control)
                    || d.device.chars().any(char::is_control)
                    || d.fs_type.chars().any(char::is_control)
            })
        {
            return Err("disks");
        }
        if let Some(temp) = self.temperature_celsius {
            if !temp.is_finite() || !(-60.0..=200.0).contains(&temp) {
                return Err("temperature_celsius");
            }
        }
        for (field, value, max) in [
            ("kernel_version", self.kernel_version.as_str(), 128),
            ("arch", self.arch.as_str(), 64),
            ("agent_version", self.agent_version.as_str(), 64),
        ] {
            if value.len() > max || value.chars().any(char::is_control) {
                return Err(field);
            }
        }
        for (field, opt) in [("ipv4", &self.ipv4), ("ipv6", &self.ipv6)] {
            if let Some(ip) = opt {
                if ip.len() > 64 || ip.chars().any(char::is_control) {
                    return Err(field);
                }
            }
        }
        if let Some(ref sw) = self.sanwang {
            for stat in [&sw.ct, &sw.cu, &sw.cm].into_iter().flatten() {
                if !stat.loss_percent.is_finite() || !(0.0..=100.0).contains(&stat.loss_percent) {
                    return Err("sanwang.loss_percent");
                }
                for ms in [stat.avg_ms, stat.min_ms, stat.max_ms]
                    .into_iter()
                    .flatten()
                {
                    if !ms.is_finite() || ms < 0.0 || ms > 60_000.0 {
                        return Err("sanwang.ms");
                    }
                }
                if stat.target.len() > 128 || stat.target.chars().any(char::is_control) {
                    return Err("sanwang.target");
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Telemetry {
        Telemetry {
            hostname: "node-01".into(),
            os_name: "Linux".into(),
            cpu_percent: 25.0,
            memory_total_bytes: 1024,
            memory_used_bytes: 512,
            disk_total_bytes: 4096,
            disk_used_bytes: 1024,
            network_rx_bytes: 0,
            network_tx_bytes: 0,
            uptime_seconds: 10,
            observed_at: Utc::now(),
            cpu_cores: vec![20.0, 30.0],
            load_avg: Some([0.5, 0.4, 0.3]),
            swap_total_bytes: 512,
            swap_used_bytes: 128,
            disks: vec![DiskMountTelemetry {
                mount_point: "/".into(),
                device: "/dev/vda1".into(),
                fs_type: "ext4".into(),
                total_bytes: 4096,
                used_bytes: 1024,
            }],
            network_rx_bps: 100,
            network_tx_bps: 200,
            disk_read_bps: 300,
            disk_write_bps: 400,
            process_count: 42,
            temperature_celsius: Some(45.5),
            ipv4: Some("203.0.113.10".into()),
            ipv6: None,
            kernel_version: "6.8.0".into(),
            arch: "x86_64".into(),
            agent_version: "0.2.0".into(),
            containers: vec![],
            sanwang: None,
        }
    }

    #[test]
    fn node_ids_are_safe_ascii_path_segments() {
        assert!(valid_node_id("1-node_ok"));
        assert!(!valid_node_id("../admin"));
        assert!(!valid_node_id("UpperCase"));
        assert!(!valid_node_id("-leading"));
        assert!(!valid_node_id(&"a".repeat(64)));
    }

    #[test]
    fn telemetry_rejects_non_finite_cpu_and_inconsistent_totals() {
        assert!(sample().validate().is_ok());
        let mut bad_cpu = sample();
        bad_cpu.cpu_percent = f32::NAN;
        assert_eq!(bad_cpu.validate(), Err("cpu_percent"));
        let mut bad_memory = sample();
        bad_memory.memory_used_bytes = bad_memory.memory_total_bytes + 1;
        assert_eq!(bad_memory.validate(), Err("memory_used_bytes"));
        let mut bad_swap = sample();
        bad_swap.swap_used_bytes = bad_swap.swap_total_bytes + 1;
        assert_eq!(bad_swap.validate(), Err("swap_used_bytes"));
        let mut bad_temp = sample();
        bad_temp.temperature_celsius = Some(500.0);
        assert_eq!(bad_temp.validate(), Err("temperature_celsius"));
    }

    #[test]
    fn legacy_telemetry_json_deserializes_with_defaults() {
        let legacy = r#"{
            "hostname":"old-node",
            "os_name":"Linux",
            "cpu_percent":12.5,
            "memory_total_bytes":1000,
            "memory_used_bytes":400,
            "disk_total_bytes":2000,
            "disk_used_bytes":500,
            "network_rx_bytes":10,
            "network_tx_bytes":20,
            "uptime_seconds":60,
            "observed_at":"2026-12-20T00:00:00Z"
        }"#;
        let parsed: Telemetry = serde_json::from_str(legacy).unwrap();
        assert!(parsed.validate().is_ok());
        assert!(parsed.cpu_cores.is_empty());
        assert!(parsed.temperature_celsius.is_none());
    }

    #[test]
    fn metadata_rejects_invalid_prices_dates_and_reset_days() {
        let mut metadata = NodeMetadata {
            name: "Host".into(),
            ..Default::default()
        };
        assert!(metadata.validate().is_ok());
        metadata.price_amount = Some(f64::NAN);
        assert_eq!(metadata.validate(), Err("price_amount"));
        metadata.price_amount = Some(1.0);
        metadata.expires_on = Some("tomorrow".into());
        assert_eq!(metadata.validate(), Err("expires_on"));
        metadata.expires_on = None;
        metadata.traffic_reset_day = Some(32);
        assert_eq!(metadata.validate(), Err("traffic_reset_day"));
    }
}
