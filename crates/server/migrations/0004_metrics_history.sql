CREATE TABLE IF NOT EXISTS node_metrics_raw (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    node_id TEXT NOT NULL,
    ts INTEGER NOT NULL,
    cpu_percent REAL NOT NULL,
    mem_used INTEGER NOT NULL,
    mem_total INTEGER NOT NULL,
    disk_used INTEGER NOT NULL,
    disk_total INTEGER NOT NULL,
    net_rx_bps INTEGER NOT NULL,
    net_tx_bps INTEGER NOT NULL,
    net_rx_total INTEGER NOT NULL,
    net_tx_total INTEGER NOT NULL,
    load1 REAL
);

CREATE INDEX IF NOT EXISTS idx_node_metrics_raw_node_ts ON node_metrics_raw(node_id, ts);

CREATE TABLE IF NOT EXISTS node_metrics_rollup (
    node_id TEXT NOT NULL,
    bucket_sec INTEGER NOT NULL,
    bucket_ts INTEGER NOT NULL,
    samples INTEGER NOT NULL,
    cpu_avg REAL NOT NULL,
    cpu_max REAL NOT NULL,
    mem_used_avg INTEGER NOT NULL,
    mem_total INTEGER NOT NULL,
    disk_used_avg INTEGER NOT NULL,
    disk_total INTEGER NOT NULL,
    net_rx_bps_avg INTEGER NOT NULL,
    net_tx_bps_avg INTEGER NOT NULL,
    PRIMARY KEY (node_id, bucket_sec, bucket_ts)
);

CREATE INDEX IF NOT EXISTS idx_node_metrics_rollup_lookup
    ON node_metrics_rollup(node_id, bucket_sec, bucket_ts);

CREATE TABLE IF NOT EXISTS node_traffic_monthly (
    node_id TEXT NOT NULL,
    period_start TEXT NOT NULL,
    rx_bytes INTEGER NOT NULL DEFAULT 0,
    tx_bytes INTEGER NOT NULL DEFAULT 0,
    last_rx_counter INTEGER NOT NULL DEFAULT 0,
    last_tx_counter INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (node_id, period_start)
);
