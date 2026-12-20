CREATE TABLE IF NOT EXISTS node_ip_state (
    node_id TEXT PRIMARY KEY,
    last_ipv4 TEXT,
    last_ipv6 TEXT,
    updated_at TEXT NOT NULL
);
