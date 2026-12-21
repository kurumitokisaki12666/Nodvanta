-- v1.0.8: upgrade untouched default card radius from 6px to 14px for glassmorphism cards
-- and seed per-carrier actual city labels for nearby cross-city three-carrier bundles.
UPDATE settings
SET value = replace(value, '"radius_px":6', '"radius_px":14')
WHERE key = 'appearance_config'
  AND instr(value, '"radius_px":6') > 0;

INSERT OR IGNORE INTO settings(key, value, updated_at) VALUES
  ('sanwang_ct_city', '广州', datetime('now')),
  ('sanwang_cu_city', '广州', datetime('now')),
  ('sanwang_cm_city', '广州', datetime('now')),
  ('sanwang_ct_v6_city', '广州', datetime('now')),
  ('sanwang_cu_v6_city', '', datetime('now')),
  ('sanwang_cm_v6_city', '广州', datetime('now'));
