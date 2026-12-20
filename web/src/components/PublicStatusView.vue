<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { Lang } from '../i18n'
import MetricChart from './MetricChart.vue'

type PublicTraffic = {
  rx_bytes: number
  tx_bytes: number
  total_bytes: number
  quota_bytes: number | null
  reset_day: number | null
}

type PublicSanwangCarrier = {
  avg_ms: number | null
  loss_percent: number
}

type PublicSanwang = {
  ct: PublicSanwangCarrier | null
  cu: PublicSanwangCarrier | null
  cm: PublicSanwangCarrier | null
  mode?: string
  available?: boolean
}

type PublicThresholds = {
  disk_warn_percent: number
  disk_danger_percent: number
  latency_warn_ms: number
  latency_danger_ms: number
  loss_warn_percent: number
  loss_danger_percent: number
}

type SanwangPoint = {
  ts: number
  avg_ms: number | null
  loss_percent: number
}

type SanwangSeries = {
  node_id: string
  range: string
  bucket_seconds: number
  ct: SanwangPoint[]
  cu: SanwangPoint[]
  cm: SanwangPoint[]
}

type SparkPoint = {
  ts: number
  cpu_percent: number
  mem_percent: number
  net_rx_bps: number
  net_tx_bps: number
}

type PublicNode = {
  id: string
  name: string
  group_name: string
  region: string
  status: string
  last_seen: string | null
  last_seen_seconds_ago: number | null
  cpu_percent: number | null
  mem_percent: number | null
  disk_percent: number | null
  mem_used_bytes: number | null
  mem_total_bytes: number | null
  disk_used_bytes: number | null
  disk_total_bytes: number | null
  load_avg: [number, number, number] | null
  uptime_seconds: number | null
  network_rx_bps: number | null
  network_tx_bps: number | null
  monthly_traffic: PublicTraffic | null
  expires_on: string | null
  days_until_expiry: number | null
  provider: string | null
  os_name: string | null
  arch: string | null
  sanwang: PublicSanwang | null
  sparkline: SparkPoint[]
}

type PublicCheck = {
  id: number
  name: string
  kind: string
  status: string
  latency_ms: number | null
  ssl_days_left: number | null
  uptime_percent: number
  history_bars: { ts: number; ok: boolean; latency_ms: number }[]
}

type PublicStatus = {
  enabled: boolean
  generated_at: string
  thresholds?: PublicThresholds
  summary: {
    total_nodes: number
    online_nodes: number
    avg_cpu_percent: number | null
    avg_mem_percent: number | null
    total_monthly_traffic_bytes: number
    total_rx_bps: number
    total_tx_bps: number
  }
  nodes: PublicNode[]
  checks: PublicCheck[]
  incidents: {
    id: number
    title: string
    body: string
    severity: string
    status: string
    created_at: string
    resolved_at: string | null
  }[]
}

const props = defineProps<{
  lang: Lang
  theme: string
}>()

const emit = defineEmits<{
  (e: 'toggleLang'): void
  (e: 'toggleTheme'): void
}>()

const data = ref<PublicStatus | null>(null)
const error = ref('')
const loading = ref(true)
const expandedIds = ref<Set<string>>(new Set())
const sanwangHistory = ref<Record<string, SanwangSeries>>({})

const thresholds = computed<PublicThresholds>(() => ({
  disk_warn_percent: data.value?.thresholds?.disk_warn_percent ?? 80,
  disk_danger_percent: data.value?.thresholds?.disk_danger_percent ?? 90,
  latency_warn_ms: data.value?.thresholds?.latency_warn_ms ?? 100,
  latency_danger_ms: data.value?.thresholds?.latency_danger_ms ?? 200,
  loss_warn_percent: data.value?.thresholds?.loss_warn_percent ?? 0,
  loss_danger_percent: data.value?.thresholds?.loss_danger_percent ?? 10,
}))

// Track data transitions for purposeful motion without flicker
const prevStatusMap = new Map<string, string>()
const prevCpuMap = new Map<string, string>()
const statusChangedIds = ref<Set<string>>(new Set())
const cpuChangedIds = ref<Set<string>>(new Set())

const isZh = computed(() => props.lang === 'zh')

const themeLabel = computed(() => {
  if (props.theme === 'kurumi') return isZh.value ? '狂三' : 'Kurumi'
  if (props.theme === 'light') return isZh.value ? '浅色' : 'Light'
  return isZh.value ? '深色' : 'Dark'
})

function anomalyRank(n: PublicNode): number {
  const th = thresholds.value
  if (n.status === 'offline') return 0
  if (
    (n.disk_percent != null && n.disk_percent >= th.disk_warn_percent) ||
    (n.days_until_expiry != null && n.days_until_expiry < 7)
  ) {
    return 1
  }
  if (n.status === 'suspected') return 2
  return 3
}

function anomalyClass(n: PublicNode): string {
  const th = thresholds.value
  if (
    n.status === 'offline' ||
    (n.disk_percent != null && n.disk_percent >= th.disk_danger_percent) ||
    (n.days_until_expiry != null && n.days_until_expiry < 7)
  ) {
    return 'is-anomaly-danger'
  }
  if (n.status === 'suspected' || (n.disk_percent != null && n.disk_percent >= th.disk_warn_percent)) {
    return 'is-anomaly-warn'
  }
  return ''
}

const sortedNodes = computed(() => {
  if (!data.value) return []
  return [...data.value.nodes].sort((a, b) => {
    const diff = anomalyRank(a) - anomalyRank(b)
    if (diff !== 0) return diff
    return a.name.localeCompare(b.name)
  })
})

async function loadNodeSanwang(id: string) {
  try {
    const r = await fetch(`/api/v1/public/nodes/${encodeURIComponent(id)}/sanwang?range=24h`)
    if (r.ok) {
      sanwangHistory.value = { ...sanwangHistory.value, [id]: (await r.json()) as SanwangSeries }
    }
  } catch {
    // ignore optional chart fetch failure
  }
}

function toggleExpand(id: string) {
  const next = new Set(expandedIds.value)
  if (next.has(id)) {
    next.delete(id)
  } else {
    next.add(id)
    if (!sanwangHistory.value[id]) {
      void loadNodeSanwang(id)
    }
  }
  expandedIds.value = next
}

function latencyClass(ms: number | null | undefined): string {
  if (ms == null) return 'sw-danger'
  if (ms > thresholds.value.latency_danger_ms) return 'sw-danger'
  if (ms >= thresholds.value.latency_warn_ms) return 'sw-warn'
  return 'sw-ok'
}

function lossClass(loss: number | null | undefined): string {
  if (loss == null) return ''
  if (loss > thresholds.value.loss_danger_percent) return 'sw-danger'
  if (loss > thresholds.value.loss_warn_percent) return 'sw-warn'
  return 'sw-muted'
}

function fmtLatency(ms: number | null | undefined): string {
  if (ms == null || !Number.isFinite(ms)) return '—'
  return `${Math.round(ms)}ms`
}

function fmtLoss(loss: number | null | undefined): string {
  if (loss == null || !Number.isFinite(loss)) return '—'
  return `${Number.isInteger(loss) ? loss : loss.toFixed(0)}%`
}

function hasAnySanwang(sw: PublicSanwang | null | undefined): boolean {
  return Boolean(sw && (sw.available === false || sw.ct || sw.cu || sw.cm))
}

const activeSanwangMode = computed(() => {
  const first = data.value?.nodes.find(n => n.sanwang?.mode)?.sanwang?.mode
  return (first || 'icmp').toUpperCase()
})

function buildSanwangChart(series: SanwangSeries | undefined) {
  if (!series) return { timestamps: [] as number[], latencySeries: [], lossSeries: [] }
  const tsSet = new Set<number>()
  for (const p of [...series.ct, ...series.cu, ...series.cm]) tsSet.add(p.ts)
  const timestamps = Array.from(tsSet).sort((a, b) => a - b)
  const pickVal = (arr: SanwangPoint[], key: 'avg_ms' | 'loss_percent') => {
    const map = new Map<number, number>()
    for (const p of arr) {
      const v = key === 'avg_ms' ? (p.avg_ms ?? 0) : p.loss_percent
      map.set(p.ts, v)
    }
    return timestamps.map(t => map.get(t) ?? 0)
  }
  return {
    timestamps,
    latencySeries: [
      { label: isZh.value ? '电信 (ms)' : 'CT (ms)', color: '#22c55e', values: pickVal(series.ct, 'avg_ms') },
      { label: isZh.value ? '联通 (ms)' : 'CU (ms)', color: '#60a5fa', values: pickVal(series.cu, 'avg_ms') },
      { label: isZh.value ? '移动 (ms)' : 'CM (ms)', color: '#f59e0b', values: pickVal(series.cm, 'avg_ms') },
    ],
    lossSeries: [
      { label: isZh.value ? '电信丢包 (%)' : 'CT Loss (%)', color: '#22c55e', values: pickVal(series.ct, 'loss_percent') },
      { label: isZh.value ? '联通丢包 (%)' : 'CU Loss (%)', color: '#60a5fa', values: pickVal(series.cu, 'loss_percent') },
      { label: isZh.value ? '移动丢包 (%)' : 'CM Loss (%)', color: '#f59e0b', values: pickVal(series.cm, 'loss_percent') },
    ],
  }
}

const fmtMsVal = (v: number) => `${Math.round(v)} ms`
const fmtPctVal = (v: number) => `${v.toFixed(0)}%`

function fmtBytes(n: number | null | undefined, compact = false): string {
  if (n == null || !Number.isFinite(n)) return '—'
  if (n === 0) return compact ? '0B' : '0 B'
  const units = compact ? ['B', 'K', 'M', 'G', 'T'] : ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.min(Math.floor(Math.log(n) / Math.log(1024)), 4)
  return `${(n / 1024 ** i).toFixed(i ? 1 : 0)}${compact ? '' : ' '}${units[i]}`
}

function fmtRate(bps: number | null | undefined, compact = false): string {
  if (bps == null) return '—'
  return `${fmtBytes(bps, compact)}/s`
}

function fmtUptime(sec: number | null | undefined, compact = false): string {
  if (sec == null) return '—'
  const d = Math.floor(sec / 86400)
  const h = Math.floor((sec % 86400) / 3600)
  const m = Math.floor((sec % 3600) / 60)
  if (isZh.value) {
    if (d > 0) return compact ? `${d}天` : `${d}天 ${h}时`
    if (h > 0) return `${h}时 ${m}分`
    return `${m}分`
  }
  if (d > 0) return compact ? `${d}d` : `${d}d ${h}h`
  if (h > 0) return `${h}h ${m}m`
  return `${m}m`
}

function fmtLoad(la: [number, number, number] | null): string {
  if (!la) return '—'
  return la[0].toFixed(2)
}

function fmtExpiry(days: number | null, compact = false): string {
  if (days == null) return '—'
  if (days < 0) return isZh.value ? '已到期' : 'Expired'
  if (isZh.value) return compact ? `剩${days}天` : `${days} 天`
  return `${days}d`
}

function statusDotClass(status: string): string {
  if (status === 'online' || status === 'up' || status === 'resolved') return 'is-online'
  if (status === 'suspected') return 'is-suspected'
  return 'is-offline'
}

function statusText(status: string): string {
  if (isZh.value) {
    if (status === 'online') return '在线'
    if (status === 'suspected') return '疑似离线'
    if (status === 'offline') return '离线'
    if (status === 'pending') return '待上报'
    if (status === 'up') return '正常'
    if (status === 'down') return '异常'
    if (status === 'resolved') return '已恢复'
    return status
  }
  return status.charAt(0).toUpperCase() + status.slice(1)
}

function barLevel(pct: number | null | undefined, isCpu = false, warnAt = 80, dangerAt = 90): string {
  if (pct == null) return isCpu ? 'is-cpu' : ''
  if (pct >= dangerAt) return 'danger'
  if (pct >= warnAt) return 'warn'
  return isCpu ? 'is-cpu' : ''
}

function trafficPct(t: PublicTraffic | null): number | null {
  if (!t || !t.quota_bytes || t.quota_bytes <= 0) return null
  return Math.min(100, (t.total_bytes / t.quota_bytes) * 100)
}

function sparkPath(points: SparkPoint[], pick: (p: SparkPoint) => number, w: number, h: number): string {
  if (points.length < 2) return ''
  return points
    .map((p, i) => {
      const x = (i / (points.length - 1)) * w
      const v = Math.max(0, Math.min(100, pick(p)))
      const y = h - 2 - (v / 100) * (h - 4)
      return `${x.toFixed(1)},${y.toFixed(1)}`
    })
    .join(' ')
}

async function load() {
  error.value = ''
  try {
    const r = await fetch('/api/v1/public/status')
    if (r.status === 404) {
      error.value = isZh.value ? '管理员未开启公开状态页。' : 'Public status page is disabled by the administrator.'
      return
    }
    if (!r.ok) throw new Error(`HTTP ${r.status}`)
    const next = (await r.json()) as PublicStatus

    const nextStatusChanged = new Set<string>()
    const nextCpuChanged = new Set<string>()
    for (const n of next.nodes) {
      const prevS = prevStatusMap.get(n.id)
      if (prevS && prevS !== n.status) nextStatusChanged.add(n.id)
      prevStatusMap.set(n.id, n.status)

      const curCpu = n.cpu_percent != null ? n.cpu_percent.toFixed(1) : ''
      const prevC = prevCpuMap.get(n.id)
      if (prevC !== undefined && prevC !== curCpu) nextCpuChanged.add(n.id)
      prevCpuMap.set(n.id, curCpu)
    }

    data.value = next
    statusChangedIds.value = nextStatusChanged
    cpuChangedIds.value = nextCpuChanged
    if (nextStatusChanged.size || nextCpuChanged.size) {
      window.setTimeout(() => {
        statusChangedIds.value = new Set()
        cpuChangedIds.value = new Set()
      }, 450)
    }
  } catch (e) {
    error.value = e instanceof Error ? e.message : isZh.value ? '状态数据加载失败' : 'Unable to load status page'
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  void load()
  window.setInterval(() => {
    void load()
  }, 30_000)
})
</script>

<template>
  <main class="status-shell">
    <header class="status-topbar">
      <div class="status-brand">
        <div class="brand-mark">N</div>
        <div>
          <div class="status-brand-title">
            Nodvanta {{ isZh ? '节点状态' : 'Status' }}
            <svg
              v-if="theme === 'kurumi'"
              viewBox="0 0 16 16"
              class="kurumi-clock"
              aria-hidden="true"
            >
              <circle cx="8" cy="8" r="6.8" fill="none" stroke="currentColor" stroke-width="1" opacity="0.65" />
              <line x1="8" y1="1.6" x2="8" y2="3" stroke="currentColor" stroke-width="1" />
              <line x1="8" y1="13" x2="8" y2="14.4" stroke="currentColor" stroke-width="1" />
              <line x1="1.6" y1="8" x2="3" y2="8" stroke="currentColor" stroke-width="1" />
              <line x1="13" y1="8" x2="14.4" y2="8" stroke="currentColor" stroke-width="1" />
              <line x1="8" y1="8" x2="8" y2="3.6" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" class="kurumi-clock-hand" />
            </svg>
          </div>
          <div class="status-brand-sub">
            {{ data ? (isZh ? `更新 ${new Date(data.generated_at).toLocaleTimeString()}` : `Updated ${new Date(data.generated_at).toLocaleTimeString()}`) : 'STATUS' }}
          </div>
        </div>
      </div>

      <div class="status-controls">
        <button type="button" class="nav-pill" @click="emit('toggleTheme')">{{ themeLabel }}</button>
        <button type="button" class="nav-pill" @click="emit('toggleLang')">{{ isZh ? 'EN' : '中文' }}</button>
        <button type="button" class="refresh" @click="load">↻ {{ isZh ? '刷新' : 'Refresh' }}</button>
        <a class="nav-pill" href="/">{{ isZh ? '后台' : 'Admin' }}</a>
      </div>
    </header>

    <p v-if="error" class="notice">{{ error }}</p>
    <div v-else-if="loading && !data" class="empty">{{ isZh ? '正在加载节点状态…' : 'Loading status…' }}</div>

    <template v-else-if="data">
      <!-- Single-Line Summary Bar -->
      <section class="status-summary-bar" aria-label="overview">
        <span>
          {{ isZh ? '在线' : 'Online' }}
          <strong :class="data.summary.online_nodes === data.summary.total_nodes ? 'green' : 'warn-text'">
            {{ data.summary.online_nodes }}/{{ data.summary.total_nodes }}
          </strong>
        </span>
        <span class="status-summary-dot">·</span>
        <span>
          {{ isZh ? '平均 CPU' : 'Avg CPU' }}
          <strong>{{ data.summary.avg_cpu_percent != null ? `${data.summary.avg_cpu_percent.toFixed(1)}%` : '—' }}</strong>
        </span>
        <span class="status-summary-dot">·</span>
        <span>
          {{ isZh ? '平均内存' : 'Avg RAM' }}
          <strong>{{ data.summary.avg_mem_percent != null ? `${data.summary.avg_mem_percent.toFixed(1)}%` : '—' }}</strong>
        </span>
        <span class="status-summary-dot">·</span>
        <span>
          {{ isZh ? '总速率' : 'Rate' }}
          <strong>↓ {{ fmtRate(data.summary.total_rx_bps) }} ↑ {{ fmtRate(data.summary.total_tx_bps) }}</strong>
        </span>
        <span class="status-summary-dot">·</span>
        <span>
          {{ isZh ? '本月流量' : 'Traffic' }}
          <strong>{{ fmtBytes(data.summary.total_monthly_traffic_bytes) }}</strong>
        </span>
        <span class="status-summary-dot">·</span>
        <span class="sw-dir-hint">
          {{
            isZh
              ? `三网探测：机器 → 国内 (${activeSanwangMode} · 沪电信/渝联通/沪移动)`
              : `Carrier probe: Node → CN (${activeSanwangMode} · SH-CT/CQ-CU/SH-CM)`
          }}
        </span>
      </section>

      <!-- Incidents (shown only when non-empty) -->
      <section v-if="data.incidents.length" class="panel panel-body">
        <div class="eyebrow">{{ isZh ? '维护与故障公告' : 'ANNOUNCEMENTS' }}</div>
        <div v-for="inc in data.incidents" :key="inc.id" class="incident-card">
          <div class="incident-head">
            <strong>{{ inc.title }}</strong>
            <span class="status" :class="statusDotClass(inc.status)"><i></i>{{ statusText(inc.status) }}</span>
          </div>
          <p class="hint">{{ inc.body }}</p>
        </div>
      </section>

      <div v-if="!sortedNodes.length" class="panel empty">
        <strong>{{ isZh ? '暂未公开任何节点' : 'No public nodes configured' }}</strong>
      </div>

      <template v-else>
        <!-- DESKTOP: High-Density Single-Row List -->
        <section class="status-list-panel">
          <div class="status-list-head">
            <div>{{ isZh ? '节点' : 'Node' }}</div>
            <div>CPU</div>
            <div>{{ isZh ? '内存' : 'Memory' }}</div>
            <div>{{ isZh ? '磁盘' : 'Disk' }}</div>
            <div>{{ isZh ? '实时速率' : 'Network' }}</div>
            <div>{{ isZh ? '负载' : 'Load' }}</div>
            <div>{{ isZh ? '在线时长' : 'Uptime' }}</div>
            <div>{{ isZh ? '到期' : 'Expiry' }}</div>
            <div>{{ isZh ? '1h 趋势' : '1h' }}</div>
          </div>

          <div
            v-for="(n, idx) in sortedNodes"
            :key="n.id"
            class="status-row"
            :class="anomalyClass(n)"
            :style="{ '--i': idx }"
          >
            <div class="status-row-main" @click="toggleExpand(n.id)">
              <div class="row-node">
                <span
                  class="status-dot"
                  :class="[statusDotClass(n.status), { 'status-changed': statusChangedIds.has(n.id) }]"
                  :title="statusText(n.status)"
                ></span>
                <div class="row-node-text">
                  <div class="row-node-name">
                    <span>{{ n.name }}</span>
                    <span v-if="n.region" class="row-region">{{ n.region }}</span>
                  </div>
                  <div class="row-node-meta">
                    <template v-if="n.provider">{{ n.provider }}</template>
                    <template v-if="n.provider && n.os_name"> · </template>
                    <template v-if="n.os_name">{{ n.os_name }}</template>
                    <template v-if="!n.provider && !n.os_name">{{ statusText(n.status) }}</template>
                  </div>
                  <div v-if="hasAnySanwang(n.sanwang)" class="row-sanwang" :title="isZh ? '探测方向：机器 → 国内（沪电信/渝联通/沪移动）' : 'Direction: Node → CN (SH-CT/CQ-CU/SH-CM)'">
                    <template v-if="n.sanwang?.available === false">
                      <span class="sw-muted">{{ isZh ? '电信 — · 联通 — · 移动 —' : 'CT — · CU — · CM —' }}</span>
                    </template>
                    <template v-else>
                      <span v-if="n.sanwang?.ct">
                        {{ isZh ? '电信' : 'CT' }}
                        <b :class="latencyClass(n.sanwang.ct.avg_ms)">{{ fmtLatency(n.sanwang.ct.avg_ms) }}</b>/<b :class="lossClass(n.sanwang.ct.loss_percent)">{{ fmtLoss(n.sanwang.ct.loss_percent) }}</b>
                      </span>
                      <span v-if="n.sanwang?.ct && n.sanwang?.cu" class="sw-sep">·</span>
                      <span v-if="n.sanwang?.cu">
                        {{ isZh ? '联通' : 'CU' }}
                        <b :class="latencyClass(n.sanwang.cu.avg_ms)">{{ fmtLatency(n.sanwang.cu.avg_ms) }}</b>/<b :class="lossClass(n.sanwang.cu.loss_percent)">{{ fmtLoss(n.sanwang.cu.loss_percent) }}</b>
                      </span>
                      <span v-if="(n.sanwang?.ct || n.sanwang?.cu) && n.sanwang?.cm" class="sw-sep">·</span>
                      <span v-if="n.sanwang?.cm">
                        {{ isZh ? '移动' : 'CM' }}
                        <b :class="latencyClass(n.sanwang.cm.avg_ms)">{{ fmtLatency(n.sanwang.cm.avg_ms) }}</b>/<b :class="lossClass(n.sanwang.cm.loss_percent)">{{ fmtLoss(n.sanwang.cm.loss_percent) }}</b>
                      </span>
                    </template>
                  </div>
                </div>
              </div>

              <div class="row-metric">
                <div class="row-metric-top">
                  <span class="row-metric-primary" :class="{ 'num-changed': cpuChangedIds.has(n.id) }">
                    {{ n.cpu_percent != null ? `${n.cpu_percent.toFixed(1)}%` : '—' }}
                  </span>
                </div>
                <div class="bar-track">
                  <div class="bar-fill" :class="barLevel(n.cpu_percent, true)" :style="{ width: `${Math.min(100, n.cpu_percent ?? 0)}%` }"></div>
                </div>
              </div>

              <div class="row-metric">
                <div class="row-metric-top">
                  <span class="row-metric-primary">{{ n.mem_percent != null ? `${n.mem_percent.toFixed(0)}%` : '—' }}</span>
                  <span class="row-metric-sub">
                    {{ n.mem_total_bytes ? `${fmtBytes(n.mem_used_bytes, true)}/${fmtBytes(n.mem_total_bytes, true)}` : '—' }}
                  </span>
                </div>
                <div class="bar-track">
                  <div class="bar-fill" :class="barLevel(n.mem_percent)" :style="{ width: `${Math.min(100, n.mem_percent ?? 0)}%` }"></div>
                </div>
              </div>

              <div class="row-metric">
                <div class="row-metric-top">
                  <span class="row-metric-primary">{{ n.disk_percent != null ? `${n.disk_percent.toFixed(0)}%` : '—' }}</span>
                  <span class="row-metric-sub">
                    {{ n.disk_total_bytes ? `${fmtBytes(n.disk_used_bytes, true)}/${fmtBytes(n.disk_total_bytes, true)}` : '—' }}
                  </span>
                </div>
                <div class="bar-track">
                  <div class="bar-fill" :class="barLevel(n.disk_percent, false, thresholds.disk_warn_percent, thresholds.disk_danger_percent)" :style="{ width: `${Math.min(100, n.disk_percent ?? 0)}%` }"></div>
                </div>
              </div>

              <div class="row-rate">
                <span :class="{ 'row-rate-active': (n.network_rx_bps ?? 0) > 1_000_000 }">↓ {{ fmtRate(n.network_rx_bps, true) }}</span>
                <span :class="{ 'row-rate-active': (n.network_tx_bps ?? 0) > 1_000_000 }">↑ {{ fmtRate(n.network_tx_bps, true) }}</span>
              </div>

              <div class="row-mono">{{ fmtLoad(n.load_avg) }}</div>
              <div class="row-mono">{{ fmtUptime(n.uptime_seconds) }}</div>
              <div class="row-mono" :class="n.days_until_expiry != null && n.days_until_expiry < 7 ? 'red' : ''">
                {{ fmtExpiry(n.days_until_expiry) }}
              </div>

              <div>
                <svg v-if="n.sparkline.length >= 2" viewBox="0 0 80 24" preserveAspectRatio="none" class="row-spark">
                  <polyline :points="sparkPath(n.sparkline, p => p.cpu_percent, 80, 24)" fill="none" stroke="var(--accent)" stroke-width="1.5" />
                  <polyline :points="sparkPath(n.sparkline, p => p.mem_percent, 80, 24)" fill="none" stroke="var(--spark-secondary)" stroke-width="1.1" stroke-dasharray="2 2" />
                </svg>
                <span v-else class="row-mono">—</span>
              </div>
            </div>

            <!-- Inline Detail Drawer -->
            <div v-if="expandedIds.has(n.id)" class="row-drawer">
              <div class="row-drawer-top">
                <div v-if="n.monthly_traffic" class="drawer-traffic">
                  <div>
                    {{ isZh ? '本月已用' : 'Monthly Traffic' }}:
                    <strong class="num">{{ fmtBytes(n.monthly_traffic.total_bytes) }}</strong>
                    <template v-if="n.monthly_traffic.quota_bytes">
                      / {{ isZh ? '配额' : 'Quota' }} {{ fmtBytes(n.monthly_traffic.quota_bytes) }}
                      ({{ trafficPct(n.monthly_traffic)?.toFixed(0) }}%)
                    </template>
                    <template v-if="n.monthly_traffic.reset_day"> · {{ isZh ? `每月${n.monthly_traffic.reset_day}日重置` : `resets day ${n.monthly_traffic.reset_day}` }}</template>
                  </div>
                  <div v-if="trafficPct(n.monthly_traffic) != null" class="bar-track">
                    <div class="bar-fill" :class="barLevel(trafficPct(n.monthly_traffic), false, 80, 95)" :style="{ width: `${trafficPct(n.monthly_traffic) ?? 0}%` }"></div>
                  </div>
                </div>
                <div class="drawer-meta">
                  <span>{{ isZh ? '状态' : 'Status' }}: {{ statusText(n.status) }}</span>
                  <span v-if="n.load_avg">{{ isZh ? '完整负载' : 'Load' }}: {{ n.load_avg.map(v => v.toFixed(2)).join(' / ') }}</span>
                  <span v-if="n.arch">{{ isZh ? '架构' : 'Arch' }}: {{ n.arch }}</span>
                  <span v-if="n.expires_on">{{ isZh ? '到期日' : 'Expires' }}: {{ n.expires_on }}</span>
                </div>
              </div>
              <div v-if="sanwangHistory[n.id] && buildSanwangChart(sanwangHistory[n.id]).timestamps.length" class="drawer-sanwang-charts">
                <MetricChart
                  :title="isZh ? '三网 24h 延迟（机器 → 国内）' : '3-Carrier 24h Latency (Node → CN)'"
                  :timestamps="buildSanwangChart(sanwangHistory[n.id]).timestamps"
                  :series="buildSanwangChart(sanwangHistory[n.id]).latencySeries"
                  :format-value="fmtMsVal"
                />
                <MetricChart
                  :title="isZh ? '三网 24h 丢包率（机器 → 国内）' : '3-Carrier 24h Loss (Node → CN)'"
                  :timestamps="buildSanwangChart(sanwangHistory[n.id]).timestamps"
                  :series="buildSanwangChart(sanwangHistory[n.id]).lossSeries"
                  :fixed-max="100"
                  :format-value="fmtPctVal"
                />
              </div>
            </div>
          </div>
        </section>

        <!-- MOBILE: Compact Flat Cards (>= 2 visible on first screen, no nested sub-boxes) -->
        <section class="mobile-node-list">
          <article
            v-for="(n, idx) in sortedNodes"
            :key="n.id"
            class="m-card"
            :class="anomalyClass(n)"
            :style="{ '--i': idx }"
          >
            <div class="m-card-head" @click="toggleExpand(n.id)">
              <div class="m-card-title">
                <span class="status-dot" :class="[statusDotClass(n.status), { 'status-changed': statusChangedIds.has(n.id) }]"></span>
                <span class="m-card-name">{{ n.name }}</span>
                <span v-if="n.region" class="row-region">{{ n.region }}</span>
              </div>
              <div class="m-card-right">
                <span v-if="n.days_until_expiry != null && n.days_until_expiry < 7" class="red">{{ fmtExpiry(n.days_until_expiry, true) }}</span>
                <span>{{ expandedIds.has(n.id) ? '▴' : '▾' }}</span>
              </div>
            </div>

            <div class="m-bars">
              <div class="m-bar-line">
                <span class="m-bar-label">CPU</span>
                <div class="bar-track">
                  <div class="bar-fill" :class="barLevel(n.cpu_percent, true)" :style="{ width: `${Math.min(100, n.cpu_percent ?? 0)}%` }"></div>
                </div>
                <span class="m-bar-val">{{ n.cpu_percent != null ? `${n.cpu_percent.toFixed(1)}%` : '—' }}</span>
              </div>
              <div class="m-bar-line">
                <span class="m-bar-label">{{ isZh ? '内存' : 'RAM' }}</span>
                <div class="bar-track">
                  <div class="bar-fill" :class="barLevel(n.mem_percent)" :style="{ width: `${Math.min(100, n.mem_percent ?? 0)}%` }"></div>
                </div>
                <span class="m-bar-val">
                  {{ n.mem_total_bytes ? `${fmtBytes(n.mem_used_bytes, true)}/${fmtBytes(n.mem_total_bytes, true)}` : '—' }}
                </span>
              </div>
              <div class="m-bar-line">
                <span class="m-bar-label">{{ isZh ? '磁盘' : 'Disk' }}</span>
                <div class="bar-track">
                  <div class="bar-fill" :class="barLevel(n.disk_percent, false, thresholds.disk_warn_percent, thresholds.disk_danger_percent)" :style="{ width: `${Math.min(100, n.disk_percent ?? 0)}%` }"></div>
                </div>
                <span class="m-bar-val">
                  {{ n.disk_total_bytes ? `${fmtBytes(n.disk_used_bytes, true)}/${fmtBytes(n.disk_total_bytes, true)}` : '—' }}
                </span>
              </div>
            </div>

            <div class="m-meta-line">
              <span>{{ isZh ? '负载' : 'Load' }} {{ fmtLoad(n.load_avg) }}</span>
              <span>·</span>
              <span>↓{{ fmtRate(n.network_rx_bps, true) }} ↑{{ fmtRate(n.network_tx_bps, true) }}</span>
              <span>·</span>
              <span>{{ fmtUptime(n.uptime_seconds, true) }}</span>
              <template v-if="n.days_until_expiry != null">
                <span>·</span>
                <span :class="n.days_until_expiry < 7 ? 'red' : ''">{{ fmtExpiry(n.days_until_expiry, true) }}</span>
              </template>
            </div>

            <div v-if="hasAnySanwang(n.sanwang)" class="m-sanwang-line">
              <template v-if="n.sanwang?.available === false">
                <span class="sw-muted">{{ isZh ? '电信 — · 联通 — · 移动 —' : 'CT — · CU — · CM —' }}</span>
              </template>
              <template v-else>
                <span v-if="n.sanwang?.ct">
                  {{ isZh ? '电信' : 'CT' }} <b :class="latencyClass(n.sanwang.ct.avg_ms)">{{ fmtLatency(n.sanwang.ct.avg_ms) }}</b>/<b :class="lossClass(n.sanwang.ct.loss_percent)">{{ fmtLoss(n.sanwang.ct.loss_percent) }}</b>
                </span>
                <span v-if="n.sanwang?.ct && n.sanwang?.cu" class="sw-sep">·</span>
                <span v-if="n.sanwang?.cu">
                  {{ isZh ? '联通' : 'CU' }} <b :class="latencyClass(n.sanwang.cu.avg_ms)">{{ fmtLatency(n.sanwang.cu.avg_ms) }}</b>/<b :class="lossClass(n.sanwang.cu.loss_percent)">{{ fmtLoss(n.sanwang.cu.loss_percent) }}</b>
                </span>
                <span v-if="(n.sanwang?.ct || n.sanwang?.cu) && n.sanwang?.cm" class="sw-sep">·</span>
                <span v-if="n.sanwang?.cm">
                  {{ isZh ? '移动' : 'CM' }} <b :class="latencyClass(n.sanwang.cm.avg_ms)">{{ fmtLatency(n.sanwang.cm.avg_ms) }}</b>/<b :class="lossClass(n.sanwang.cm.loss_percent)">{{ fmtLoss(n.sanwang.cm.loss_percent) }}</b>
                </span>
              </template>
            </div>

            <!-- Tap-to-expand secondary details -->
            <div v-if="expandedIds.has(n.id)" class="m-drawer">
              <div v-if="n.provider || n.os_name">
                {{ [n.provider, n.os_name, n.arch].filter(Boolean).join(' · ') }}
              </div>
              <div v-if="n.monthly_traffic">
                {{ isZh ? '本月已用' : 'Traffic' }}: {{ fmtBytes(n.monthly_traffic.total_bytes) }}
                <template v-if="n.monthly_traffic.quota_bytes"> / {{ fmtBytes(n.monthly_traffic.quota_bytes) }} ({{ trafficPct(n.monthly_traffic)?.toFixed(0) }}%)</template>
                <div v-if="trafficPct(n.monthly_traffic) != null" class="bar-track" style="margin-top: 4px">
                  <div class="bar-fill" :class="barLevel(trafficPct(n.monthly_traffic), false, 80, 95)" :style="{ width: `${trafficPct(n.monthly_traffic) ?? 0}%` }"></div>
                </div>
              </div>
              <svg v-if="n.sparkline.length >= 2" viewBox="0 0 260 36" preserveAspectRatio="none" class="m-spark">
                <polyline :points="sparkPath(n.sparkline, p => p.cpu_percent, 260, 36)" fill="none" stroke="var(--accent)" stroke-width="1.6" />
                <polyline :points="sparkPath(n.sparkline, p => p.mem_percent, 260, 36)" fill="none" stroke="var(--spark-secondary)" stroke-width="1.2" stroke-dasharray="3 2" />
              </svg>
              <MetricChart
                v-if="sanwangHistory[n.id] && buildSanwangChart(sanwangHistory[n.id]).timestamps.length"
                :title="isZh ? '三网 24h 延迟（机器 → 国内）' : '3-Carrier 24h Latency (Node → CN)'"
                :timestamps="buildSanwangChart(sanwangHistory[n.id]).timestamps"
                :series="buildSanwangChart(sanwangHistory[n.id]).latencySeries"
                :format-value="fmtMsVal"
              />
            </div>
          </article>
        </section>
      </template>

      <!-- Service Checks (completely hidden when empty; single-row style when non-empty) -->
      <template v-if="data.checks.length">
        <div class="status-section-title">
          <span>{{ isZh ? '服务可用性' : 'Service Availability' }}</span>
          <span>{{ data.checks.length }}</span>
        </div>
        <section class="check-list">
          <div v-for="c in data.checks" :key="c.id" class="check-row">
            <div class="check-row-top">
              <div>
                <strong>{{ c.name }}</strong>
                <span class="row-region" style="margin-left: 6px">{{ c.kind.toUpperCase() }}</span>
              </div>
              <span class="status" :class="statusDotClass(c.status)"><i></i>{{ statusText(c.status) }}</span>
            </div>
            <div class="check-bars">
              <div
                v-for="(bar, idx) in c.history_bars"
                :key="idx"
                class="check-bar-seg"
                :class="bar.ok ? 'ok' : 'fail'"
                :title="`${new Date(bar.ts * 1000).toLocaleTimeString()} · ${bar.ok ? 'OK' : 'FAIL'} · ${bar.latency_ms}ms`"
              ></div>
              <div v-for="pad in Math.max(0, 30 - c.history_bars.length)" :key="`p-${pad}`" class="check-bar-seg"></div>
            </div>
            <div class="check-row-foot">
              <span>{{ isZh ? '可用率' : 'Uptime' }} {{ c.uptime_percent.toFixed(2) }}%</span>
              <span>
                {{ c.latency_ms != null ? `${c.latency_ms} ms` : '—' }}
                <template v-if="c.ssl_days_left != null"> · SSL {{ c.ssl_days_left }}{{ isZh ? '天' : 'd' }}</template>
              </span>
            </div>
          </div>
        </section>
      </template>

      <footer class="footer">
        <span>Nodvanta v0.8.1</span>
        <span>{{ isZh ? '克制监控 · 实时数据' : 'Restrained monitoring' }}</span>
      </footer>
    </template>
  </main>
</template>
