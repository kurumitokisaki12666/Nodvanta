# Nodvanta v1.1.1 · UI 参考站借鉴对照表

> 原则：所有 CSS、Vue 组件与动效均由本项目独立手写（GPL-3.0），**未复制任何参考站代码、字体文件、图片素材或第三方动画库**。

| 参考站 | 借了什么 | 落在哪个组件 / 文件 | 没借什么 |
|---|---|---|---|
| **allo.joshpuckett.me** | 克制的 5 级字号对比（`20px` 站名 / `30px` KPI 大数字 / `15px` 节点名 / `13.5px` 指标 / `11.5px` 低对比辅助字）、宽紧有节奏的间距（大区块 `32px` vs 卡内 `12–16px`）、平底上克制的细线网格刻度质感、利落的指针悬停反馈 | `web/src/styles/tokens.css`、`web/src/styles/base.css`、`web/src/components/PublicStatusView.vue` | 未借定制可变字体 `Allo`、未借超大展示字海报排版与彩色贴纸风格 |
| **komari.19660716.xyz** | 深色壁纸透出 + 半透明毛玻璃卡片（`18px` 模糊 / `1px` 半透明白描边 / 顶部内高光 / 柔和投影）、6 张 KPI 小卡布局、带计数筛选药丸、2×2 语义色指标格、三网 `1.5px` Sparkline 带柔和面积填充与右对齐数值列 | `web/src/styles/tokens.css`、`web/src/styles/base.css`、`web/src/chartData.ts`（`buildCarrierSparkAreaPath`）、`web/src/components/PublicStatusView.vue`、`web/src/App.vue` | 未借其摄影壁纸、未抄主题源码、未移除 Nodvanta 独有的 `v4/v6` 独立切换与 5 分钟滚动丢包口径 |
| **tz.hfdz.cc.cd** | 浅色模式通透白毛玻璃（非深色简单反色，独立凉白环境渐变底 + `rgba(255,255,255,0.78)` 卡片 + 高对比石板灰排版）、离线节点整卡浅红半透明染色 + 内部指标轻微灰度降权 | `web/src/styles/tokens.css`（`:root[data-theme="light"]`）、`web/src/styles/base.css`（`.is-offline-card`） | 未照搬其外部二次元背景图、未全站强制替换连续进度条（保留 `6px` 语义圆角条以保高密度可读性） |
| **uiverse.io/elements** | 按钮与药丸按压手感（`active: scale(0.98)`）、清晰的焦点外环（`focus-visible` 3px 柔光环）、滑杆悬停平滑增粗手感（`scaleY(1.35)`）、表格行 hover 高亮与危险按钮清晰红色层级 | `web/src/styles/base.css` | 未整段复制社区 CSS、未引入花哨霓虹描边与像素复古 3D 开关 |
| **animejs.com** | 精确机械感的 `cubic-bezier(0.22, 1, 0.36, 1)` 缓动曲线（克制不弹跳）、紧促交错入场节奏（卡片 `stagger 40ms`，上限 8 张后同时出现）、`150–320ms` 统一微交互时长、纯 CSS/原生 `requestAnimationFrame` 实现 KPI 数字滚动 | `web/src/styles/base.css`（`@keyframes card-enter`、`@keyframes dot-breathe`）、`web/src/components/AnimatedNumber.vue` | 未引入 `anime.js` 重型运行时依赖、未加持续无限循环的背景大动画抢手机 CPU（全部尊重 `prefers-reduced-motion`） |
