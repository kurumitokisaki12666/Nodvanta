CREATE TABLE IF NOT EXISTS node_traffic_calibration (
    node_id TEXT NOT NULL,
    period_start TEXT NOT NULL,
    rx_offset_bytes INTEGER NOT NULL DEFAULT 0,
    tx_offset_bytes INTEGER NOT NULL DEFAULT 0,
    total_offset_bytes INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (node_id, period_start)
);
