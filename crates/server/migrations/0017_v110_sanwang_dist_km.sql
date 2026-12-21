-- v1.1.0: seed per-carrier straight-line distance settings (0 = same-city) alongside city labels.
INSERT OR IGNORE INTO settings(key, value, updated_at) VALUES
  ('sanwang_ct_dist_km', '0', datetime('now')),
  ('sanwang_cu_dist_km', '0', datetime('now')),
  ('sanwang_cm_dist_km', '0', datetime('now')),
  ('sanwang_ct_v6_dist_km', '0', datetime('now')),
  ('sanwang_cu_v6_dist_km', '0', datetime('now')),
  ('sanwang_cm_v6_dist_km', '0', datetime('now'));
