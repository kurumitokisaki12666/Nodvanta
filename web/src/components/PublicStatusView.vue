<script setup lang="ts">
import RegionMap from './RegionMap.vue'
import { computed, h, nextTick, onUnmounted, onMounted, ref } from 'vue'
import {
  formatDuration,
  formatError,
  formatExpiry,
  translate,
  translateCityName,
  translateStatus,
  translateThemeName,
  type Lang,
  type MessageKey,
} from '../i18n'
import { fmtMoney, formatCurrencyMap } from '../valuation'
import {
  getNodeSanwangVer,
  setAllNodesSanwangVer,
  setNodeSanwangVer,
  type SanwangIpVer,
} from '../sanwangPref'
import MetricChart from './MetricChart.vue'
import NodeDrawer from './NodeDrawer.vue'
import { appearanceConfig } from '../appearance'
import { alignSanwangSeries, buildCarrierSparkAreaPath, buildCarrierSparkPath } from '../chartData'
import AnimatedNumber from './AnimatedNumber.vue'
import { formatRegionDisplay } from '../presets'

function fmtRegion(raw: string | null | undefined, compact = true): string {
  return formatRegionDisplay(raw, compact)
}

type PublicTraffic = {
  rx_bytes: number
  tx_bytes: number
  total_bytes: number
  quota_bytes: number | null
  reset_day: number | null
  calibration_offset_bytes?: number
  traffic_mode?: string
  daily_avg_bytes?: number | null
  projected_exceeds_quota?: boolean | null
  projected_exhaust_date?: string | null
}

type NodeValuation = {
  price_amount: number
  currency: string
  billing_cycle: string
  cycle_days: number
  effective_expires_on: string | null
  auto_renewed: boolean
  remaining_days: number | null
  remaining_value: number | null
  daily_cost: number | null
  monthly_cost: number
}

type PublicSanwangCarrier = {
  avg_ms: number | null
  loss_percent: number
  city?: string | null
  distance_km?: number | null
  rolling_loss_5m_percent?: number | null
  rolling_samples_5m?: number
  sparkline?: (number | null)[]
}

type PublicSanwang = {
  ct: PublicSanwangCarrier | null
  cu: PublicSanwangCarrier | null
  cm: PublicSanwangCarrier | null
  ct_v6?: PublicSanwangCarrier | null
  cu_v6?: PublicSanwangCarrier | null
  cm_v6?: PublicSanwangCarrier | null
  mode?: string
  available?: boolean
  v6_available?: boolean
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
  ct_v6?: SanwangPoint[]
  cu_v6?: SanwangPoint[]
  cm_v6?: SanwangPoint[]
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
  ip_stack?: string
  valuation?: NodeValuation | null
  in_maintenance?: boolean
  kernel?: string
  mounts?: { mount_point: string; used_bytes: number; total_bytes: number }[]
  daily?: (number | null)[]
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
  sanwang_city?: string
  thresholds?: PublicThresholds
  summary: {
    total_nodes: number
    online_nodes: number
    avg_cpu_percent: number | null
    avg_mem_percent: number | null
    total_monthly_traffic_bytes: number
    total_rx_bps: number
    total_tx_bps: number
    remaining_value_by_currency?: Record<string, number>
    monthly_cost_by_currency?: Record<string, number>
    unpriced_nodes?: number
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

// Separate units without affecting tabular alignment or accessibility.
const Quantity = ({ value }: { value: string }) =>
  h(
    'span',
    value
      .split(/(ms|[BKMGT]\/s|[BKMGT]|%)/g)
      .map((part, index) => (index % 2 ? h('span', { class: 'unit' }, part) : part)),
  )

const props = defineProps<{
  lang: Lang
  theme: string
}>()

const emit = defineEmits<{
  (e: 'toggleLang'): void
  (e: 'toggleTheme'): void
}>()

const t = (key: MessageKey, params?: Record<string, string | number>) =>
  translate(props.lang, key, params)

const data = ref<PublicStatus | null>(null)
const vis = computed(() => appearanceConfig.value.visibility)
const error = ref('')
const loading = ref(true)
const EXPAND_STORAGE_KEY = 'nodvanta_status_expanded'
function loadExpandedSet(): Set<string> {
  try {
    const raw = localStorage.getItem(EXPAND_STORAGE_KEY)
    if (!raw) return new Set()
    const arr = JSON.parse(raw)
    return Array.isArray(arr) ? new Set(arr.filter((x): x is string => typeof x === 'string')) : new Set()
  } catch {
    return new Set()
  }
}
const expandedIds = ref<Set<string>>(loadExpandedSet())
const sanwangHistory = ref<Record<string, SanwangSeries>>({})

function persistExpanded() {
  try {
    localStorage.setItem(EXPAND_STORAGE_KEY, JSON.stringify(Array.from(expandedIds.value)))
  } catch {
    // Ignore storage errors
  }
}

const thresholds = computed<PublicThresholds>(() => ({
  disk_warn_percent: data.value?.thresholds?.disk_warn_percent ?? 80,
  disk_danger_percent: data.value?.thresholds?.disk_danger_percent ?? 90,
  latency_warn_ms: data.value?.thresholds?.latency_warn_ms ?? 100,
  latency_danger_ms: data.value?.thresholds?.latency_danger_ms ?? 200,
  loss_warn_percent: data.value?.thresholds?.loss_warn_percent ?? 0,
  loss_danger_percent: data.value?.thresholds?.loss_danger_percent ?? 10,
}))

type ResourcePoint = { io_read:number|null; io_write:number|null } & Omit<SparkPoint, 'mem_percent'> & { mem_used_bytes: number; mem_total_bytes: number }
const resources = ref<Record<string, ResourcePoint[]>>({})
const carriers = ['ct', 'cu', 'cm'] as const
const clock = ref(Date.now())
const received = ref(Date.now())
const elapsed = computed(() => Math.max(0, Math.floor((clock.value - received.value) / 1000)))
const percent = (value: number | null) => (value == null ? '—' : value.toFixed(1).replace(/\.0$/, '') + '%')
const pairs = (n: PublicNode) => [
  { name: t('colCpu'), value: n.cpu_percent, level: barLevel(n.cpu_percent), detail: '' },
  {
    name: t('statusRam'),
    value: n.mem_percent,
    level: barLevel(n.mem_percent),
    detail: n.mem_total_bytes
      ? fmtBytes(n.mem_used_bytes, true) + '/' + fmtBytes(n.mem_total_bytes, true)
      : '—',
  },
  {
    name: t('statusDisk'),
    value: n.disk_percent,
    level: barLevel(
      n.disk_percent,
      false,
      thresholds.value.disk_warn_percent,
      thresholds.value.disk_danger_percent,
    ),
    detail: n.disk_total_bytes
      ? fmtBytes(n.disk_used_bytes, true) + '/' + fmtBytes(n.disk_total_bytes, true)
      : '—',
  },
]
const days = computed(() => {
  const now = Date.parse(data.value?.generated_at ?? '')
  if (!Number.isFinite(now)) return []
  return Array.from({ length: 90 }, (_, i) => new Date(now - (89 - i) * 86400000).toISOString().slice(0, 10))
})
const charts = computed(() =>
  Object.fromEntries(
    Object.keys(resources.value).map((id) => {
      const points = resources.value[id] ?? []
      return [
        id,
        {
          times: points.map((p) => p.ts),
          usage: [
            { label: t('colCpu'), color: 'var(--accent)', values: points.map((p) => p.cpu_percent) },
            {
              label: t('statusRam'),
              color: 'var(--text-secondary)',
              values: points.map((p) =>
                p.mem_total_bytes ? (p.mem_used_bytes * 100) / p.mem_total_bytes : null,
              ),
            },
          ],
          io: [
            { label: t('chartDiskReadSeries'), color: 'var(--accent)', values: points.map((p) => p.io_read) },
            {
              label: t('chartDiskWriteSeries'),
              color: 'var(--text-secondary)',
              values: points.map((p) => p.io_write),
            },
          ],
          rates: [
            { label: '↑', color: 'var(--accent)', values: points.map((p) => p.net_tx_bps) },
            { label: '↓', color: 'var(--text-secondary)', values: points.map((p) => p.net_rx_bps) },
          ],
          carriers: buildSanwangChart(sanwangHistory.value[id], getNodeSanwangVer(id)),
        },
      ]
    }),
  ),
)
const isZh = computed(() => props.lang === 'zh')

const mapVisible = ref(false)
const statusViewMode = ref<'card' | 'list' | 'map'>(
  localStorage.getItem('nodvanta_status_view') === 'list' ? 'list' : 'card',
)
function setStatusViewMode(m: 'card' | 'list' | 'map') {
  statusViewMode.value = m
  mapVisible.value = m === 'map'
  if (m !== 'map') localStorage.setItem('nodvanta_status_view', m)
}
const statusFilter = ref<'all' | 'online' | 'offline' | 'highload' | 'expiring'>('all')
const statusGroupFilter = ref('')
const statusQuery = ref('')
const searchInputRef = ref<HTMLInputElement | null>(null)
const themeLabel = computed(() => translateThemeName(props.lang, props.theme))

function stackBadge(stack?: string): string {
  if (stack === 'dual') return t('stackDual')
  if (stack === 'ipv4') return t('stackIpv4')
  if (stack === 'ipv6') return t('stackIpv6')
  return ''
}

function nodeHasV6(n: PublicNode): boolean {
  const sw = n.sanwang
  if (!sw) return false
  return Boolean(sw.v6_available && (sw.ct_v6 || sw.cu_v6 || sw.cm_v6))
}

function nodeVer(n: PublicNode): SanwangIpVer {
  const def: SanwangIpVer = vis.value.default_sanwang_family === 'ipv6' && nodeHasV6(n) ? 'v6' : 'v4'
  return getNodeSanwangVer(n.id, def)
}

function switchNodeVer(n: PublicNode, ver: SanwangIpVer) {
  setNodeSanwangVer(n.id, ver)
}

function switchAllNodesVer(ver: SanwangIpVer) {
  const ids = (data.value?.nodes ?? []).map((n) => n.id)
  setAllNodesSanwangVer(ids, ver)
}

const allNodesOnV6 = computed(() => {
  const list = data.value?.nodes ?? []
  return list.length > 0 && list.every((n) => getNodeSanwangVer(n.id) === 'v6')
})

const allNodesOnV4 = computed(() => {
  const list = data.value?.nodes ?? []
  return list.length > 0 && list.every((n) => getNodeSanwangVer(n.id) === 'v4')
})

function activeCarrier(n: PublicNode, key: 'ct' | 'cu' | 'cm'): PublicSanwangCarrier | null {
  const sw = n.sanwang
  if (!sw) return null
  if (nodeVer(n) === 'v6') {
    if (!sw.v6_available) return null
    return sw[`${key}_v6`] ?? null
  }
  if (sw.available === false) return null
  return sw[key] ?? null
}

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
    (n.days_until_expiry != null && n.days_until_expiry < 3)
  ) {
    return 'is-anomaly-danger'
  }
  if (
    n.status === 'suspected' ||
    (n.days_until_expiry != null && n.days_until_expiry < 7) ||
    (n.disk_percent != null && n.disk_percent >= th.disk_warn_percent)
  ) {
    return 'is-anomaly-warn'
  }
  return ''
}

const statusGroups = computed(() =>
  Array.from(new Set((data.value?.nodes ?? []).map((n) => n.group_name).filter(Boolean))).sort(),
)

const statusCounts = computed(() => {
  const all = data.value?.nodes ?? []
  return {
    all: all.length,
    online: all.filter((n) => n.status === 'online').length,
    offline: all.filter((n) => n.status !== 'online').length,
    highload: all.filter((n) => (n.cpu_percent ?? 0) >= 80 || (n.mem_percent ?? 0) >= 85).length,
    expiring: all.filter((n) => n.days_until_expiry != null && n.days_until_expiry <= 7).length,
  }
})

const healthRating = computed(() => {
  const total = data.value?.summary.total_nodes ?? 0
  const on = data.value?.summary.online_nodes ?? 0
  if (total > 0 && on === total) return { cls: 'ok', text: t('kpiAllHealthy') }
  if (on === 0 && total > 0) return { cls: 'danger', text: t('kpiAllOffline') }
  return { cls: 'warn', text: t('kpiPartialWarn') }
})

const sortedNodes = computed(() => {
  if (!data.value) return []
  const q = statusQuery.value.trim().toLowerCase()
  let list = data.value.nodes
  if (statusFilter.value === 'online') list = list.filter((n) => n.status === 'online')
  else if (statusFilter.value === 'offline') list = list.filter((n) => n.status !== 'online')
  else if (statusFilter.value === 'highload')
    list = list.filter((n) => (n.cpu_percent ?? 0) >= 80 || (n.mem_percent ?? 0) >= 85)
  else if (statusFilter.value === 'expiring')
    list = list.filter((n) => n.days_until_expiry != null && n.days_until_expiry <= 7)
  if (statusGroupFilter.value) list = list.filter((n) => n.group_name === statusGroupFilter.value)
  if (q) {
    list = list.filter((n) =>
      [n.name, n.id, n.region, n.provider ?? '', n.group_name].join(' ').toLowerCase().includes(q),
    )
  }
  return [...list].sort((a, b) => {
    const diff = anomalyRank(a) - anomalyRank(b)
    if (diff !== 0) return diff
    return a.name.localeCompare(b.name)
  })
})

const ranges = ref<Record<string,string>>({})
const generations = new Map<string,number>()
async function loadHistory(id: string, range = ranges.value[id] ?? '24h') {
  ranges.value[id] = range
  const generation = (generations.get(id) ?? 0) + 1
  generations.set(id, generation)
  const path = '/api/v1/public/nodes/' + encodeURIComponent(id)
  await Promise.allSettled(
    ['metrics', 'sanwang'].map(async (kind) => {
      const r = await fetch(path + '/' + kind + '?range=' + range)
      const body = r.ok ? await r.json() : null
      if (generations.get(id) !== generation) return
      if (kind === 'metrics') resources.value[id] = body?.points ?? []
      else sanwangHistory.value[id] = body
    }),
  )
}

const drawerNodeId = ref<string | null>(null)
const drawerNode = computed(() =>
  drawerNodeId.value ? sortedNodes.value.find((n) => n.id === drawerNodeId.value) ?? null : null,
)
const drawerIndex = computed(() =>
  drawerNodeId.value ? sortedNodes.value.findIndex((n) => n.id === drawerNodeId.value) : -1,
)
const drawerHasPrev = computed(() => drawerIndex.value > 0)
const drawerHasNext = computed(() => drawerIndex.value >= 0 && drawerIndex.value < sortedNodes.value.length - 1)

function syncNodeQueryParam(id: string | null) {
  const url = new URL(window.location.href)
  if (id) url.searchParams.set('node', id)
  else url.searchParams.delete('node')
  window.history.replaceState({}, '', url.pathname + url.search + url.hash)
}

function openDrawer(id: string) {
  drawerNodeId.value = id
  syncNodeQueryParam(id)
  void loadHistory(id)
}

function closeDrawer() {
  drawerNodeId.value = null
  syncNodeQueryParam(null)
}

function prevDrawerNode() {
  if (drawerHasPrev.value) openDrawer(sortedNodes.value[drawerIndex.value - 1].id)
}

function nextDrawerNode() {
  if (drawerHasNext.value) openDrawer(sortedNodes.value[drawerIndex.value + 1].id)
}

function toggleExpand(id: string) {
  openDrawer(id)
}

function latencyClass(ms: number | null | undefined): string {
  if (ms == null) return 'sw-muted'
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

const activeSanwangMode = computed(() => {
  const first = data.value?.nodes.find((n) => n.sanwang?.mode)?.sanwang?.mode
  return (first || 'icmp').toUpperCase()
})

const activeSanwangCityLabel = computed(() =>
  translateCityName(props.lang, data.value?.sanwang_city || 'guangzhou'),
)

function buildSanwangChart(series: SanwangSeries | undefined, ver: SanwangIpVer = 'v4') {
  if (!series) return { timestamps: [] as number[], latencySeries: [], lossSeries: [] }
  const useV6 = ver === 'v6'
  const ctArr = useV6 ? (series.ct_v6 ?? []) : series.ct
  const cuArr = useV6 ? (series.cu_v6 ?? []) : series.cu
  const cmArr = useV6 ? (series.cm_v6 ?? []) : series.cm
  return alignSanwangSeries(ctArr, cuArr, cmArr, {
    ctMs: t('carrierCtMs'),
    cuMs: t('carrierCuMs'),
    cmMs: t('carrierCmMs'),
    ctLoss: t('carrierCtLoss'),
    cuLoss: t('carrierCuLoss'),
    cmLoss: t('carrierCmLoss'),
  })
}

const fmtMsVal = (v: number) => `${Math.round(v)} ms`
const fmtPctVal = (v: number) => `${v.toFixed(0)}%`

function fmtBytes(n: number | null | undefined, compact = false): string {
  if (n == null || !Number.isFinite(n)) return '—'
  if (n === 0) return compact ? '0B' : '0 B'
  const units = compact ? ['B', 'K', 'M', 'G', 'T'] : ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.max(0, Math.min(Math.floor(Math.log(n) / Math.log(1024)), 4))
  return `${(n / 1024 ** i).toFixed(i ? 1 : 0).replace(/\.0$/, '')}${compact ? '' : ' '}${units[i]}`
}

function fmtRate(bps: number | null | undefined, compact = false): string {
  if (bps == null) return '—'
  return `${fmtBytes(bps, compact)}/s`
}

function fmtUptime(sec: number | null | undefined, compact = false): string {
  return formatDuration(props.lang, sec, compact)
}

function fmtExpiry(days: number | null, compact = false): string {
  return formatExpiry(props.lang, days, compact)
}

function statusDotClass(status: string): string {
  if (status === 'online' || status === 'up' || status === 'resolved') return 'is-online'
  if (status === 'suspected') return 'is-suspected'
  return 'is-offline'
}

function statusText(status: string): string {
  return translateStatus(props.lang, status)
}

function carrierName(key: 'ct' | 'cu' | 'cm'): string {
  if (key === 'ct') return t('carrierCt')
  if (key === 'cu') return t('carrierCu')
  return t('carrierCm')
}

function barLevel(pct: number | null | undefined, isCpu = false, warnAt = 80, dangerAt = 90): string {
  if (pct == null) return isCpu ? 'is-cpu' : ''
  if (pct >= dangerAt) return 'danger'
  if (pct >= warnAt) return 'warn'
  return isCpu ? 'is-cpu' : ''
}

function trafficPct(t: PublicTraffic | null): number | null {
  if (!t || !t.quota_bytes || t.quota_bytes <= 0) return null
  return (t.total_bytes / t.quota_bytes) * 100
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
      data.value = null
      error.value = t('statusDisabled')
      return
    }
    if (!r.ok) throw new Error(`HTTP ${r.status}`)
    const next = (await r.json()) as PublicStatus

    data.value = next
    received.value = Date.now()
    for (const id of Object.keys(resources.value)) {
      if (!next.nodes.some((n) => n.id === id)) {
        delete resources.value[id]
        delete sanwangHistory.value[id]
      }
    }
    const deepId = new URLSearchParams(window.location.search).get('node')
    if (deepId && next.nodes.some((n) => n.id === deepId) && drawerNodeId.value !== deepId) {
      drawerNodeId.value = deepId
      void loadHistory(deepId)
    } else if (drawerNodeId.value && next.nodes.some((n) => n.id === drawerNodeId.value)) {
      void loadHistory(drawerNodeId.value)
    }
  } catch (e) {
    error.value = formatError(props.lang, e, 'statusLoadFailed')
  } finally {
    loading.value = false
  }
}

function onKeySlash(e: KeyboardEvent) {
  if (e.key === '/' && !e.ctrlKey && !e.metaKey && !e.altKey) {
    const tag = (e.target as HTMLElement | null)?.tagName
    if (tag !== 'INPUT' && tag !== 'TEXTAREA' && tag !== 'SELECT') {
      e.preventDefault()
      searchInputRef.value?.focus()
    }
  }
}

let refreshTimer: number
let clockTimer: number
onMounted(() => {
  void load()
  window.addEventListener('keydown', onKeySlash)
  refreshTimer = window.setInterval(load, 30000)
  clockTimer = window.setInterval(() => (clock.value = Date.now()), 1000)
})
onUnmounted(() => {
  window.removeEventListener('keydown', onKeySlash)
  clearInterval(refreshTimer)
  clearInterval(clockTimer)
})
</script>

<template>
  <main class="status-shell">
    <header class="status-topbar">
      <h1>{{ t('brandName') }}</h1>
      <nav>
        <button @click="emit('toggleTheme')" :aria-label="t('themeChangeAria', { name: themeLabel })">
          <i></i>{{ themeLabel }}
        </button>
        <button @click="emit('toggleLang')">{{ t('langSwitch') }}</button>
      </nav>
    </header>
    <p v-if="error" class="notice" role="alert">{{ error }}</p>
    <div v-if="loading && !data" class="empty">{{ t('loading') }}</div>
    <template v-if="data">
      <!-- Incidents (shown only when non-empty) -->
      <section v-if="data.incidents.length" class="panel panel-body">
        <div class="eyebrow">{{ t('statusAnnouncements') }}</div>
        <div v-for="inc in data.incidents" :key="inc.id" class="incident-card">
          <div class="incident-head">
            <strong>{{ inc.title }}</strong>
            <span class="status" :class="statusDotClass(inc.status)"><i></i>{{ statusText(inc.status) }}</span>
          </div>
          <p class="hint">{{ inc.body }}</p>
        </div>
      </section>

      <!-- 6-card Glass KPI Row -->
      <section class="kpi-row" style="margin-top: 14px">
        <article class="kpi-card">
          <div class="kpi-label">
            <span>{{ t('statusOnline') }}</span>
            <span class="kpi-rating" :class="healthRating.cls">{{ healthRating.text }}</span>
          </div>
          <div class="kpi-val">{{ `${data.summary.online_nodes} / ${data.summary.total_nodes}` }}</div>
        </article>
        <article class="kpi-card">
          <div class="kpi-label"><span>{{ t('avgCpu') }}</span></div>
          <div class="kpi-val"><AnimatedNumber :value="data.summary.avg_cpu_percent" :decimals="1" suffix="%" /></div>
        </article>
        <article class="kpi-card">
          <div class="kpi-label"><span>{{ t('avgRam') }}</span></div>
          <div class="kpi-val"><AnimatedNumber :value="data.summary.avg_mem_percent" :decimals="1" suffix="%" /></div>
        </article>
        <article class="kpi-card">
          <div class="kpi-label"><span>{{ t('statusMonthly') }}</span></div>
          <div class="kpi-val">{{ fmtBytes(data.summary.total_monthly_traffic_bytes, true) }}</div>
        </article>
        <article class="kpi-card">
          <div class="kpi-label"><span>{{ t('kpiLiveTraffic') }}</span></div>
          <div class="kpi-val">{{ `↑ ${fmtRate(data.summary.total_tx_bps, true)}` }}</div>
          <div class="kpi-sub">{{ `↓ ${fmtRate(data.summary.total_rx_bps, true)}` }}</div>
        </article>
        <article class="kpi-card">
          <div class="kpi-label"><span>{{ t('remainingTotalLabel') }}</span></div>
          <div class="kpi-val">
            {{
              data.summary.remaining_value_by_currency && Object.keys(data.summary.remaining_value_by_currency).length
                ? formatCurrencyMap(data.summary.remaining_value_by_currency)
                : '—'
            }}
          </div>
          <div v-if="data.summary.monthly_cost_by_currency && Object.keys(data.summary.monthly_cost_by_currency).length" class="kpi-sub">
            {{ `${t('monthlyCost')}: ${formatCurrencyMap(data.summary.monthly_cost_by_currency)}` }}
          </div>
        </article>
      </section>

      <!-- Filter Pill Bar + View Toggle -->
      <div class="filter-bar">
        <div class="filter-pills">
          <button type="button" class="filter-pill" :class="{ active: statusFilter === 'all' && !statusGroupFilter }" @click="statusFilter = 'all'; statusGroupFilter = ''">{{ t('filterAll') }} <b>{{ statusCounts.all }}</b></button>
          <button type="button" class="filter-pill" :class="{ active: statusFilter === 'online' }" @click="statusFilter = 'online'">{{ t('filterOnline') }} <b>{{ statusCounts.online }}</b></button>
          <button type="button" class="filter-pill" :class="{ active: statusFilter === 'offline' }" @click="statusFilter = 'offline'">{{ t('filterOffline') }} <b>{{ statusCounts.offline }}</b></button>
          <button type="button" class="filter-pill" :class="{ active: statusFilter === 'highload' }" @click="statusFilter = 'highload'">{{ t('filterHighLoad') }} <b>{{ statusCounts.highload }}</b></button>
          <button type="button" class="filter-pill" :class="{ active: statusFilter === 'expiring' }" @click="statusFilter = 'expiring'">{{ t('filterExpiring') }} <b>{{ statusCounts.expiring }}</b></button>
          <button
            v-for="g in statusGroups"
            :key="g"
            type="button"
            class="filter-pill"
            :class="{ active: statusGroupFilter === g }"
            @click="statusGroupFilter = statusGroupFilter === g ? '' : g"
          >
            {{ g }}
          </button>
        </div>
        <div class="filter-pills">
          <button type="button" class="filter-pill" :class="{ active: statusViewMode === 'card' }" @click="setStatusViewMode('card')">{{ t('viewCard') }}</button>
          <button type="button" class="filter-pill" :class="{ active: statusViewMode === 'list' }" @click="setStatusViewMode('list')">{{ t('viewList') }}</button>
          <button type="button" class="filter-pill" :class="{ active: statusViewMode === 'map' }" @click="setStatusViewMode('map')">{{ t('statusMapBtn') }}</button>
        </div>
      </div>

      <div v-if="!sortedNodes.length" class="panel empty">
        <strong>{{ t('statusNoPublicNodes') }}</strong>
      </div>

      <template v-else>
        <section class="fleet" :class="{ 'hide-sanwang': !vis.show_sanwang, 'hide-expiry': !vis.show_expiry && !vis.show_remaining_value }">
          <div class="fleet-head">
            <h2>{{ t('statusNodesHeading') }}</h2>
            <span>{{ `${t('statusDirection')} · ${activeSanwangCityLabel} · ${activeSanwangMode}` }}</span>
            <input
              ref="searchInputRef"
              v-model="statusQuery"
              class="status-search"
              type="search"
              :placeholder="t('statusSearchPh')"
            />
            <nav>
              <button :aria-pressed="allNodesOnV4" @click="switchAllNodesVer('v4')">{{ t('swAllV4Btn') }}</button>
              <button :aria-pressed="allNodesOnV6" @click="switchAllNodesVer('v6')">{{ t('swAllV6Btn') }}</button>
            </nav>
            <span class="totals"
              >↑ {{ fmtRate(data.summary.total_tx_bps, true) }}　↓
              {{ fmtRate(data.summary.total_rx_bps, true) }}</span
            >
          </div>
          <RegionMap v-if="statusViewMode === 'map'" :nodes="sortedNodes" :zh="isZh" :warning="thresholds.disk_warn_percent" />

          <!-- GLASS CARD GRID VIEW (default) -->
          <div v-show="statusViewMode === 'card'" class="node-cards-grid">
            <div
              v-for="(n, idx) in sortedNodes"
              :id="'node-card-' + n.id"
              :key="'card-' + n.id"
              class="node-card-wrap"
              :style="{ '--stagger': Math.min(idx, 7) }"
            >
              <article
                class="node-glass-card"
                :class="{ 'is-offline-card': n.status !== 'online' }"
                role="button"
                tabindex="0"
                @click="openDrawer(n.id)"
                @keydown.enter.self="openDrawer(n.id)"
                @keydown.space.self.prevent="openDrawer(n.id)"
              >
                <div class="nc-head">
                  <div class="nc-title">
                    <strong>
                      <i class="status-dot" :class="statusDotClass(n.status)"></i>
                      {{ n.name }}
                    </strong>
                    <small>
                      {{
                        [
                          vis.show_region ? fmtRegion(n.region) : '',
                          vis.show_provider ? n.provider : '',
                          n.group_name,
                          stackBadge(n.ip_stack),
                          n.uptime_seconds != null ? `${t('statusUpPrefix')} ${fmtUptime(n.uptime_seconds, true)}` : '',
                        ]
                          .filter(Boolean)
                          .join(' · ') || statusText(n.status)
                      }}
                    </small>
                  </div>
                  <div class="nc-actions">
                    <span class="chevron">{{ expandedIds.has(n.id) ? '−' : '+' }}</span>
                  </div>
                </div>

                <!-- 2x2 Semantic Metric Grid (CPU Blue / Mem Teal / Disk Orange / Traffic Purple) -->
                <div class="metric-2x2">
                  <div class="m-tile">
                    <div class="m-tile-head"><span>{{ t('colCpu') }}</span><b>{{ percent(n.cpu_percent) }}</b></div>
                    <div class="m-bar cpu" :class="barLevel(n.cpu_percent)"><i :style="{ width: `${Math.min(100, n.cpu_percent ?? 0)}%` }"></i></div>
                    <div class="m-tile-sub">{{ n.load_avg ? `${t('colLoad')} ${n.load_avg[0].toFixed(2)}` : '—' }}</div>
                  </div>
                  <div class="m-tile">
                    <div class="m-tile-head"><span>{{ t('statusRam') }}</span><b>{{ percent(n.mem_percent) }}</b></div>
                    <div class="m-bar mem" :class="barLevel(n.mem_percent)"><i :style="{ width: `${Math.min(100, n.mem_percent ?? 0)}%` }"></i></div>
                    <div class="m-tile-sub">{{ n.mem_total_bytes ? `${fmtBytes(n.mem_used_bytes, true)}/${fmtBytes(n.mem_total_bytes, true)}` : '—' }}</div>
                  </div>
                  <div class="m-tile">
                    <div class="m-tile-head"><span>{{ t('statusDisk') }}</span><b>{{ percent(n.disk_percent) }}</b></div>
                    <div class="m-bar disk" :class="barLevel(n.disk_percent, false, thresholds.disk_warn_percent, thresholds.disk_danger_percent)"><i :style="{ width: `${Math.min(100, n.disk_percent ?? 0)}%` }"></i></div>
                    <div class="m-tile-sub">{{ n.disk_total_bytes ? `${fmtBytes(n.disk_used_bytes, true)}/${fmtBytes(n.disk_total_bytes, true)}` : '—' }}</div>
                  </div>
                  <div class="m-tile">
                    <div class="m-tile-head"><span>{{ t('statusMonthlyShort') }}</span><b>{{ fmtBytes(n.monthly_traffic?.total_bytes, true) }}</b></div>
                    <div class="m-bar net"><i :style="{ width: `${Math.min(100, trafficPct(n.monthly_traffic) ?? (n.monthly_traffic?.total_bytes ? 35 : 0))}%` }"></i></div>
                    <div class="m-tile-sub">
                      {{
                        n.monthly_traffic?.quota_bytes
                          ? `/ ${fmtBytes(n.monthly_traffic.quota_bytes, true)} (${percent(trafficPct(n.monthly_traffic))})`
                          : `↑ ${fmtRate(n.network_tx_bps, true)} ↓ ${fmtRate(n.network_rx_bps, true)}`
                      }}
                    </div>
                  </div>
                </div>

                <!-- Substrip: Live Speed + Expiry / Remaining Value -->
                <div class="nc-substrip">
                  <span>{{ `↑ ${fmtRate(n.network_tx_bps, true)}  ↓ ${fmtRate(n.network_rx_bps, true)}` }}</span>
                  <span v-if="vis.show_expiry || vis.show_remaining_value">
                    <template v-if="vis.show_remaining_value && n.valuation?.remaining_value != null">
                      {{ t('remainingValueShort', { val: fmtMoney(n.valuation.remaining_value, n.valuation.currency) }) }}
                    </template>
                    <template v-if="vis.show_expiry && n.days_until_expiry != null">
                      · {{ fmtExpiry(n.days_until_expiry, true) }}
                    </template>
                  </span>
                </div>

                <!-- Bottom Three-Carrier 3-Row Sparklines with Independent v4/v6 -->
                <div v-if="vis.show_sanwang" class="nc-carriers" @click.stop>
                  <div class="nc-carriers-head">
                    <small class="sw-city-tag">{{ `${t('statusDirection')} · ${activeSanwangCityLabel} · ${activeSanwangMode}` }}</small>
                    <span class="sw-seg-inline" role="group">
                      <button type="button" :class="{ active: nodeVer(n) === 'v4' }" @click.stop="switchNodeVer(n, 'v4')">{{ t('swShortV4') }}</button>
                      <button type="button" :class="{ active: nodeVer(n) === 'v6' }" :disabled="!nodeHasV6(n)" @click.stop="switchNodeVer(n, 'v6')">{{ t('swShortV6') }}</button>
                    </span>
                  </div>
                  <div class="sw-rows">
                    <div v-for="key in carriers" :key="'cc-' + key + '-' + nodeVer(n)" class="sw-row-item">
                      <span class="sw-row-label">
                        <b>{{ carrierName(key) }}</b>
                        <small class="sw-row-city">· {{ activeCarrier(n, key)?.city || t('carrierCustomCity') }}</small>
                      </span>
                      <svg class="sw-row-spark" viewBox="0 0 88 18" preserveAspectRatio="none" aria-hidden="true">
                        <line x1="0" y1="9" x2="88" y2="9" class="sw-spark-base" />
                        <path
                          v-if="buildCarrierSparkAreaPath(activeCarrier(n, key)?.sparkline, 88, 18)"
                          :d="buildCarrierSparkAreaPath(activeCarrier(n, key)?.sparkline, 88, 18)"
                          class="sw-spark-area"
                          :class="latencyClass(activeCarrier(n, key)?.avg_ms)"
                        />
                        <path
                          v-if="buildCarrierSparkPath(activeCarrier(n, key)?.sparkline, 88, 18)"
                          :d="buildCarrierSparkPath(activeCarrier(n, key)?.sparkline, 88, 18)"
                          class="sw-spark-line"
                          :class="latencyClass(activeCarrier(n, key)?.avg_ms)"
                        />
                      </svg>
                      <template v-if="activeCarrier(n, key)">
                        <b class="sw-row-ms" :class="latencyClass(activeCarrier(n, key)?.avg_ms)">{{ fmtLatency(activeCarrier(n, key)?.avg_ms) }}</b>
                        <span
                          class="sw-row-loss"
                          :class="lossClass(activeCarrier(n, key)?.rolling_loss_5m_percent ?? activeCarrier(n, key)?.loss_percent)"
                          :title="(activeCarrier(n, key)?.rolling_samples_5m ?? 0) > 0 ? t('rolling5mTitle', { pct: Math.round(activeCarrier(n, key)?.rolling_loss_5m_percent ?? 0), n: activeCarrier(n, key)?.rolling_samples_5m ?? 0 }) : ''"
                        >
                          {{ fmtLoss(activeCarrier(n, key)?.loss_percent) }}
                          <small v-if="(activeCarrier(n, key)?.rolling_samples_5m ?? 0) > 0" class="sw-roll-hint">{{ t('rolling5mLabel', { pct: Math.round(activeCarrier(n, key)?.rolling_loss_5m_percent ?? 0) }) }}</small>
                        </span>
                      </template>
                      <template v-else>
                        <b class="sw-row-ms">—</b>
                        <span class="sw-row-loss">—</span>
                      </template>
                    </div>
                  </div>
                </div>
              </article>
            </div>
          </div>

          <article v-show="statusViewMode === 'list'" v-for="n in sortedNodes" :id="'node-row-' + n.id" :key="n.id" :class="anomalyClass(n)">
            <div
              class="node-line"
              role="button"
              tabindex="0"
              :aria-expanded="expandedIds.has(n.id)"
              :aria-controls="'details-' + n.id"
              @click="toggleExpand(n.id)"
              @keydown.enter.self="toggleExpand(n.id)"
              @keydown.space.self.prevent="toggleExpand(n.id)"
            >
              <span class="identity">
                <strong
                  ><i
                    class="status-dot"
                    :class="statusDotClass(n.status)"
                    :title="statusText(n.status)"
                    role="img"
                    :aria-label="statusText(n.status)"
                  ></i
                  >{{ n.name }}</strong
                >
                <small>{{
                  [
                    vis.show_region ? fmtRegion(n.region) : '',
                    vis.show_provider ? n.provider : '',
                    n.group_name,
                    stackBadge(n.ip_stack),
                    n.in_maintenance ? t('inMaintenance') : '',
                  ]
                    .filter(Boolean)
                    .join(' · ') || statusText(n.status)
                }}</small>
              </span>
              <span v-for="m in pairs(n)" :key="m.name" class="reading" :class="m.level">
                <small>{{ m.name }}</small>
                <b :key="String(m.value)" class="roll"><Quantity :value="percent(m.value)" /></b>
                <small v-if="m.detail">{{ m.detail }}</small>
                <span class="meter"
                  ><i
                    :style="{ transform: 'scaleX(' + Math.min(1, Math.max(0, (m.value ?? 0) / 100)) + ')' }"
                  ></i
                ></span>
              </span>
              <span class="load-cell">
                <small>{{ t('statusLoadLabel') }}</small>
                <b>{{ n.load_avg?.map((v) => v.toFixed(2)).join(' ') ?? '—' }}</b>
                <small>{{ t('statusUpPrefix') }} {{ fmtUptime(n.uptime_seconds) }}</small>
              </span>
              <span class="speeds">
                <small>{{ t('statusLiveRate') }}</small>
                <b :key="n.network_tx_bps + 'tx'" class="roll"
                  >↑ <Quantity :value="fmtRate(n.network_tx_bps, true)"
                /></b>
                <b :key="n.network_rx_bps + 'rx'" class="roll"
                  >↓ <Quantity :value="fmtRate(n.network_rx_bps, true)"
                /></b>
              </span>
              <span class="traffic">
                <small>{{ t('statusMonthlyShort') }}<template v-if="(n.monthly_traffic?.calibration_offset_bytes ?? 0) > 0"> · {{ t('calibrationBadge') }}</template></small>
                <b><Quantity :value="fmtBytes(n.monthly_traffic?.total_bytes, true)" /></b>
                <small v-if="n.monthly_traffic?.quota_bytes"
                  >/ {{ fmtBytes(n.monthly_traffic.quota_bytes, true) }} ·
                  {{ percent(trafficPct(n.monthly_traffic)) }}</small
                >
              </span>
              <span class="carriers" :title="`${t('statusDirection')} · ${activeSanwangCityLabel}`">
                <span class="sw-seg" role="group" :aria-label="t('swSwitchAria', { name: n.name })" @click.stop>
                  <button
                    type="button"
                    :class="{ active: nodeVer(n) === 'v4' }"
                    @click.stop="switchNodeVer(n, 'v4')"
                  >
                    {{ t('swShortV4') }}
                  </button>
                  <button
                    type="button"
                    :class="{ active: nodeVer(n) === 'v6' }"
                    :disabled="!nodeHasV6(n)"
                    :title="nodeHasV6(n) ? t('labelIpv6') : t('swNoIpv6Tip')"
                    @click.stop="switchNodeVer(n, 'v6')"
                  >
                    {{ t('swShortV6') }}
                  </button>
                  <small class="sw-city-tag">{{ activeSanwangCityLabel }}</small>
                </span>
                <span v-for="key in carriers" :key="key + '-' + nodeVer(n)">
                  <small>{{ carrierName(key) }}</small>
                  <template v-if="activeCarrier(n, key)">
                    <b :class="latencyClass(activeCarrier(n, key)?.avg_ms)" class="roll"
                      ><Quantity :value="fmtLatency(activeCarrier(n, key)?.avg_ms)"
                    /></b>
                    <small :class="lossClass(activeCarrier(n, key)?.loss_percent)">{{
                      fmtLoss(activeCarrier(n, key)?.loss_percent)
                    }}</small>
                  </template>
                  <b v-else>—</b>
                </span>
              </span>
              <span class="expiry">
                <small>{{ t('statusExpiry') }}</small>
                <b
                  :class="
                    n.days_until_expiry == null
                      ? ''
                      : n.days_until_expiry < 3
                        ? 'danger'
                        : n.days_until_expiry < 7
                          ? 'warn'
                          : ''
                  "
                  >{{
                    vis.show_remaining_value && n.valuation?.remaining_value != null
                      ? t('remainingValueShort', {
                          val: fmtMoney(n.valuation.remaining_value, n.valuation.currency),
                        })
                      : vis.show_expiry
                        ? fmtExpiry(n.days_until_expiry, true)
                        : '—'
                  }}</b
                >
                <small v-if="vis.show_expiry && n.valuation?.auto_renewed">{{ t('autoRenewedTag') }}</small>
                <small v-else>
                  <template v-if="vis.show_expiry && vis.show_remaining_value && n.valuation?.remaining_value != null && n.days_until_expiry != null">{{ fmtExpiry(n.days_until_expiry, true) }} · </template>{{
                    n.last_seen_seconds_ago == null
                      ? '—'
                      : t('secondsUnit', { n: n.last_seen_seconds_ago + elapsed })
                  }}
                </small>
              </span>
              <span class="trend"
                ><small>{{ t('statusCpu1h') }}</small>
                <svg
                  v-if="n.sparkline.length > 1"
                  viewBox="0 0 92 36"
                  preserveAspectRatio="none"
                  aria-hidden="true"
                >
                  <polyline
                    :points="sparkPath(n.sparkline, (p) => p.cpu_percent, 92, 36)"
                    stroke="currentColor"
                    fill="none"
                    stroke-width="1.5"
                  /></svg
                ><b v-else>—</b>
              </span>
              <span class="chevron" aria-hidden="true">{{ expandedIds.has(n.id) ? '−' : '+' }}</span>
            </div>
            <div v-if="vis.show_uptime_90d" class="availability" :class="{ revealed: expandedIds.has(n.id) }">
              <small>{{ t('statusCoverage90d') }}</small>
              <span class="days">
                <i
                  v-for="(day, i) in days"
                  :key="day"
                  :class="n.daily?.[i] == null ? '' : n.daily[i] === 100 ? 'covered' : 'partial'"
                  :title="day + ' · ' + (n.daily?.[i] == null ? t('statusNoData') : percent(n.daily[i]))"
                ></i>
              </span>
              <small>{{ t('statusToday') }} {{ percent(n.daily?.[89] ?? null) }}</small>
            </div>
            <div
              :id="'details-' + n.id"
              class="fold"
              :class="{ open: expandedIds.has(n.id) }"
              :inert="!expandedIds.has(n.id)"
            >
              <div>
                <div class="facts">
                  <span>{{ n.name }} · {{ statusText(n.status) }}</span>
                  <span>{{
                    [fmtRegion(n.region, false), n.provider, n.group_name, n.os_name, n.arch, n.kernel]
                      .filter(Boolean)
                      .join(' · ')
                  }}</span>
                  <span
                    >{{ t('statusExpiry') }} {{ n.expires_on || '—' }} ·
                    {{ fmtExpiry(n.days_until_expiry) }}
                    <template v-if="n.valuation?.auto_renewed"> · {{ t('autoRenewedTag') }}</template></span
                  >
                  <span v-if="n.valuation">
                    {{ t('cycleTotalLabel', { val: fmtMoney(n.valuation.price_amount, n.valuation.currency) }) }}
                    <template v-if="n.valuation.daily_cost != null">
                      · {{ t('dailyCostLabel', { val: fmtMoney(n.valuation.daily_cost, n.valuation.currency) }) }}</template
                    >
                    <template v-if="n.valuation.monthly_cost > 0 && n.mem_total_bytes">
                      · {{ t('unitCostRam', { val: fmtMoney(n.valuation.monthly_cost / (n.mem_total_bytes / 1073741824), n.valuation.currency) }) }}</template
                    >
                    <template v-if="n.valuation.monthly_cost > 0 && n.monthly_traffic?.quota_bytes">
                      · {{ t('unitCostQuota', { val: fmtMoney(n.valuation.monthly_cost / (n.monthly_traffic.quota_bytes / 1099511627776), n.valuation.currency) }) }}</template
                    >
                  </span>
                  <span v-if="n.monthly_traffic?.quota_bytes">
                    {{ t('forecastRemaining', { val: fmtBytes(Math.max(0, n.monthly_traffic.quota_bytes - n.monthly_traffic.total_bytes)) }) }} ·
                    <template v-if="n.monthly_traffic.daily_avg_bytes != null">
                      {{ t('forecastDailyAvg', { val: fmtBytes(n.monthly_traffic.daily_avg_bytes) }) }}
                      <template v-if="n.monthly_traffic.projected_exhaust_date">
                        · {{ n.monthly_traffic.projected_exceeds_quota ? t('forecastWillExceed', { date: n.monthly_traffic.projected_exhaust_date }) : t('forecastSafe', { date: n.monthly_traffic.projected_exhaust_date }) }}</template
                      >
                    </template>
                    <template v-else>{{ t('forecastInsufficient') }}</template>
                  </span>
                  <span
                    >{{ t('statusSeen') }}
                    {{ n.last_seen ? new Date(n.last_seen).toLocaleString() : '—' }}</span
                  >
                  <span
                    >{{ t('colLoad') }} {{ n.load_avg?.join(' / ') || '—' }} ·
                    {{ fmtUptime(n.uptime_seconds) }}</span
                  >
                  <span v-if="n.monthly_traffic"
                    >{{ t('statusMonthPrefix') }} ↑ {{ fmtBytes(n.monthly_traffic.tx_bytes) }} ↓
                    {{ fmtBytes(n.monthly_traffic.rx_bytes) }} · {{ fmtBytes(n.monthly_traffic.total_bytes) }} /
                    {{ fmtBytes(n.monthly_traffic.quota_bytes) }}
                    {{ percent(trafficPct(n.monthly_traffic)) }}</span
                  >
                  <span v-for="d in n.mounts" :key="d.mount_point"
                    >{{ d.mount_point }} · {{ fmtBytes(d.used_bytes) }} / {{ fmtBytes(d.total_bytes) }}</span
                  >
                </div>
                <div class="admin-expand-bar" style="padding: 0 8px 8px">
                  <nav class="range-picker">
                    <button
                      v-for="range in ['1h', '6h', '24h', '7d', '30d']"
                      :key="range"
                      :aria-pressed="(ranges[n.id] || '24h') === range"
                      @click="loadHistory(n.id, range)"
                    >
                      {{ range }}
                    </button>
                  </nav>
                  <span v-if="n.sanwang" class="sw-seg-inline" role="group">
                    <button
                      type="button"
                      :class="{ active: nodeVer(n) === 'v4' }"
                      @click="switchNodeVer(n, 'v4')"
                    >
                      {{ t('swShortV4') }}
                    </button>
                    <button
                      type="button"
                      :class="{ active: nodeVer(n) === 'v6' }"
                      :disabled="!nodeHasV6(n)"
                      :title="nodeHasV6(n) ? t('labelIpv6') : t('swNoIpv6Tip')"
                      @click="switchNodeVer(n, 'v6')"
                    >
                      {{ t('swShortV6') }}
                    </button>
                  </span>
                </div>
                <div v-if="charts[n.id]" class="histories">
                  <MetricChart
                    :title="t('statusCpuChart', { range: ranges[n.id] || '24h' })"
                    :timestamps="charts[n.id].times"
                    :series="[charts[n.id].usage[0]]"
                    :fixed-max="100"
                    :format-value="fmtPctVal"
                  />
                  <MetricChart
                    :title="t('statusRamChart', { range: ranges[n.id] || '24h' })"
                    :timestamps="charts[n.id].times"
                    :series="[charts[n.id].usage[1]]"
                    :fixed-max="100"
                    :format-value="fmtPctVal"
                  />
                  <MetricChart
                    :title="t('statusNetworkChart', { range: ranges[n.id] || '24h' })"
                    :timestamps="charts[n.id].times"
                    :series="charts[n.id].rates"
                    :format-value="(v) => fmtRate(v, true)"
                  />
                  <MetricChart
                    :title="t('chartDiskIoTitle', { range: ranges[n.id] || '24h' })"
                    :timestamps="charts[n.id].times"
                    :series="charts[n.id].io"
                    :format-value="(v) => fmtRate(v, true)"
                  />
                  <template v-if="n.sanwang && charts[n.id].carriers.timestamps.length">
                    <MetricChart
                      :title="t('statusLatencyChartCity', { city: activeSanwangCityLabel, range: ranges[n.id] || '24h' })"
                      :timestamps="charts[n.id].carriers.timestamps"
                      :series="charts[n.id].carriers.latencySeries"
                      :format-value="fmtMsVal"
                    />
                    <MetricChart
                      :title="t('statusLossChartCity', { city: activeSanwangCityLabel, range: ranges[n.id] || '24h' })"
                      :timestamps="charts[n.id].carriers.timestamps"
                      :series="charts[n.id].carriers.lossSeries"
                      :fixed-max="100"
                      :format-value="fmtPctVal"
                    />
                  </template>
                </div>
              </div>
            </div>
          </article>
        </section>
      </template>

      <!-- Service Checks (completely hidden when empty; single-row style when non-empty) -->
      <template v-if="data.checks.length">
        <div class="status-section-title">
          <span>{{ t('statusServiceAvailability') }}</span>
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
                :title="`${new Date(bar.ts * 1000).toLocaleTimeString()} · ${bar.ok ? t('ok') : t('failed')} · ${bar.latency_ms}ms`"
              ></div>
              <div
                v-for="pad in Math.max(0, 30 - c.history_bars.length)"
                :key="`p-${pad}`"
                class="check-bar-seg"
              ></div>
            </div>
            <div class="check-row-foot">
              <span>{{ t('statusUptime') }} {{ c.uptime_percent.toFixed(2) }}%</span>
              <span>
                {{ c.latency_ms != null ? `${c.latency_ms} ms` : '—' }}
                <template v-if="c.ssl_days_left != null">
                  · {{ t('statusSslDays', { n: c.ssl_days_left }) }}</template
                >
              </span>
            </div>
          </div>
        </section>
      </template>

      <footer class="footer">
        <span>{{ t('footerStatusVersion') }}</span>
        <span>{{ new Date(data.generated_at).toLocaleTimeString() }}</span>
      </footer>
    </template>
    <nav class="utilities">
      <button @click="load">{{ t('refresh') }}</button
      ><a href="/">{{ t('adminPortal') }}</a>
    </nav>

    <NodeDrawer
      :open="!!drawerNode"
      :has-prev="drawerHasPrev"
      :has-next="drawerHasNext"
      :aria-label="drawerNode?.name"
      @close="closeDrawer"
      @prev="prevDrawerNode"
      @next="nextDrawerNode"
    >
      <template #header>
        <template v-if="drawerNode">
          <strong>
            <i class="status-dot" :class="statusDotClass(drawerNode.status)"></i>
            {{ drawerNode.name }}
          </strong>
          <small>
            {{
              [
                statusText(drawerNode.status),
                vis.show_region ? fmtRegion(drawerNode.region, false) : '',
                vis.show_provider ? drawerNode.provider : '',
                drawerNode.uptime_seconds != null ? `${t('statusUpPrefix')} ${fmtUptime(drawerNode.uptime_seconds, true)}` : '',
              ]
                .filter(Boolean)
                .join(' · ')
            }}
          </small>
        </template>
      </template>

      <template v-if="drawerNode">
        <div class="metric-2x2">
          <div class="m-tile">
            <div class="m-tile-head"><span>{{ t('colCpu') }}</span><b>{{ percent(drawerNode.cpu_percent) }}</b></div>
            <div class="m-bar cpu" :class="barLevel(drawerNode.cpu_percent)"><i :style="{ width: `${Math.min(100, drawerNode.cpu_percent ?? 0)}%` }"></i></div>
            <div class="m-tile-sub">{{ drawerNode.load_avg ? `${t('colLoad')} ${drawerNode.load_avg[0].toFixed(2)}` : '—' }}</div>
          </div>
          <div class="m-tile">
            <div class="m-tile-head"><span>{{ t('statusRam') }}</span><b>{{ percent(drawerNode.mem_percent) }}</b></div>
            <div class="m-bar mem" :class="barLevel(drawerNode.mem_percent)"><i :style="{ width: `${Math.min(100, drawerNode.mem_percent ?? 0)}%` }"></i></div>
            <div class="m-tile-sub">{{ drawerNode.mem_total_bytes ? `${fmtBytes(drawerNode.mem_used_bytes, true)}/${fmtBytes(drawerNode.mem_total_bytes, true)}` : '—' }}</div>
          </div>
          <div class="m-tile">
            <div class="m-tile-head"><span>{{ t('statusDisk') }}</span><b>{{ percent(drawerNode.disk_percent) }}</b></div>
            <div class="m-bar disk" :class="barLevel(drawerNode.disk_percent, false, thresholds.disk_warn_percent, thresholds.disk_danger_percent)"><i :style="{ width: `${Math.min(100, drawerNode.disk_percent ?? 0)}%` }"></i></div>
            <div class="m-tile-sub">{{ drawerNode.disk_total_bytes ? `${fmtBytes(drawerNode.disk_used_bytes, true)}/${fmtBytes(drawerNode.disk_total_bytes, true)}` : '—' }}</div>
          </div>
          <div class="m-tile">
            <div class="m-tile-head"><span>{{ t('statusMonthlyShort') }}</span><b>{{ fmtBytes(drawerNode.monthly_traffic?.total_bytes, true) }}</b></div>
            <div class="m-bar net"><i :style="{ width: `${Math.min(100, trafficPct(drawerNode.monthly_traffic) ?? (drawerNode.monthly_traffic?.total_bytes ? 35 : 0))}%` }"></i></div>
            <div class="m-tile-sub">{{ `↑ ${fmtRate(drawerNode.network_tx_bps, true)} ↓ ${fmtRate(drawerNode.network_rx_bps, true)}` }}</div>
          </div>
        </div>

        <div v-if="vis.show_sanwang && drawerNode.sanwang" class="nc-carriers" style="border-top: 0; padding-top: 0; margin-top: 0">
          <div class="nc-carriers-head">
            <small class="sw-city-tag">{{ `${t('statusDirection')} · ${activeSanwangCityLabel} · ${activeSanwangMode}` }}</small>
            <span class="sw-seg-inline" role="group">
              <button type="button" :class="{ active: nodeVer(drawerNode) === 'v4' }" @click.stop="switchNodeVer(drawerNode, 'v4')">{{ t('swShortV4') }}</button>
              <button type="button" :class="{ active: nodeVer(drawerNode) === 'v6' }" :disabled="!nodeHasV6(drawerNode)" @click.stop="switchNodeVer(drawerNode, 'v6')">{{ t('swShortV6') }}</button>
            </span>
          </div>
          <div class="sw-rows">
            <div v-for="key in carriers" :key="'drw-sw-' + key + '-' + nodeVer(drawerNode)" class="sw-row-item">
              <span class="sw-row-label">
                <b>{{ carrierName(key) }}</b>
                <small class="sw-row-city">· {{ activeCarrier(drawerNode, key)?.city || t('carrierCustomCity') }}</small>
              </span>
              <svg class="sw-row-spark" viewBox="0 0 88 18" preserveAspectRatio="none" aria-hidden="true">
                <line x1="0" y1="9" x2="88" y2="9" class="sw-spark-base" />
                <path
                  v-if="buildCarrierSparkAreaPath(activeCarrier(drawerNode, key)?.sparkline, 88, 18)"
                  :d="buildCarrierSparkAreaPath(activeCarrier(drawerNode, key)?.sparkline, 88, 18)"
                  class="sw-spark-area"
                  :class="latencyClass(activeCarrier(drawerNode, key)?.avg_ms)"
                />
                <path
                  v-if="buildCarrierSparkPath(activeCarrier(drawerNode, key)?.sparkline, 88, 18)"
                  :d="buildCarrierSparkPath(activeCarrier(drawerNode, key)?.sparkline, 88, 18)"
                  class="sw-spark-line"
                  :class="latencyClass(activeCarrier(drawerNode, key)?.avg_ms)"
                />
              </svg>
              <template v-if="activeCarrier(drawerNode, key)">
                <b class="sw-row-ms" :class="latencyClass(activeCarrier(drawerNode, key)?.avg_ms)">{{ fmtLatency(activeCarrier(drawerNode, key)?.avg_ms) }}</b>
                <span class="sw-row-loss" :class="lossClass(activeCarrier(drawerNode, key)?.rolling_loss_5m_percent ?? activeCarrier(drawerNode, key)?.loss_percent)">
                  {{ fmtLoss(activeCarrier(drawerNode, key)?.loss_percent) }}
                </span>
              </template>
              <template v-else>
                <b class="sw-row-ms">—</b>
                <span class="sw-row-loss">—</span>
              </template>
            </div>
          </div>
        </div>

        <nav class="range-picker">
          <button
            v-for="range in ['1h', '6h', '24h', '7d', '30d']"
            :key="range"
            :aria-pressed="(ranges[drawerNode.id] || '24h') === range"
            @click="loadHistory(drawerNode.id, range)"
          >
            {{ range }}
          </button>
        </nav>

        <div v-if="charts[drawerNode.id]" class="drawer-charts-grid">
          <MetricChart :title="t('statusCpuChart', { range: ranges[drawerNode.id] || '24h' })" :timestamps="charts[drawerNode.id].times" :series="[charts[drawerNode.id].usage[0]]" :max-cap="100" :format-value="fmtPctVal" />
          <MetricChart :title="t('statusRamChart', { range: ranges[drawerNode.id] || '24h' })" :timestamps="charts[drawerNode.id].times" :series="[charts[drawerNode.id].usage[1]]" :max-cap="100" :format-value="fmtPctVal" />
          <MetricChart :title="t('statusNetworkChart', { range: ranges[drawerNode.id] || '24h' })" :timestamps="charts[drawerNode.id].times" :series="charts[drawerNode.id].rates" :format-value="(v) => fmtRate(v, true)" />
          <MetricChart :title="t('chartDiskIoTitle', { range: ranges[drawerNode.id] || '24h' })" :timestamps="charts[drawerNode.id].times" :series="charts[drawerNode.id].io" :format-value="(v) => fmtRate(v, true)" />
          <template v-if="drawerNode.sanwang && charts[drawerNode.id].carriers.timestamps.length">
            <MetricChart :title="t('statusLatencyChartCity', { city: activeSanwangCityLabel, range: ranges[drawerNode.id] || '24h' })" :timestamps="charts[drawerNode.id].carriers.timestamps" :series="charts[drawerNode.id].carriers.latencySeries" :format-value="fmtMsVal" />
            <MetricChart :title="t('statusLossChartCity', { city: activeSanwangCityLabel, range: ranges[drawerNode.id] || '24h' })" :timestamps="charts[drawerNode.id].carriers.timestamps" :series="charts[drawerNode.id].carriers.lossSeries" :fixed-max="100" :format-value="fmtPctVal" />
          </template>
        </div>
      </template>
    </NodeDrawer>
  </main>
</template>
