# Nodvanta 0.9.0 升级与验证

## 验收边界

生产页面地址和部署入口未取得，未连接建站机。以下为同一 Windows 主机上的四个独立 agent，使用真实采集、原生 ICMP 和本地 SQLite。四个城市是用于验证投影的测试配置，不能据此推断物理位置。没有使用真实通知账户。时间均为 2026-12-21 JST。

| 本地浏览器 | 列表 | 展开 | 地图 |
|---|---|---|---|
| 1440×900 | [4 台](screenshots/local-090-1440.png) | [1 小时](screenshots/local-090-detail-1440.png) | [4 个点](screenshots/local-090-map-1440.png) |
| 390×844 | [首屏 3 台完整](screenshots/local-090-390.png) | [全长图](screenshots/local-090-detail-390.png) | [4 个点](screenshots/local-090-map-390.png) |

Chrome 实测三种布局页面宽度分别保持 1440 和 390。图中黄色标记来自测试机磁盘使用率超过警戒线。地图依据地区文本匹配代表城市，同城重复点击切换。未匹配项在列表标为未定位，不上传 IP。[地图数据来源](map-license.md)。

## 借鉴对照表增补

[保留上一版逐站明细](status-0.8.2.md)。以下行号对应 0.9.0。

| 来源 | 手法 | 落点 | 取舍 |
|---|---|---|---|
| [Beszel](https://github.com/henrygd/beszel) · [演示](https://beszel.dev/) | 共享范围的四图、百分比旁的容量与细条、容器紧凑行、背景分层 | PublicStatusView.vue L591–600、724–751，App.vue L862、918–923、995–1012，styles/status.css 末尾，styles/tokens.css L6–110 | 保留原有三网、历史用量和 90 日条，未复用其代码、素材或导航 |
| CF-Server-Monitor | 列表和地图切换 | RegionMap.vue | 不接第三方地理查询或瓦片 |
| Komari、NodeGet、purcarte | 主题元数据和局部磨砂 | themes.ts、Themes.vue、tokens.css | 限制为颜色变量，避免执行任意 CSS |
| Uptime Kuma | 按渠道测试并显示失败 | AlertsPanel.vue、providers.rs | 仅覆盖本轮指定渠道，不执行自定义脚本 |
| OpenStatus、UptimeFlare | 同一服务分点观测 | Locations.vue、agent/src/probes.rs | 保留面板检查，agent 本机显式授权 |
| Upptime、UptimeFlare、CF-Server-Monitor | 外置定时检查 | workers/watchdog | 不迁移面板和数据库 |
| ServerBee | 手机入口和告警 | manifest.webmanifest、PushPanel.vue、sw.js | 采用 PWA，免维护商店安装包 |
| 哪吒 | 评估会话管理 | otp.rs、OtpPanel.vue 实现管理员二次验证 | 未开放终端。缺少逐节点授权、专用用户 PTY、完整录屏回放/下载、会话限时、root 双确认与逐操作审计 |

## 升级前

先备份原数据库和配置，升级后自动迁移。新生成的 nodvanta.key 位于面板工作目录，systemd 默认 /var/lib/nodvanta，容器默认 /data。可用 NODVANTA_KEY_FILE 指向固定文件。单独加密备份该文件，限制为服务用户可读写。数据库和原始 32 字节密钥必须配套恢复。旧通知配置首次启动会迁移为 AES-256-GCM 密文。旧备份可能仍含明文，回滚须用升级前备份。

后台安全页绑定 TOTP，保存密钥到安全位置。使用 6 位、30 秒、SHA-1，保持服务器时钟同步。绑定要求当前密码及当期码，注销全部会话。同一时间步不可复用。尚无自助解绑和恢复码，丢失密钥时仅重置密码不能恢复登录。

## 使用

- 工具页导入 [Lagoon](themes/lagoon.json) 或只含 theme.json 的 ZIP。设置中的整个主题注册表上限 4096 字节。只接受白名单变量及六位十六进制颜色。站点默认主题用于未选择个人偏好的浏览器。
- 告警页选择企业微信、钉钉、飞书、Discord、Slack、Bark、Server酱、Gotify 或 ntfy。输入完整 HTTPS 机器人或消息地址，包含必要的路径或查询参数。Gotify 使用 /message 和应用令牌，ntfy 使用主题地址及可选 Bearer 令牌。未实现额外动态签名。测试失败会标红并记录 notification.failed。服务端接受不等于设备收到。
- 服务检测的检测点菜单可选 agent。每台先设环境变量 NODVANTA_CHECK_TARGETS=dns:example.com,http:https://example.com/ 并重启。逗号分隔，按类型和目标精确匹配，TCP 写 tcp:主机:端口，Ping 写 ping:主机。只允许自己有权监控的目标。默认不开启。HTTP 不跟随重定向，关键词最多读取 1 MiB。每轮每台领取一个任务。检查结果显示最近一次状态，缺测和过期不计失败。部分失败 warning，所有指定 agent 失败 critical，面板检查独立告警。
- PWA 使用 HTTPS。配置 NODVANTA_VAPID_PRIVATE 为持久 P-256 私钥原始 32 字节的无填充 Base64URL，NODVANTA_VAPID_CONTACT 为 mailto 或 HTTPS 联系地址。管理员在工具页订阅本机。离线只显示重连入口，不缓存后台或过期遥测。订阅和登录会话独立，共用设备退出前先取消订阅。
- [可选 Worker 部署](../workers/watchdog/README.md)。

## 本机复验

- 04:22:52 Wrangler dev 调度，模拟 503 与单节点离线，两次本地接收端分别收到 “Nodvanta: status API unavailable” 和 “Nodvanta: 1/1 offline”，调度均返回 200。
- 04:23:49 同一 DNS 目标 example.com 的 local-1 和 local-2 分别返回成功 17 ms 和 5 ms。04:26:50 再测为 4 ms 和 2 ms，后台显示两条结果。
- 04:26:52 不可达本地 ntfy 地址触发失败标记，配置脱敏。04:26:55 起依次导入 JSON、含 URL 的变量、脚本字段、ZIP，结果依次成功、拒绝、拒绝、成功。成功时浏览器读取到 #52c7ca。
- 04:26:58–59 TOTP 空码及复用码均返回 401，04:27:31 下一时间步有效码登录成功。
