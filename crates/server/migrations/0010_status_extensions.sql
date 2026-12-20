ALTER TABLE node_metrics_raw ADD COLUMN io_read INTEGER;
ALTER TABLE node_metrics_raw ADD COLUMN io_write INTEGER;
ALTER TABLE node_metrics_rollup ADD COLUMN io_read INTEGER;
ALTER TABLE node_metrics_rollup ADD COLUMN io_write INTEGER;
ALTER TABLE node_metrics_rollup ADD COLUMN io_samples INTEGER NOT NULL DEFAULT 0;
ALTER TABLE notification_channels ADD COLUMN failed INTEGER NOT NULL DEFAULT 0;
CREATE TABLE probe_locations (
 check_id INTEGER NOT NULL REFERENCES service_checks(id) ON DELETE CASCADE,
 node_id TEXT NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
 issued INTEGER, checked INTEGER, ok INTEGER, latency INTEGER,
 PRIMARY KEY(check_id,node_id)
);
CREATE INDEX probe_location_node ON probe_locations(node_id);
CREATE TABLE push_subscriptions (id TEXT PRIMARY KEY, config TEXT NOT NULL);
CREATE TABLE admin_otp(id INTEGER PRIMARY KEY CHECK(id=1), secret TEXT NOT NULL, last_step INTEGER NOT NULL);
