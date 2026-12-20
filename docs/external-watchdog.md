# 外部兜底监控（External Watchdog）

当部署 Nodvanta 服务端面板的机器自身宕机或断网时，面板内部的告警引擎无法发出通知。Nodvanta 内置了开箱即用的 GitHub Actions 外部兜底监控工作流模板 [external-watchdog.yml](../.github/workflows/external-watchdog.yml)。

## 启用方法

1. 在你的 GitHub 仓库进入 **Settings → Secrets and variables → Actions**：
   - 在 **Variables** 中添加 `NODVANTA_PANEL_URL`（例如 `https://monitor.example.org`）；
   - 在 **Secrets** 中添加 `NODVANTA_WATCHDOG_WEBHOOK`（接收 JSON 告警的 Webhook 地址，如 Telegram 转发 Webhook / 企业微信 / 飞书 / 自建中继）。
2. 工作流每 15 分钟自动探测 `${NODVANTA_PANEL_URL}/api/health`（未配置变量时自动跳过，不会误报红灯）；当连续探测失败时立即向 `NODVANTA_WATCHDOG_WEBHOOK` 发送告警通知。
