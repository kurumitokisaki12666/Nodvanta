CREATE TABLE IF NOT EXISTS appearance_assets (
    id TEXT PRIMARY KEY NOT NULL,
    asset_token TEXT NOT NULL,
    content_type TEXT NOT NULL,
    data BLOB NOT NULL,
    updated_at TEXT NOT NULL
);
