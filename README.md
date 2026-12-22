# Nodvanta

Lightweight, self-hosted server telemetry, service monitoring, alerting, and public status dashboard written in **Rust (Axum + SQLite)** and **Vue 3 + TypeScript** (compiled and embedded into a single server binary).

Current release: **1.1.3** · License: **GPL-3.0-only** · [UI 参考站借鉴对照表](docs/ui-references-v1.1.1.md) · [中文部署、升级与备份指南](docs/deployment-zh.md) · [三网城市群验证表与壁纸说明](docs/sanwang-clusters.md) · [外部兜底监控指南](docs/external-watchdog.md)

[0.9.0 升级、配置、截图与验收范围](docs/status-0.9.0.md) · Back up the database before upgrading. Keep the generated nodvanta.key separately for restores. Web SSH remains unavailable.

## Key Features

- **Low-footprint Rust Agent**: collects total & per-core CPU, load average (`/proc/loadavg` on Linux), memory & swap, deduplicated per-mountpoint disks, real-time network RX/TX rates, monthly traffic counters, Linux `/proc/diskstats` disk I/O, lightweight `/proc` process count, temperature (`Unknown` when unavailable), IPv4/IPv6, kernel/arch/version, optional read-only Docker container stats (`NODVANTA_ENABLE_DOCKER_STATS=true`), and independent async **Three-Carrier Native ICMP Echo** (with optional TCPing mode; `电信/联通/移动`, Node → CN, 10 probes/60s, dynamic target sync from panel, non-root `CAP_NET_RAW`).
- **Time-series History & Charts**: SQLite raw + incremental 1m / 5m / 1h tiered rollups (plus `node_sanwang_raw` / `node_sanwang_hourly`), configurable retention cleanup, billing-cycle monthly traffic accounting by `traffic_reset_day`, and interactive SVG history charts (`1h` / `6h` / `24h` / `7d` / `30d` + 24h three-carrier latency & loss).
- **Offline State Machine & Alerts**: debounced `pending` / `online` / `suspected` / `offline` / recovery state machine, sustained-duration CPU/Memory/Disk rules, three-carrier latency/loss rules, traffic quota & expiry countdown alerts (`30/7/3/1` days), cooldown/deduplication/silence/ack, and extensible notification channels (**Telegram Bot**, **SMTP Email**, **Generic Webhook**) with retry queue.
- **Synthetic Service Checks & SSRF Guard**: HTTP (status code, keyword, latency), TCP, Ping (with TCP fallback), DNS, and real TLS SSL certificate remaining-days checks; blocks private/loopback/reserved IPs by default (configurable override).
- **Public Status Page (`/status`)**: high-density scannable single-row list on desktop and two-band rows on mobile (>=2 nodes above the fold, zero nested boxes), single-line summary bar, anomaly-first ordering, single-color progress bars, 1h sparklines, Uptime Kuma-style check bars (hidden when empty), and maintenance/outage announcements.
  - **History**: expand for 24h resource and carrier data. The 90-day strip shows the percentage of UTC hours with heartbeat samples, starting with the first observed hour and including the current hour through now. Empty days are gray. A partial hour with one sample counts as covered. This is a coarse availability estimate. Mount paths and usage require explicitly enabling `public_show_mounts` after reviewing path privacy.
  - **Strict privacy boundary**: `/api/v1/public/status` and `/api/v1/public/nodes/{id}/sparkline` NEVER expose IP addresses, hostnames, private notes, prices, or tokens, and return `404` for non-public nodes. OS/arch/kernel, provider, and expiry visibility are toggleable by the admin (`public_show_os`, `public_show_provider`, `public_show_expiry`).
- **UI & Themes**: restrained flat dark (`dark`, default), `light`, and `kurumi` (「狂三」 subtle crimson accent + 16px ticking clock dial) themes with zero gradients/glows, `tabular-nums`, data-driven `prefers-reduced-motion`-safe animations, Simplified Chinese (`zh-CN`) default with English (`en`) switch, fleet search/filter/sort/region view, and PWA manifest/service worker.
- **Security, Portability & Automation**: Argon2id admin auth, HttpOnly/SameSite sessions, CSRF protection, active session revocation, persistent audit log, online JSON backup export/import (no plaintext tokens), Config-as-Code YAML export/import, SHA-256 hashed read-only API tokens (`ndv_ro_*`), whitelisted preset tasks, route trace (`mtr`/`traceroute`), IP quality check, and GitHub Actions external watchdog template.
- **Intentional Omission**: Web SSH is intentionally omitted because browser-to-host shell access is not shipped without secondary MFA and isolated PTY sandboxing.

## Disk Accounting Definition

To stay consistent with Linux `df` output and avoid double-counting bind/virtual mounts:

- On Unix/Linux, the agent reads `statvfs(2)` for each mounted filesystem and calculates:
  - `total_bytes = f_blocks * f_frsize`
  - `used_bytes = (f_blocks - f_bfree) * f_frsize` (excludes ext4 root-reserved blocks from `used`, matching `df -B1`).
- Block device paths under `/dev/` are canonicalized (resolving `/dev/disk/by-uuid/...` symlinks) and deduplicated so bind mounts sharing the same block device are counted once (shortest mount path wins).
- Pseudo, virtual, network, loop, and boot mounts are excluded: `tmpfs`, `devtmpfs`, `overlay`, `squashfs`, `fuse.*`, `nfs*`, `cifs`, `smb*`, `9p`, `/dev/loop*`, `/boot`, `/boot/*`, `/snap/*`, `/var/lib/docker/*`, `/var/lib/containerd/*`, `/run/*`, `/sys/*`, `/proc/*`, `/dev/*`.

## Quick Install (Linux systemd)

Prebuilt static musl binaries (`linux-amd64` / `linux-arm64`) and `SHA256SUMS.txt` are published on [GitHub Releases](https://github.com/kurumitokisaki12666/Nodvanta/releases).

**Server**:
```sh
curl -fsSL https://raw.githubusercontent.com/kurumitokisaki12666/Nodvanta/main/scripts/install-server.sh | \
  sudo env NODVANTA_ADMIN_PASSWORD='replace-with-a-unique-password' sh
```

**Agent** (copy the one-line command shown in the panel after adding a node):
```sh
curl -fsSL https://raw.githubusercontent.com/kurumitokisaki12666/Nodvanta/main/scripts/install-agent.sh | \
  sudo env NODVANTA_SERVER='https://monitor.example.org' \
           NODVANTA_NODE_ID='my-vps-01' \
           NODVANTA_NODE_TOKEN='paste-the-node-token' sh
```

### Three-Carrier ICMP Permissions (`CAP_NET_RAW`)

The agent runs as the dedicated non-root `nodvanta` user and uses native ICMP Echo by default. Fresh installs via `install-agent.sh` automatically grant `CAP_NET_RAW`. For **existing installations upgrading to `v0.8.1+`**, add the capability to the systemd unit and reload:

```sh
sudo mkdir -p /etc/systemd/system/nodvanta-agent.service.d
printf '[Service]\nAmbientCapabilities=CAP_NET_RAW\nCapabilityBoundingSet=CAP_NET_RAW\n' | \
  sudo tee /etc/systemd/system/nodvanta-agent.service.d/icmp.conf
sudo systemctl daemon-reload && sudo systemctl restart nodvanta-agent
```

When running the agent inside Docker, pass `--cap-add NET_RAW`. If `CAP_NET_RAW` is missing, the agent logs a clear diagnostic and reports `available=false` (rendered as `—` on `/status`, never faking `100%` packet loss). Any future changes to default three-carrier targets must be double-verified for both **single-carrier ASN ownership** and **overseas ICMP reachability**.

## Development Setup

Requirements: Rust stable and Node.js 24. Build the embedded dashboard before any server build or workspace tests:

```sh
(cd web && npm ci && npm run build)
export NODVANTA_ADMIN_PASSWORD='replace-with-a-unique-password'
cargo run -p nodvanta-server
```

## Security & Password Recovery

Email password recovery is intentionally not implemented. To reset a forgotten admin password on the server host, stop the service and run:

```sh
DATABASE_URL='sqlite:///var/lib/nodvanta/nodvanta.db?mode=rwc' \
NODVANTA_ADMIN_PASSWORD='new-strong-password-12-plus' \
nodvanta-server --reset-admin-password
```

This updates the Argon2id hash, revokes all active sessions, and writes an audit log entry. For remote access, terminate TLS at a trusted reverse proxy with `NODVANTA_SECURE_COOKIE=true`.

## License

GPL-3.0-only. See [LICENSE](LICENSE).
