# Nodvanta 0.8.2 · 状态页设计与实测

## 借鉴对照表

[0.9.0 增补 Beszel 对照与截图](status-0.9.0.md)

行号对应 v0.8.2。样式位于 [status.css](../web/src/styles/status.css)，模板位于 [PublicStatusView.vue](../web/src/components/PublicStatusView.vue)。所有组件均由项目自行实现。

| 来源 | 借鉴手法 | 代码位置 | 舍弃内容与原因 |
|---|---|---|---|
| [Allo](https://allo.joshpuckett.me/) | 26px 纯文字站名、16px 主值、11–12px 注释，用字距和留白分组 | status.css L22、L101–153 | 大型字样和字体展示会挤压节点 |
| [Linear](https://linear.app/) | 共用列轨、细分隔线、悬停或键盘聚焦才显示展开符号 | status.css L94–114、L197–209 | 多栏导航占用监控宽度 |
| [Grafana](https://grafana.com/docs/grafana/latest/panels-visualizations/visualizations/stat/) | 单条 CPU 折线、常规值中性、延迟和丢包独立着色 | PublicStatusView.vue L294–307、L607–656 | 彩色面板会分散阈值信号 |
| [GitHub Status](https://www.githubstatus.com/) | 每个节点一行，90 个按天排列的可用性刻度 | PublicStatusView.vue L555、L658–672 | 缺测日用灰色，不能默认健康 |
| [OpenAI Status](https://status.openai.com/) | 独立组件历史、日期与观测值提示、今日摘要 | status.css L210–233，PublicStatusView.vue L658–672 | 服务级汇总会掩盖单机故障 |
| [Anime.js](https://animejs.com/) | 数字短距离滚入 210ms、用量 320ms、抽屉 280ms | status.css L162、L234、L275 | 持续循环会干扰轮询阅读 |
| [UIverse](https://uiverse.io/elements) | 主题按钮按下收至 94%，松开复位 | status.css L60–73 | 发光和立体装饰不符合主题 |
| [Vercel](https://vercel.com/design/guidelines) | 原生按钮、可见焦点、44px 触控、等宽数字、减少动态效果 | status.css L1–8、L41–77、L412，PublicStatusView.vue L555–559 | 快捷键系统超出公开页需求 |
| [Plausible](https://plausible.io/) | 顶栏四个汇总值紧邻各自标签 | PublicStatusView.vue L498–513 | 时间筛选会改变实时视图语义 |
| [Codrops](https://tympanus.net/codrops/) | 网格轨道从折叠过渡到内容自然高度 | status.css L234–245 | 页面转场会打断节点对照 |
| [GSAP](https://gsap.com/) | 分离数字位移和进度缩放的节奏，用 CSS transform 实现 | status.css L162–169、L275–282 | 简单过渡无需额外运行库 |
| [Emil Kowalski](https://emilkowal.ski/) | 高频交互反馈短于内容展开，变化值单独重播 | status.css L71、L275，PublicStatusView.vue L577、L592–598 | 整行重播容易造成闪烁 |
| [Rauno](https://rauno.me/) | 操作符预留固定宽度，显隐时邻列位置稳定 | status.css L101–114、L197–204 | 指针跟随效果不适合键盘和触屏 |
| [Mobbin](https://mobbin.com/) | 小屏按身份与线路、资源与速率划分两条阅读带 | status.css L312–411 | 横向滑动和卡片堆叠增加查找成本 |

## 历史数据口径

- [只读汇总](../crates/server/src/status.rs) 使用已有 UTC 小时桶。每日在线小时占比为有心跳的小时数除以观察窗口内的小时数。首日从首次观测的小时起算，今天统计到当前小时。整天缺测保留灰位。一个小时内的短暂离线无法由小时桶精确还原。
- 公开节点的资源历史固定查询 24 小时、5 分钟聚合。三网沿用已有公开接口。内核受公开系统开关控制。公开挂载路径和用量需在后台单独开启，默认关闭。
- Windows Agent 无 Linux 负载三值。空字段显示破折号。

## 隔离部署告警实测

2026-12-20 UTC，四个 Windows Agent 进程、本地 SQLite 和独立 Server。下列时刻取自管理端事件接口，精确到秒。测试未改生产配置，未核验外部消息送达。

| 事件 | 操作 | 触发 | 恢复 |
|---|---|---|---|
| sanwang_ct_loss | local-1 的电信通道用 TCP 连接未监听的回环端口，损失超过 50% 后切回正在监听的端口 | 18:44:41 | 18:44:51 |
| offline | 18:44:12 停止 local-2，18:45:42 重启 | 18:45:41 | 18:45:51 |

截图使用默认三网 ICMP。告警故障注入与截图分开进行。

## 本地部署截图

[1440 × 900](screenshots/local-1440.png) · [390 × 844](screenshots/local-390.png)

同一台 Windows 主机上四个实际 Agent 的上报数据，公共指标相近。截图仅用于布局及默认 ICMP 读数验收。生产四台 VPS 的截图仍待取得。

## 浏览器复核

Chrome 无头模式，使用内嵌前端的本机 Server。1440 和 390 两种视口的页面滚动宽度分别为 1440 和 390，节点区均无溢出。390 × 844 首屏第 4 行底部约为 821px。Enter 打开后两种宽度均加载四幅图表。每节点有 90 个日期位。

| 检查项 | 实测 |
|---|---|
| 键盘焦点 | 节点按钮具备 2px 实线焦点框，可用 Enter 展开或收起 |
| 触控 | 顶部两个按钮为 68 × 44 和 44 × 44，节点整行可点 |
| 对比度 | 三主题主文字、次文字、警告和危险文字相对页面底色的最小实测比值为 4.57:1 |
| 数字 | 使用等宽字体和 tabular-nums，单位缩至 0.79em |
| 减少动态 | 模拟 reduce 后折叠过渡为 0s |
| 语言与主题 | 两宽度均切换到英文并遍历浅色、深色和狂三 |
