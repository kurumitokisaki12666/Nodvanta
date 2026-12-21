CREATE TABLE IF NOT EXISTS node_diag_jobs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    node_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    target TEXT NOT NULL,
    status TEXT NOT NULL,
    result_json TEXT,
    created_at TEXT NOT NULL,
    completed_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_node_diag_jobs_node_status
    ON node_diag_jobs(node_id, status, id);

CREATE TABLE IF NOT EXISTS node_unlock_latest (
    node_id TEXT PRIMARY KEY NOT NULL,
    result_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS fx_rates (
    currency TEXT PRIMARY KEY NOT NULL,
    rate_to_cny REAL NOT NULL,
    updated_at TEXT NOT NULL
);
