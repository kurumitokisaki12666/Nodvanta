-- Migrate legacy cross-city default three-carrier targets (SH/CQ/SH v4, GD/CQ/HA v6)
-- to the verified same-city Guangzhou default bundle.
-- User-customized targets (any value other than the exact legacy defaults) are preserved untouched.

-- Clear stale cross-city history ONLY if the installation was still on legacy defaults
-- (i.e. no user-customized target exists).
DELETE FROM node_sanwang_raw
WHERE NOT EXISTS (
    SELECT 1 FROM settings
    WHERE (key = 'sanwang_ct_target' AND value NOT IN ('', '202.96.209.5', '202.96.209.5:53'))
       OR (key = 'sanwang_cu_target' AND value NOT IN ('', '221.5.203.98', '210.22.70.3', '210.22.70.3:53'))
       OR (key = 'sanwang_cm_target' AND value NOT IN ('', '211.136.112.50', '211.136.112.50:53'))
);

DELETE FROM node_sanwang_hourly
WHERE NOT EXISTS (
    SELECT 1 FROM settings
    WHERE (key = 'sanwang_ct_target' AND value NOT IN ('', '202.96.209.5', '202.96.209.5:53'))
       OR (key = 'sanwang_cu_target' AND value NOT IN ('', '221.5.203.98', '210.22.70.3', '210.22.70.3:53'))
       OR (key = 'sanwang_cm_target' AND value NOT IN ('', '211.136.112.50', '211.136.112.50:53'))
);

UPDATE settings SET value = '202.96.128.86'
WHERE key = 'sanwang_ct_target' AND value IN ('202.96.209.5', '202.96.209.5:53');

UPDATE settings SET value = '210.21.4.130'
WHERE key = 'sanwang_cu_target' AND value IN ('221.5.203.98', '210.22.70.3', '210.22.70.3:53');

UPDATE settings SET value = '211.136.192.6'
WHERE key = 'sanwang_cm_target' AND value IN ('211.136.112.50', '211.136.112.50:53');

UPDATE settings SET value = ''
WHERE key = 'sanwang_cu_v6_target' AND value = '2408:8663::2';

UPDATE settings SET value = '2409:8057:5c00:30::6'
WHERE key = 'sanwang_cm_v6_target' AND value = '2409:8088::a';

INSERT OR IGNORE INTO settings(key, value, updated_at)
VALUES (
    'sanwang_city',
    CASE
        WHEN EXISTS (
            SELECT 1 FROM settings
            WHERE (key = 'sanwang_ct_target' AND value != '202.96.128.86')
               OR (key = 'sanwang_cu_target' AND value != '210.21.4.130')
               OR (key = 'sanwang_cm_target' AND value != '211.136.192.6')
        ) THEN 'custom'
        ELSE 'guangzhou'
    END,
    datetime('now')
);
