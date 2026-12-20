-- Clean up v0.8.0 TCPing 100%-loss pollution from overseas nodes where port 53 TCP was blocked
DELETE FROM node_sanwang_raw WHERE avg_ms IS NULL AND loss_percent >= 100.0;
DELETE FROM node_sanwang_hourly WHERE avg_ms IS NULL AND loss_avg >= 100.0;

-- Migrate saved v0.8.0 default targets to verified overseas-reachable ICMP defaults
UPDATE settings SET value = '202.96.209.5' WHERE key = 'sanwang_ct_target' AND value = '202.96.209.5:53';
UPDATE settings SET value = '221.5.203.98' WHERE key = 'sanwang_cu_target' AND value = '210.22.70.3:53';
UPDATE settings SET value = '211.136.112.50' WHERE key = 'sanwang_cm_target' AND value = '211.136.112.50:53';
