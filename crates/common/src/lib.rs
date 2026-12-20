use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeSnapshot {
    pub id: String,
    pub metadata: NodeMetadata,
    pub telemetry: Option<Telemetry>,
    pub last_seen: Option<DateTime<Utc>>,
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
        if self.memory_used_bytes > self.memory_total_bytes {
            return Err("memory_used_bytes");
        }
        if self.disk_used_bytes > self.disk_total_bytes {
            return Err("disk_used_bytes");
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
