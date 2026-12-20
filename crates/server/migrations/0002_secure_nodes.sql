ALTER TABLE nodes RENAME TO nodes_legacy;

CREATE TABLE nodes (
    id TEXT PRIMARY KEY,
    metadata TEXT NOT NULL,
    token_hash TEXT,
    token_generation INTEGER NOT NULL DEFAULT 1,
    payload TEXT,
    last_seen TEXT
);

INSERT INTO nodes (id, metadata, token_hash, payload, last_seen)
SELECT id, '{}', NULL, payload, last_seen FROM nodes_legacy;

DROP TABLE nodes_legacy;

CREATE INDEX idx_sessions_expiry ON sessions(expires_at);
