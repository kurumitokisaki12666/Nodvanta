CREATE TABLE IF NOT EXISTS node_sanwang_raw (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    node_id TEXT NOT NULL,
    carrier TEXT NOT NULL,
    ts INTEGER NOT NULL,
    avg_ms REAL,
    min_ms REAL,
    max_ms REAL,
    loss_percent REAL NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sanwang_raw_node_carrier_ts
    ON node_sanwang_raw(node_id, carrier, ts);

CREATE TABLE IF NOT EXISTS node_sanwang_hourly (
    node_id TEXT NOT NULL,
    carrier TEXT NOT NULL,
    bucket_ts INTEGER NOT NULL,
    samples INTEGER NOT NULL,
    avg_ms REAL,
    loss_avg REAL NOT NULL,
    PRIMARY KEY (node_id, carrier, bucket_ts)
);

CREATE INDEX IF NOT EXISTS idx_sanwang_hourly_node_ts
    ON node_sanwang_hourly(node_id, bucket_ts);
