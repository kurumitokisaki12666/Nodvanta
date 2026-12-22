# Changelog

## 1.1.3 - 2026-12-22
- Searchable Region/City & Provider Combobox Presets (`地区/城市/服务商可搜索下拉预设，支持手填`):
  - Add `web/src/presets.ts` with 24 pinned common regions + full ISO-3166-1 country/territory list with flags and linked city presets, 44+ common VPS providers (custom entries persisted in `localStorage`), and currency dropdown (`CNY / USD / EUR / JPY / HKD / SGD / GBP`, default `CNY`).
  - Add reusable `SearchCombobox.vue` in the Add/Edit Server modal; store region as `国家 · 城市`, display flag + city on status cards and admin rows while remaining fully compatible with legacy plain-text values.
- Rename 「节点」→「服务器」 (`Node` → `Server`):
  - Update all UI strings in `web/src/i18n.ts` (including audit log display translations) without changing any API endpoints, DB columns, or code identifiers.
- Solid Opaque Modals (`全站弹窗实底不透明`):
  - Switch `.modal`, `.modal-card`, and `.modal-actions` to opaque `var(--surface-solid)`, deepen `.modal-backdrop` with blur, and style `.modal select` with high-contrast backgrounds.

## 1.1.2 - 2026-12-22
- Right-Side Node Detail Drawer & Mobile Bottom Sheet (`详情改右侧抽屉 / 手机底部 sheet，零后端改动`):
  - Add reusable `NodeDrawer.vue` (`min(640px, 92vw)` frosted-glass slide-in on desktop, `90dvh` bottom sheet on mobile, `240ms` transform transition respecting `prefers-reduced-motion`).
  - Support scrim click, `ESC`, close button, full keyboard focus trap with return focus to triggering card, Prev/Next node switching without closing, and `?node=<id>` deep-link sync.
  - Remove inline card expand/collapse logic and `全部展开 / 全部收起` buttons on both `/status` and Admin so the card grid never stretches or reflows; `v4/v6` toggle stops propagation cleanly.
  - Drawer contains 2×2 metric tiles, 3-row carrier sparklines (`v4/v6` independent), `1h/6h/24h/7d/30d` range picker, and 2-column charts (`1-col` mobile) capped at `<= 200px` height.
- Auto-Scaling Chart Y-Axis (`图表 Y 轴自动缩放，告别 0-100% 大片空白`):
  - Add `maxCap` prop in `MetricChart.vue` so CPU/Memory/Network/Disk/Latency auto-scale to **`max * 1.2`** (20% headroom, capped at `100%` for percentages) with real tick values.

## 1.1.1 - 2026-12-21
- UI Craft & Micro-Interaction Polish (`仅前端视觉与交互，零后端/API 改动`):
  - **5-level typographic hierarchy & rhythmic spacing** (inspired by `allo.joshpuckett.me`): `20px` brand, `28–30px` semibold `tabular-nums` KPI big numbers, `15px` node names, `13.5px` metric values, `11.5px` muted captions; `32px` section rhythm vs `12–16px` intra-card spacing.
  - **Ambient frosted glass depth & refined light mode** (inspired by `komari` & `tz.hfdz.cc.cd`): subtle architectural hairline grid + restrained dark radial depth (no purple-blue AI slop), `18px` blur + `1px` crisp white rim + top inner highlight + hover shadow elevation; airy daylight white frosted light theme (not a simple dark invert).
  - **Data-driven micro-interactions** (inspired by `uiverse` & `animejs`, zero heavy libraries): `AnimatedNumber.vue` cubic ease-out KPI tweening, `40ms` staggered card entrance (capped at 8 cards), `180ms` hover lift (`translateY(-2px)`), online breathing status dot, offline rose-tinted wash + subtle inner grayscale, `1.5px` carrier sparklines with translucent vertical area fills (`buildCarrierSparkAreaPath`), tactile button press (`scale(0.98)`), hover-expanding range sliders, focus rings, table row hover highlight, mobile `390px` horizontal-scrolling filter pills, and full `prefers-reduced-motion` support.
  - Document complete 5-site borrowing comparison table in `docs/ui-references-v1.1.1.md`.

## 1.1.0 - 2026-12-21
- Three-Carrier Probe Noise Reduction & 5-Minute Rolling Loss (`20 包采样与 5 分钟滚动丢包`):
  - Increase Agent ICMPv4 / ICMPv6 / TCPing probes from **10 to 20 packets per carrier per round** (200ms interval, async without blocking heartbeat).
  - Compute true 5-minute rolling loss% & sample count (`rolling_loss_5m_percent`, `rolling_samples_5m`) on both `/api/v1/public/status` and `/api/v1/nodes`; color grade by rolling loss while showing true current-round value + compact `5分 X%` label.
  - Switch `sanwang_*_loss` alert evaluation to 5-minute rolling window (requiring ≥ 3 rounds when `duration_sec >= 120`) with explicit window/sample details in alert messages; add unit tests `rolling_loss_window_filters_spikes_and_averages_accurately`.
- Real Per-Target City & Distance Display (`三网每目标实际城市与距离透出`):
  - Add migration `0017_v110_sanwang_dist_km.sql`, persist `sanwang_*_dist_km` alongside `sanwang_*_city` (custom edits mark carrier as `自定义`), expose `distance_km` on APIs, and display actual city per carrier on `/status` and `城市 +XXkm` on Admin cards.
- Onboarding, Default Rules Preview & Health Check Example (`解决功能空转`):
  - Add dismissible 3-step onboarding banner when `notification_channels == 0` (`选择渠道 → 填写凭据 → 测试送达`).
  - Add `一键生成默认告警规则` preview checklist (offline 3m, expiry 7d, 5m rolling loss >10%, disk 90%, disk forecast ≤14d) — never silently creates.
  - Add one-click example service check (`/api/health`) on empty Checks page.
- Batch Route/Unlock Diagnostics & Built-in UDP Fallback (`一键全测与路线追踪降级`):
  - Add `一键全测（全部节点）` with live progress polling (3s) and install-command hints in `DiagPanel.vue` (latest 10 jobs).
  - Add pure-Rust TTL-stepping **built-in UDP trace fallback** (`mtr → traceroute → traceroute6 → builtin-udp`, Windows `tracert → builtin-udp`).
- Agent Version Drift Warning (`Agent 版本不一致标黄提示`):
  - Expose `server_version` on `/api/v1/bootstrap`; highlight outdated agents yellow on Admin cards only (hidden on `/status` to prevent fingerprinting) with one-click copy upgrade command (SHA256-verified).
- 7-Day Disk Exhaustion Forecast (`磁盘预计写满预测`):
  - Add linear 7-day disk growth forecast (`compute_disk_forecast`, returns `—` when `<2` days or non-positive growth), Admin card warning (`<14d` yellow / `<7d` red), and `disk_forecast_days` alert rule metric with unit tests.

## 1.0.9 - 2026-12-21
- Expanded Card Layout Redesign (`卡片展开态重构，消除拉伸留白与居中漂浮`):
  - Fix `.nc-carriers` alignment (`align-items: stretch; width: 100%`) so 3-row carrier sparklines never shrink and float centered inside wide cards.
  - On desktop (`>= 960px`), an expanded node card switches to a compact 4-column metric bar + 3-column horizontal carrier sparkline strip seamlessly docked to the 2-column charts panel beneath (`border-radius` & `border-top` unified), with `grid-auto-flow: dense` eliminating orphan gaps in the card grid.

## 1.0.8 - 2026-12-21
- Frosted Glassmorphism Polish & Built-in HD Anime Wallpaper Gallery (`毛玻璃质感补完与内置高清图库`):
  - Add 6 embedded original 1920×1080 dark anime-scenery wallpapers (`crimson-clockwork`, `midnight-shrine`, `tokyo-rain`, `sakura-eclipse`, `starlit-observatory`, `obsidian-aurora`, OFF by default) plus local `NODVANTA_WALLPAPERS_DIR` (`wallpapers/`) auto-scan framework (`GET /api/v1/wallpapers`, `GET /api/v1/wallpapers/local/{filename}`) with strict path-traversal & real-image validation.
  - Upgrade default neutral dark/light ambient mesh backdrop so frosted glass cards (`rgba(16,22,34,0.62)`, `18px` blur, top inner highlight, default `14px` radius via `0016` migration, subtle hover lift) have depth out of the box even without a wallpaper.
  - Remove duplicate top overview numbers from `/status` header so summary appears once in the compact 6-card KPI row with qualitative health rating.
  - Upgrade `/status` and Admin node cards to equal-height full-content cards with 6px semantic metric bars and a dedicated **3-row Three-Carrier Sparkline** block (`电信/联通/移动`, each showing actual target city + real 1-hour latency SVG sparkline + colored ms + colored loss %, with per-node `v4/v6` toggle).
- 19 Nearby Cross-City Three-Carrier Clusters (`≤150km 近城跨城三网城市群套餐`):
  - Upgrade existing 14 bundles with verified `≤150km` nearby cross-city fills (e.g. `沪苏` v6 CT via Suzhou +85km, `津京` v6 CT/CU via Beijing +110km, `成德绵` full v4+v6, `长株潭`/`西咸` full v4) and add 5 new clusters (`苏锡常`, `合芜`, `济淄泰`, `沈抚鞍`, `厦漳泉`), all double-verified via RIPEstat ASN + overseas ICMP/ICMPv6; document full table & excluded candidates in `docs/sanwang-clusters.md`.

## 1.0.7 - 2026-12-21
- Full Glassmorphism Card-Grid UI Upgrade (`毛玻璃卡片制全站视觉升级`):
  - Upgrade both `/status` and Admin fleet to a default dark/light glassmorphism card grid (3–4 columns on desktop, 1 column on mobile) with 2×2 fixed-semantic metric tiles (CPU Blue, Memory Teal, Disk Orange, Traffic Purple), offline full-card tinting, 6-card top KPI bar with qualitative health rating, filter pills with real counts (`全部`/`在线`/`离线`/`高负载`/`即将到期`/group), card/list view toggle, and inline 2-column chart expansion below each card.
- Zero-Overflow Admin Tables & Build-Version Footer (`后台表格零横向溢出与构建版本号自动注入`):
  - Fix Admin nodes table overflow on 1280/1440/1920/390px via merged CPU+Load, sticky-right `.col-actions`, progressive responsive hiding, and card-grid default so Edit/Actions are always directly visible without horizontal scrolling; apply sticky-actions & wrapping across Checks/Alerts/Diag tables.
  - Inject `__APP_VERSION__` from `web/package.json` via Vite `define` into footers & `themes.ts` and bump `sw.js` cache key to `nodvanta-shell-107` so footers never display stale hardcoded versions.
- 14 Verified Same-City Three-Carrier Bundles (`14 套同城三网套餐 + 分区筛选与搜索`):
  - Expand verified same-city bundles to 14 cities across 6 regions (`广州`/`深圳`/`福州/厦门`/`上海`/`杭州`/`南京`/`北京`/`天津`/`郑州`/`武汉`/`长沙`/`成都`/`重庆`/`西安`, 10 complete 3-carrier IPv4 cities + verified IPv6 targets, missing slots honestly marked), with region pills, search bar, and unsaved-changes badge.
- Real Per-Node Route Trace & 9-Service IP Unlock (`节点实测回程路由追踪 + 9 服务 IP 解锁`):
  - Add migration `0015_node_diagnostics_and_fx.sql` (`node_diag_jobs`, `node_unlock_latest`, `fx_rates`) and heartbeat job dispatch (`HeartbeatResponse.diag_jobs`) so agents run real return route traces (`mtr`/`traceroute`/`tracert`) and 9-service IP unlock probes (Netflix Full/Originals, Disney+, YouTube Premium, ChatGPT, Claude, Gemini, TikTok, Spotify, Steam currency) from the node's own egress IP.
  - Enrich route hops on server with RIPEstat ASN/org and classify carrier routes (`电信 CN2 GIA`/`CN2 GT`/`163`, `联通 9929`/`169`, `移动 CMIN2`/`CMI`, `教育网 CERNET`) with hop-level evidence; keep panel-local checks explicitly labeled `面板机（本机）`.
- Grouped Collapsible Sidebar Navigation, Toast & Safety Confirmations (`分组可折叠侧栏 + 全局 Toast + 危险操作二次确认`):
  - Replace top `.nav-pill` bar with a 200px collapsible grouped sidebar (`监控`/`资产`/`设置`/`工具`, collapses to 56px, URL `#hash` sync, mobile bottom nav), decompose `服务检测` into `服务检测` / `三网与阈值` / `公开状态页`, merge Theme Packs into `外观`, add global toast stack (`z-index: 2200`), pause polling when `document.hidden`, and add destructive confirmations for token rotation, backup import, YAML apply, task deletion, and API token revocation.
- Version Unification: Align version to `1.0.7` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, `docs/deployment-zh.md`, `web/public/sw.js`, and injected `__APP_VERSION__`.

## 1.0.6 - 2026-12-21
- Same-City Three-Carrier Target Bundles (`同城三网成套探测目标`):
  - Replace mixed cross-city defaults (Shanghai/Chongqing/Shanghai v4 & Guangdong/Chongqing/Henan v6) with verified same-city bundles so latency differences reflect carrier routing instead of geographic distance.
  - Provide 4 RIPEstat-ASN + live overseas ICMP/ICMPv6 verified city bundles (`广州` default, `上海`, `北京`, `成都`) with multiple verified backup targets per carrier; honestly leave unavailable IPv6 carrier slots empty (`""`, rendered as `—`) instead of substituting another city.
  - Add migration `0014_sanwang_same_city_defaults.sql` to automatically migrate legacy cross-city defaults to the Guangzhou bundle (and clear stale mixed-city samples) while preserving user-customized targets untouched.
  - Redesign Admin three-carrier settings in `ChecksPanel.vue` around primary city-bundle cards + secondary per-carrier overrides/backups; automatically clear stale `sanwang_samples`/`sanwang_rollups` whenever targets or city bundle change so old/new city data never mix on one curve.
  - Display the active target city (`广州`/`上海`/`北京`/`成都`) in `/status` header, inline carrier toggle bar, and chart titles (`三网延迟 · 广州 · 24h`).
- Version Unification: Align version to `1.0.6` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, `docs/deployment-zh.md`, `web/src/themes.ts`, and frontend UI.

## 1.0.5 - 2026-12-21
- Multi-Series Chart Alignment & Null-Gap Fix (`修复三网曲线锯齿与图例假 0ms`):
  - Extract shared chart data pipeline (`web/src/chartData.ts`) used by both `/status` and Admin fleet detail charts: cluster staggered carrier probe timestamps (CT/CU/CM offset by several seconds, even across minute boundaries) into unified probe rounds instead of taking a raw timestamp union with missing values coerced to `0`.
  - Preserve `null` latency on 100% packet loss (`avg_ms: null, loss_percent: 100`) so latency lines break cleanly while loss lines remain at `100%` (never dropping to `0ms`); render isolated single points as dots.
  - Update chart legends to display each series' latest non-null finite value (or `—` when absent) instead of `0ms`; keep missing values as `null` across Network, Disk I/O, Memory, and Disk multi-series charts.
  - Add frontend unit tests (`web/src/chartData.test.ts`, wired into CI `npm test`) covering staggered carrier alignment, 100%-loss broken latency paths, latest non-null legends, and pixel-budget downsampling.
- Responsive Full-Fit Charts Without Horizontal Scroll (`修复图表横向滚动溢出`):
  - Add `ResizeObserver` width tracking in `MetricChart.vue` so SVGs render 100% inside their container width with adaptive X-axis ticks (`HH:mm` / `MM-DD HH:mm`) and pixel-budget downsampling on dense datasets (no wide canvas stretching).
  - Constrain Admin inline `.admin-expand-inner` via `.table-wrap { container-type: inline-size }` + `position: sticky; left: 0; width: min(100%, 100cqw)` so 2-column desktop and 1-column mobile charts fit in one screen without horizontal dragging.
- Version Unification: Align version to `1.0.5` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, `docs/deployment-zh.md`, `web/src/themes.ts`, and frontend UI.

## 1.0.4 - 2026-12-21
- Inline Multi-Node Expansion & 2-Column Charts (`行内多开展开 + 桌面两列图表`):
  - Revert the v1.0.3 right-side drawer in favor of smooth inline expansion (`240ms` `grid-template-rows`, `prefers-reduced-motion` safe) directly below each node row on both `/status` and Admin fleet table.
  - Support expanding multiple nodes simultaneously for side-by-side comparison, persist expanded node IDs in `localStorage` across reloads, and add top `全部展开` / `全部收起` batch buttons.
  - Arrange expanded history charts in a 2-column desktop grid (CPU/RAM, Network/Disk I/O, Carrier Latency/Loss) collapsing cleanly to 1 column on mobile while preserving >=2 nodes above the fold and per-node IPv4/IPv6 carrier switching inside the expanded panel.
  - Convert `?node=<id>` deep-link to auto-expand the target node and scroll to its row.
- High-Customization Appearance System (`外观高自定义设置页`):
  - Add Admin `外观` (`AppearancePanel.vue`) + server-persisted `/api/v1/appearance` & read-only `/api/v1/public/appearance` endpoints (migration `0013_appearance.sql` for validated background image storage) so settings apply consistently across devices on both `/status` and Admin.
  - Custom background: server-stored image upload (magic-byte verified PNG/JPEG/WebP/GIF <= 5 MB, path-traversal & SVG/script polyglot rejection, served with `X-Content-Type-Options: nosniff` + `CSP: default-src 'none'; sandbox`) or `https://` URL (never fetched by server to prevent SSRF), adjustable blur, darkening overlay (default 72%), cover/center/repeat positioning, one-click clear, and live worst-case contrast readability self-check.
  - Colors & presets: one-click `默认深色` / `狂三酒红` / `浅色` / `纯黑` built-in presets, custom pickers for accent/online/warn/danger/chart-line colors, and save-as-custom-preset management.
  - Density, geometry & visibility: row density (`紧凑`/`标准`/`宽松`), border radius (`0–16px`), base font size (`12–16px`), max content width (`1040–1680px`), status page field toggles (region, provider, expiry, remaining value, three-carrier, 90-day uptime strip), default expand state, and default three-carrier IP family.
  - Advanced custom CSS with dual client+server validation blocking `@import`, `url()`, `image-set()`, `expression()`, `javascript:`, and `</style`/`<script` injection; JSON export/import and one-click reset to defaults.
- Version Unification: Align version to `1.0.4` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, `docs/deployment-zh.md`, `web/src/themes.ts`, and frontend UI.

## 1.0.3 - 2026-12-21
- Right-Side Node Detail Drawer (`节点详情右侧抽屉浮层`):
  - Replace full-page node detail navigation in Admin and inline accordion expansion on `/status` with a unified right-side slide-in drawer (`min(680px, 92vw)` on desktop, full-width bottom sheet `90dvh` on mobile `<= 720px`) over a translucent backdrop.
  - Keep the node list mounted in place so closing the drawer (backdrop click, `ESC`, or sticky Close button) returns immediately to the exact scroll position with zero page reload.
  - Add fixed drawer header with Prev / Next (`上一台` / `下一台`) adjacent-node navigation, independent scrollable body preserving all telemetry charts, per-node IPv4/IPv6 carrier toggle, Docker/mounts/cost details, and `?node=<id>` URL deep-link sync (auto-opens on load, clears on close).
  - Animate strictly with `transform` / `opacity` (`240ms`, respects `prefers-reduced-motion`).
- Version Unification: Align version to `1.0.3` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, `docs/deployment-zh.md`, `web/src/themes.ts`, and frontend UI.

## 1.0.2 - 2026-12-21
- Per-Node Independent IPv4/IPv6 Three-Carrier Toggle (`单节点独立三网协议栈切换`):
  - Add compact inline `v4 | v6` segmented toggle inside each node's three-carrier block on both `/status` and Admin fleet table (`web/src/sanwangPref.ts`), switching only that node's readings and expanded 24h latency/loss charts without full-page re-fetch.
  - Keep top `全部 IPv4` / `全部 IPv6` buttons as batch overrides; persist per-node selections in `localStorage` (`nodvanta_sw_ver_by_node`); disable `v6` button (or show `—`) on nodes without IPv6 data without fabricating 100% loss.
  - Preserve mobile 390px >=2 nodes above the fold and `prefers-reduced-motion`-safe 160–210ms transitions.
- Verified Regional Three-Carrier Target Presets & Status Quick Search:
  - Add RIPEstat + ICMP/ICMPv6 verified regional target presets (Shanghai / Guangdong / Chongqing / Beijing / Jiangsu / Henan) and one-click regional bundle selector in Admin `服务检测` while retaining full custom target editing.
  - Add `/` keyboard-shortcut quick filter input on `/status` (inspired by Komari / Nezha v1 / Beszel).
- Version Unification: Align version to `1.0.2` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, `docs/deployment-zh.md`, `web/src/themes.ts`, and frontend UI.

## 1.0.1 - 2026-12-21
- Full IPv6 Support (`IPv6 全面支持`):
  - **Dual-Stack Server & IPv6-Only Agent Connectivity**: `nodvanta-server` enables dual-stack (`IPV6_V6ONLY = false`) when `NODVANTA_BIND=[::]:8080` is configured (default `127.0.0.1:8080` unchanged); `install-agent.sh` validates bracketed IPv6 server URLs (`https://[2001:db8::1]:8443`), passes `curl -g` (globoff), and supports `NODVANTA_GITHUB_PROXY` for IPv6-only hosts reaching GitHub Releases.
  - **Native ICMPv6 Three-Carrier Probing**: Add native Rust ICMPv6 Echo (`socket2` `Domain::IPV6` + `Protocol::ICMPV6`, type 128/129) alongside IPv4 probing with double-verified single-carrier regional defaults (`240e:1f:1::1` CT Guangdong AS58543, `2408:8663::2` CU Chongqing AS4837, `2409:8088::a` CM Henan AS24445). Nodes without IPv6 (or IPv4) report `v6_available = false` (rendered as `—`) instead of fabricating 100% packet loss; permission-denied (`CAP_NET_RAW`) remains cleanly separated from packet loss.
  - **Service Checks IPv6 & SSRF Hardening**: Fix `parse_host_port` and HTTP host stripping for bare and bracketed IPv6 literals (`240e:1f:1::1`, `[::1]:8080`); harden `is_private_v6` to also block `fec0::/10`, `2001:db8::/32`, `100::/64`, and NAT64 `64:ff9b::/96` wrapping private IPv4.
  - **Node Stack Badges & IP Change Alert**: Display `双栈` / `仅IPv4` / `仅IPv6` stack badges in both admin fleet and `/status` (public status never exposes full IPv4/IPv6 addresses); add migration `0012_ipv6_support.sql` (`node_ip_state`) and `ip_change` alert rule firing on both IPv4 and IPv6 changes.
  - **Tools IPv6**: Pass `-6` to `mtr` / `traceroute` / `tracert` (with `traceroute6` fallback) for IPv6 route trace targets; report IPv6 egress in IP Quality checks (`无 IPv6 出口` when unavailable).
  - **Docs & Version Unification**: Add IPv6-only onboarding guide and Nginx/Caddy dual-stack reverse proxy examples to `docs/deployment-zh.md`; align version to `1.0.1` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, `docs/deployment-zh.md`, `web/src/themes.ts`, and frontend UI.

## 1.0.0 - 2026-12-21
- Traffic Calibration & Quota UX (`流量矫正`):
  - Add migration `0011_traffic_calibration_and_ledger.sql` (`node_traffic_calibration`) and `PUT /api/v1/nodes/{id}/traffic-calibration` with audit logging (`node.traffic_calibration`).
  - Support current-period traffic calibration in MB/GB (total or split RX/TX) with clear button; automatically resets on the next billing period and feeds into quota progress, public status, and `traffic_quota` alerts.
  - Upgrade monthly quota input to GB/TB unit selector (stored as bytes, backward-compatible); add traffic accounting mode (`both` / `tx` / `rx` / `max`) and 7-day daily average exhaust forecast (requires ≥ 3 distinct days, otherwise shows `数据不足`).
  - Verify counter wrap / agent restart never produces negative monthly deltas.
- Remaining Value & Asset Ledger (`剩余价值与成本账`):
  - Compute remaining days, remaining value (`price × remaining_days / cycle_days`), daily cost, and monthly normalized cost; localize billing cycles (`月付`/`季付`/`半年付`/`年付`/`两年付`/`三年付`/`一次性`) with legacy string mapping and automatic next-cycle renewal projection (`已自动续期推算`).
  - Display remaining value + days inline in both admin fleet and `/status`, daily/cycle/unit costs in node detail & drawers, and multi-currency totals separately in top summary bars (never mixing currencies).
  - Add dedicated **账目 / Ledger** tab (`LedgerPanel.vue`): Asset Overview, offline manual FX conversion, Resale Remaining Value Calculator (fixed price & target premium modes), Renewal Calendar + 7-day top reminder banner, Traffic Pool Overview (metered vs unmetered), and Cost Advisories (idle / offline paid / expired paid / high packet loss).
- Layout & Ops Fixes:
  - Pin admin sidebar (`.rail`) with `position: sticky; top: 0; height: 100vh` (switching root `overflow-x: hidden` to `overflow-x: clip`) and make node modals vertically scrollable with fixed Save action bar.
  - Extract real client IP from `X-Forwarded-For` / `X-Real-IP` only when peer is loopback or private/Docker bridge (`127.0.0.1`, `172.17.0.1`, etc.).
  - Localize historical English audit actors & details (`anonymous`, `cli`, `invalid password`, etc.) in the display layer.
  - Add node maintenance windows (`maintenance_until`, suppresses alerts and marks `维护中`), batch node delete (`POST /api/v1/nodes/batch-delete`), one-click install command option generator, and service check CSV export.
- Version Unification: Align version to `1.0.0` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, `docs/deployment-zh.md`, `web/src/themes.ts`, and frontend UI.

## 0.9.1 - 2026-12-21
- Full Chinese & English Localization (`i18n`):
  - Migrate all user-visible UI strings across all 11 Vue components (`App.vue`, `PublicStatusView.vue`, `AlertsPanel.vue`, `ChecksPanel.vue`, `ToolsPanel.vue`, `MetricChart.vue`, `RegionMap.vue`, `OtpPanel.vue`, `Locations.vue`, `Themes.vue`, `PushPanel.vue`) into the strictly-typed `web/src/i18n.ts` dictionary with reactive language switching (`zh` default / `en`).
  - Map server HTTP error codes, theme parser errors, status/severity/metric/channel enums, and audit action names into localized display copy so raw English errors are never exposed in Chinese mode.
  - Format durations, relative timestamps, and expiry countdowns by locale (`3天17时`, `27天后到期` in zh; `3d 17h`, `27d left` in en) while preserving tabular numerals.
- Automated i18n CI Gate:
  - Add `web/scripts/check-i18n.mjs` (`npm run check:i18n`) verifying exact `zh`/`en` key parity and scanning all `web/src/**/*.vue` templates (plus static `placeholder`/`title`/`aria-label`/`alt` attributes) for hardcoded UI text outside the proper-noun whitelist; wired into `npm run build` and `.github/workflows/ci.yml`.
- Version Unification: Align version to `0.9.1` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, `docs/deployment-zh.md`, `web/src/themes.ts`, and frontend UI.

## 0.9.0 - 2026-12-21
- Add offline region maps, five linked history ranges with disk I/O, compact container rows and validated JSON/ZIP palettes.
- Add nine notification integrations, encrypted settings, opt-in agent check locations with graded alerts, admin TOTP, Web Push and a standalone Worker.
- Back up the database before upgrade and preserve nodvanta.key after migration. Web SSH is unavailable. See [setup, local evidence and remaining checks](docs/status-0.9.0.md).

## 0.8.2 - 2026-12-21
- Replace letter marks and nested mobile layouts with a responsive status list, inline carrier loss and latency, per-resource usage, reporting age and a CPU trend.
- Add a public-only 24h metrics view and UTC heartbeat coverage from hourly rollups. Empty days stay unknown. Kernel follows OS visibility. Mount paths and usage are opt-in.
- Add keyboard disclosure, reduced motion and gap-aware carrier charts. Probe and alert behavior is unchanged.

## 0.8.1 - 2026-12-21
- Native ICMP Three-Carrier Probing (Fix):
  - Replace TCPing default with native Rust ICMP Echo (`socket2` raw/dgram socket, no shelling out to `ping`), sending 10 echo requests per carrier at 200ms intervals (2s timeout) with per-carrier ICMP identifiers so concurrent CT/CU/CM probes never cross-talk.
  - Keep TCPing as an optional configurable mode (`sanwang_mode = "icmp" | "tcp"`).
  - Separate "probe unavailable / missing `CAP_NET_RAW`" from "100% packet loss": on `EPERM`/`EACCES`, the agent logs a clear startup & probe diagnostic and reports `available: false` with `ct/cu/cm = null` (status page renders `—`, admin panel shows the exact reason, and packet-loss alerts do NOT false-fire).
- Verified Overseas-Reachable Defaults:
  - Retain CT `202.96.209.5` (Shanghai AS4812) and CM `211.136.112.50` (Shanghai AS24400); switch CU default from `210.22.70.3` to `221.5.203.98` (Chongqing AS4837 `UNICOM-CQ`, verified reachable via ICMP from overseas nodes). Document double-verification policy (ASN + overseas reachability).
- Non-Root `CAP_NET_RAW` Permissions:
  - Add `AmbientCapabilities=CAP_NET_RAW` and `CapabilityBoundingSet=CAP_NET_RAW` to `deploy/nodvanta-agent.service` and `scripts/install-agent.sh` while keeping `User=nodvanta` non-root; document existing-install systemd upgrade and Docker `--cap-add NET_RAW`.
- Clean Polluted v0.8.0 History:
  - Add migration `0009_clean_v080_sanwang_history.sql` to remove v0.8.0 TCPing 100%-loss pollution and migrate saved v0.8.0 default targets; add `DELETE /api/v1/sanwang/history` endpoint and admin "清空三网历史" button.
- Version Unification: Align version to `0.8.1` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, `docs/deployment-zh.md`, and frontend UI.

## 0.8.0 - 2026-12-20
- Three-Carrier Latency & Packet Loss (`三网延迟 + 丢包`):
  - Agent async TCPing loop (`crates/agent/src/main.rs`): runs independently every 60s (concurrently across CT/CU/CM, 10 TCP handshakes per carrier at 200ms intervals, 2s per-probe timeout, immediate disconnect; no ICMP required). Reports 100% packet loss with `avg_ms: null` when all probes fail without blocking telemetry or faking `0ms`.
  - Verified single-carrier non-anycast regional defaults: China Telecom `202.96.209.5:53` (AS4812 `CHINANET-SH`), China Unicom `210.22.70.3:53` (AS17621 `CNCNET-SH`), China Mobile `211.136.112.50:53` (AS24400 `CMNET-shanghai`). Targets and interval are configurable in the admin panel and synced to agents on the next heartbeat response (`HeartbeatResponse`).
  - Server storage & API (`0008_sanwang_metrics.sql`): raw + hourly rollup tables with automatic retention cleanup matching existing metrics; `GET /api/v1/nodes/{id}/sanwang` and rate-limited `GET /api/v1/public/nodes/{id}/sanwang`; `/api/v1/public/status` exposes `sanwang: { ct, cu, cm }` (gated by `public_show_sanwang`) and configurable `thresholds`.
  - Three-carrier alert rules (`sanwang_{ct,cu,cm,any}_{latency,loss}`): sustained-duration trigger, deduplication, cooldown, and recovery notifications via Telegram/Email/Webhook.
  - Frontend (`/status` + Admin): compact three-carrier display (`电信 Xms/Y% · 联通 ... · 移动 ...`) with separate latency & loss color thresholds and explicit direction label (`机器 → 国内`), 24h three-carrier latency & loss charts in expanded drawers and Node Detail, and preserved `v0.7.0` restrained flat dark/light/kurumi visual design.
- Configurable Thresholds & Traffic Quota Progress:
  - Configurable disk warning/danger thresholds (default `80%` warn / `90%` danger) and latency/loss color thresholds in the admin panel.
  - Monthly traffic quota progress displays `本月已用 X / 配额 Y (Z%)` (`>80%` yellow, `>95%` red) and omits percentage when quota is unset.
- Version Unification: Align version to `0.8.0` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, and frontend UI.

## 0.7.0 - 2026-12-20
- Visual & Hierarchy Redesign: Remove all gradients, glow shadows, and large-area glassmorphism in favor of a restrained flat dark slate aesthetic (`#0e1116` / `#151921` / `1px` hairline borders / `6–8px` radius) with a single online-green accent (warning amber >80%, danger red >90% / offline / <7d expiry) and `tabular-nums` typography.
- Kurumi Theme (`狂三`): Add optional `kurumi` theme keeping the same quiet dark base with deep crimson accents only on logo, online dot, active links, primary bar, and a minimalist 16px ticking clock dial (respects `prefers-reduced-motion`).
- Scannable Information Hierarchy: Redesign `/status` desktop into a high-density single-row-per-node list with inline expandable detail drawers and tail sparklines; redesign mobile into compact flat cards (no nested boxes, >=2 nodes visible above the fold); collapse top KPI cards into a single-line summary bar; sort abnormal nodes (offline, disk >85%, expiry <7d) to the top; sync admin fleet view to the same flat visual language.
- Data-Driven Motion: Add staggered entrance, smooth progress bar width transitions, status-change ripple ring, numeric update tick highlight, and full `prefers-reduced-motion` support (transform/opacity only, no infinite background loops).
- Agent `load_avg` Fix: Read Linux `/proc/loadavg` directly with `libc::getloadavg` return-code-checked fallback; return `None` (rendered as `—`) when unavailable instead of fabricating `[0, 0, 0]`.
- Version Unification: Align version to `0.7.0` across `Cargo.toml`, `web/package.json`, `CHANGELOG.md`, `README.md`, and frontend UI.

## 0.6.0 - 2026-12-20
- Status Page & API: Expand `/api/v1/public/status` (additive, backward-compatible) with `load_avg`, `uptime_seconds`, `network_rx_bps`, `network_tx_bps`, `mem_used/total`, `disk_used/total`, `monthly_traffic`, `expires_on`/`days_until_expiry`, `provider`, `os_name`, `arch`, `last_seen_seconds_ago`, 1h downsampled `sparkline`, top `summary`, and service check segmented `history_bars`.
- Privacy & Rate Limiting: Add rate-limited `/api/v1/public/nodes/{id}/sparkline` (returns 404 for non-public nodes), admin privacy toggles (`public_show_os`, `public_show_provider`, `public_show_expiry`), and strict stripping of IP, hostname, notes, and tokens from all public endpoints.
- UI Redesign: Split minified `style.css` into modular `styles/tokens.css`, `styles/base.css`, and `styles/status.css`; make frosted dark glassmorphism (`glass`) the default theme alongside `dark` and `light`; default the entire UI (including `/status` and login) to Simplified Chinese with English switch; redesign `/status` into a mobile-first 1–4 column card grid with progress bars, sparklines, breathing status dots, expiry highlights (<7 days), and Uptime Kuma-style check bars (hidden when empty); add inline progress bars and load avg to the admin fleet table.
- Disk Accounting Fix: On Unix/Linux, compute disk `total` and `used` via `statvfs` (`(f_blocks - f_bfree) * f_frsize`) to match `df`, canonicalize `/dev/*` symlinks, and exclude `/boot`, `/boot/*`, `/snap/*`, `/dev/loop*`, `fuse.*`, and container overlay/pseudo mounts.
- Docs & Release: Update `README.md` and `docs/deployment-zh.md` to `0.6.0`, add clean-container `install-agent.sh` verification in `release.yml`, and publish tag `v0.6.0`.

## 0.5.0 - 2026-12-20
- P2: Add optional read-only Docker container statistics in agent (`NODVANTA_ENABLE_DOCKER_STATS=true`) and node detail UI.
- P2: Add route trace runner (`mtr`/`traceroute` without shell interpolation; reports clearly when unavailable without fabricating output) with persisted trace history (`0007_p2_extensions.sql`).
- P2: Add configurable IP quality / unlock reachability checker (records `checked_at`, reports `unknown` on failure without fabricating results).
- P2: Add whitelisted preset tasks (`health_self_check`, `route_trace`) with timeout bounds, execution logs, and audit trail.
- P2: Add Config-as-Code YAML export/import (`/api/v1/config/export.yaml`, `/api/v1/config/import.yaml`) and SHA-256 hashed read-only API tokens (`ndv_ro_*`).
- P2: Add CSS-variable theme system (Dark / Light / Glassmorphism + custom variable import) and PWA manifest + service worker.
- P2: Add external fallback watchdog GitHub Actions workflow template (`.github/workflows/external-watchdog.yml`) and documentation (`docs/external-watchdog.md`).
- Security decision: Web SSH is intentionally omitted in 0.5.0 because providing a browser-to-host shell without secondary MFA, isolated PTY sandboxing, and session recording would weaken the security posture.

## 0.4.0 - 2026-12-20
- P1.3: Add synthetic service monitoring (`0006_monitors_status.sql`) supporting HTTP (status code, keyword, latency), TCP, Ping (with TCP fallback), DNS, and SSL certificate remaining-days checks using real TLS handshakes; default SSRF protection blocks private/loopback/reserved IPs with configurable override; check failures and recoveries automatically feed into alerts and history.
- P1.3: Add switchable Public Status Page (`/status` and `/api/v1/public/status`) showing only public nodes, public service checks with uptime/latency/SSL days, and administrator-published maintenance/outage announcements.
- P1.3: Add expiry countdown badges, monthly normalized cost summary by currency, and traffic quota warning indicators directly from existing `NodeMetadata` fields.
- P1.3: Add fleet search, group/tag filtering, sorting, region-grouped view, dark/light theme toggle, and Simplified Chinese (`zh-CN`) / English (`en`) interface switcher.

## 0.3.0 - 2026-12-20
- P1.2: Add debounced offline state machine (`pending` / `online` / `suspected` / `offline` / recovery) based on heartbeat interval (`0005_alerts_notifications.sql`).
- P1.2: Add alert rules engine supporting offline, CPU/memory/disk thresholds with sustained duration, monthly traffic quota percentage, and expiry countdown (30/7/3/1 days), with deduplication, cooldown, silence, and recovery notifications.
- P1.2: Add extensible notification channels (Telegram Bot, SMTP Email, Generic Webhook) with secret redaction, delivery logging, exponential retry, and panel test-send.
- P1.2: Add Alerts UI (incident feed with Ack/Silence, rule builder, channel management) and connect top-level Active Alerts counter to live database counts.

## 0.2.0 - 2026-12-20
- P1.1: Extend agent telemetry with per-core CPU, load average, swap, deduplicated per-mountpoint disks (skipping bind mounts and pseudo filesystems), real-time network RX/TX rates, Linux `/proc/diskstats` disk I/O rates, process count, temperature (shown as Unknown when unavailable), IPv4/IPv6, kernel version, architecture, and agent version.
- P1.1: Optimize agent footprint by removing per-cycle `System::refresh_all()` in favor of targeted CPU/memory/disk/network refreshes and lightweight `/proc` process counting.
- P1.1: Add time-series metrics history storage (`0004_metrics_history.sql`) with incremental tiered rollups (1m / 5m / 1h), configurable retention with periodic background cleanup, and billing-cycle monthly traffic accounting by `traffic_reset_day`.
- P1.1: Add node detail view with responsive SVG history charts (CPU, Memory, Network RX/TX, Disk) across selectable ranges (`1h`, `6h`, `24h`, `7d`, `30d`), per-core bars, mountpoint table, and live network rate + monthly traffic/quota progress in the fleet list.

## 0.1.0 - 2026-12-20
- P0 complete: Add GitHub Actions CI (`web` typecheck/build, `cargo fmt`, `clippy -D warnings`, `cargo test`, `shellcheck`, Docker image build + container health check) and Release workflow for static linux `amd64`/`arm64` musl binaries (`nodvanta-server` + `nodvanta-agent`) with `SHA256SUMS.txt`.
- P0 complete: Add production Linux one-line install scripts (`scripts/install-server.sh`, `scripts/install-agent.sh`) with SHA256 verification and hardened systemd units (`deploy/nodvanta-agent.service`); replace `cargo run` in the UI enrollment modal with production install script and binary commands.
- P0 complete: Add administrator password change, active session listing/revocation, persistent audit log (`0003_security_audit.sql`), and CLI password reset (`nodvanta-server --reset-admin-password`).
- P0 complete: Add online JSON backup export/import for nodes, metadata, and settings (node tokens are never exported in plaintext; newly imported nodes require token rotation), plus migration upgrade tests from 0.0.3 databases.

## 0.0.3 - 2026-12-20
- P0.2: Compile the built Vue dashboard into the server; serve HTML/assets without runtime frontend files, with MIME/cache headers and API-safe SPA fallback.
- P0.2: Add multistage Dockerfile, loopback-published Compose, hardened systemd template and Chinese deployment/upgrade/offline backup guidance. Linux/container execution remains unverified.
- P0.2: Require web build before server compilation and track asset changes for recompilation.

## 0.0.2 - 2026-12-20
- P0.1: Argon2id admin provisioning and login, HttpOnly/SameSite sessions, CSRF-guarded writes and login/request throttling.
- P0.1: Per-node bearer credentials stored as hashes; node registration, metadata update/delete and token rotation; authenticated heartbeat.
- P0.1: SQLite schema migration, TOML/environment config, bounded input validation and authenticated node management UI.
- P0.1: Correct root-based README quick start and URL-safe agent path with bearer authentication.

## 0.0.1 - 2026-12-20
- Initial Rust Agent/API, SQLite latest-state storage and Vue dashboard scaffold.
