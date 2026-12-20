<script setup lang="ts">
import RegionMap from './RegionMap.vue'
import { computed, h, onUnmounted, onMounted, ref } from 'vue'
import {
  formatDuration,
  formatError,
  formatExpiry,
  translate,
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
const error = ref('')
const loading = ref(true)
const activeNodeId = ref<string | null>(null)
const sanwangHistory = ref<Record<string, SanwangSeries>>({})

function syncStatusNodeQuery(id: string | null) {
  const url = new URL(window.location.href)
  if (id) url.searchParams.set('node', id)
  else url.searchParams.delete('node')
  window.history.replaceState({}, '', url.toString())
}

const activeNode = computed(() =>
  activeNodeId.value ? sortedNodes.value.find((n) => n.id === activeNodeId.value) ?? null : null,
)
const activeNodeIndex = computed(() =>
  activeNodeId.value ? sortedNodes.value.findIndex((n) => n.id === activeNodeId.value) : -1,
)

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
  return getNodeSanwangVer(n.id)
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
  if (getNodeSanwangVer(n.id) === 'v6') {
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

const sortedNodes = computed(() => {
  if (!data.value) return []
  const q = statusQuery.value.trim().toLowerCase()
  const list = q
    ? data.value.nodes.filter((n) =>
        [n.name, n.id, n.region, n.provider ?? '', n.group_name]
          .join(' ')
          .toLowerCase()
          .includes(q),
      )
    : data.value.nodes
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
      if (activeNodeId.value !== id || generations.get(id) !== generation) return
      if (kind === 'metrics') resources.value[id] = body?.points ?? []
      else sanwangHistory.value[id] = body
    }),
  )
}

function openDrawer(id: string) {
  activeNodeId.value = id
  syncStatusNodeQuery(id)
  void loadHistory(id)
}

function closeDrawer() {
  activeNodeId.value = null
  syncStatusNodeQuery(null)
}

function stepDrawer(delta: -1 | 1) {
  const list = sortedNodes.value
  if (!list.length) return
  const idx = activeNodeIndex.value
  const nextIdx = idx < 0 ? 0 : (idx + delta + list.length) % list.length
  const target = list[nextIdx]
  if (target) openDrawer(target.id)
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

function buildSanwangChart(series: SanwangSeries | undefined, ver: SanwangIpVer = 'v4') {
  if (!series) return { timestamps: [] as number[], latencySeries: [], lossSeries: [] }
  const useV6 = ver === 'v6'
  const ctArr = useV6 ? (series.ct_v6 ?? []) : series.ct
  const cuArr = useV6 ? (series.cu_v6 ?? []) : series.cu
  const cmArr = useV6 ? (series.cm_v6 ?? []) : series.cm
  const tsSet = new Set<number>()
  for (const p of [...ctArr, ...cuArr, ...cmArr]) tsSet.add(p.ts)
  const timestamps = Array.from(tsSet).sort((a, b) => a - b)
  const pickVal = (arr: SanwangPoint[], key: 'avg_ms' | 'loss_percent') => {
    const map = new Map<number, number | null>()
    for (const p of arr) {
      const v = key === 'avg_ms' ? p.avg_ms : p.loss_percent
      map.set(p.ts, v)
    }
    return timestamps.map((t) => map.get(t) ?? null)
  }
  return {
    timestamps,
    latencySeries: [
      { label: t('carrierCtMs'), color: '#22c55e', values: pickVal(ctArr, 'avg_ms') },
      { label: t('carrierCuMs'), color: '#60a5fa', values: pickVal(cuArr, 'avg_ms') },
      { label: t('carrierCmMs'), color: '#f59e0b', values: pickVal(cmArr, 'avg_ms') },
    ],
    lossSeries: [
      { label: t('carrierCtLoss'), color: '#22c55e', values: pickVal(ctArr, 'loss_percent') },
      { label: t('carrierCuLoss'), color: '#60a5fa', values: pickVal(cuArr, 'loss_percent') },
      { label: t('carrierCmLoss'), color: '#f59e0b', values: pickVal(cmArr, 'loss_percent') },
    ],
  }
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
    if (activeNodeId.value) {
      if (next.nodes.some((n) => n.id === activeNodeId.value)) void loadHistory(activeNodeId.value)
      else closeDrawer()
    } else {
      const deepId = new URLSearchParams(window.location.search).get('node')
      if (deepId && next.nodes.some((n) => n.id === deepId)) {
        openDrawer(deepId)
      }
    }
  } catch (e) {
    error.value = formatError(props.lang, e, 'statusLoadFailed')
  } finally {
    loading.value = false
  }
}

function onKeySlash(e: KeyboardEvent) {
  if (e.key === 'Escape' && activeNodeId.value) {
    closeDrawer()
    return
  }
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
      <div v-if="data" class="overview">
        <span
          >{{ t('statusOnline') }}
          <b>{{ data.summary.online_nodes }}/{{ data.summary.total_nodes }}</b></span
        >
        <span
          >{{ t('avgCpu') }} <b>{{ percent(data.summary.avg_cpu_percent) }}</b></span
        >
        <span
          >{{ t('avgRam') }} <b>{{ percent(data.summary.avg_mem_percent) }}</b></span
        >
        <span
          >{{ t('statusMonthly') }}
          <b>{{ fmtBytes(data.summary.total_monthly_traffic_bytes, true) }}</b></span
        >
        <span v-if="data.summary.remaining_value_by_currency && Object.keys(data.summary.remaining_value_by_currency).length"
          >{{ t('remainingTotalLabel') }}
          <b>{{ formatCurrencyMap(data.summary.remaining_value_by_currency) }}</b></span
        >
        <span v-if="data.summary.monthly_cost_by_currency && Object.keys(data.summary.monthly_cost_by_currency).length"
          >{{ t('monthlyCost') }}
          <b>{{ formatCurrencyMap(data.summary.monthly_cost_by_currency) }}</b></span
        >
      </div>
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

      <div v-if="!sortedNodes.length" class="panel empty">
        <strong>{{ t('statusNoPublicNodes') }}</strong>
      </div>

      <template v-else>
        <section class="fleet">
          <div class="fleet-head">
            <h2>{{ t('statusNodesHeading') }}</h2>
            <span>{{ t('statusDirection') }} · {{ activeSanwangMode }}</span>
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
              <button :aria-pressed="!mapVisible" @click="mapVisible = false">{{ t('statusListBtn') }}</button>
              <button :aria-pressed="mapVisible" @click="mapVisible = true">{{ t('statusMapBtn') }}</button>
            </nav>
            <span class="totals"
              >↑ {{ fmtRate(data.summary.total_tx_bps, true) }}　↓
              {{ fmtRate(data.summary.total_rx_bps, true) }}</span
            >
          </div>
          <RegionMap v-if="mapVisible" :nodes="sortedNodes" :zh="isZh" :warning="thresholds.disk_warn_percent" />
          <article v-show="!mapVisible" v-for="n in sortedNodes" :key="n.id" :class="anomalyClass(n)">
            <div
              class="node-line"
              role="button"
              tabindex="0"
              :aria-expanded="activeNodeId === n.id"
              @click="openDrawer(n.id)"
              @keydown.enter.self="openDrawer(n.id)"
              @keydown.space.self.prevent="openDrawer(n.id)"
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
                  [n.region, n.provider, n.group_name, stackBadge(n.ip_stack), n.in_maintenance ? t('inMaintenance') : ''].filter(Boolean).join(' · ') || statusText(n.status)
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
              <span class="carriers">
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
                    n.valuation?.remaining_value != null
                      ? t('remainingValueShort', {
                          val: fmtMoney(n.valuation.remaining_value, n.valuation.currency),
                        })
                      : fmtExpiry(n.days_until_expiry, true)
                  }}</b
                >
                <small v-if="n.valuation?.auto_renewed">{{ t('autoRenewedTag') }}</small>
                <small v-else>
                  <template v-if="n.valuation?.remaining_value != null && n.days_until_expiry != null">{{ fmtExpiry(n.days_until_expiry, true) }} · </template>{{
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
              <span class="chevron" aria-hidden="true">›</span>
            </div>
            <div class="availability">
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
          </article>
        </section>

        <!-- RIGHT-SIDE NODE DETAIL DRAWER -->
        <Transition name="drawer">
          <div v-if="activeNode" class="drawer-backdrop" @click.self="closeDrawer">
            <aside class="drawer-panel" role="dialog" aria-modal="true" :aria-label="activeNode.name">
              <header class="drawer-head">
                <div class="drawer-head-top">
                  <div class="drawer-head-title">
                    <div class="eyebrow">{{ activeNode.id }} · {{ statusText(activeNode.status) }}</div>
                    <h2>
                      <i class="status-dot" :class="statusDotClass(activeNode.status)" aria-hidden="true"></i>
                      {{ activeNode.name }}
                    </h2>
                    <p>
                      {{
                        [activeNode.region, activeNode.provider, activeNode.group_name, stackBadge(activeNode.ip_stack)]
                          .filter(Boolean)
                          .join(' · ')
                      }}
                    </p>
                  </div>
                  <div class="drawer-nav">
                    <button
                      type="button"
                      class="mini"
                      :disabled="sortedNodes.length < 2"
                      @click="stepDrawer(-1)"
                    >
                      ‹ {{ t('drawerPrevNode') }}
                    </button>
                    <span v-if="activeNodeIndex >= 0" class="drawer-idx">
                      {{ t('drawerIndexLabel', { cur: activeNodeIndex + 1, total: sortedNodes.length }) }}
                    </span>
                    <button
                      type="button"
                      class="mini"
                      :disabled="sortedNodes.length < 2"
                      @click="stepDrawer(1)"
                    >
                      {{ t('drawerNextNode') }} ›
                    </button>
                    <button type="button" class="drawer-close-btn" :aria-label="t('close')" @click="closeDrawer">
                      × {{ t('drawerCloseBtn') }}
                    </button>
                  </div>
                </div>
                <div class="drawer-head-controls">
                  <nav class="range-picker">
                    <button
                      v-for="range in ['1h', '6h', '24h', '7d', '30d']"
                      :key="range"
                      :aria-pressed="(ranges[activeNode.id] || '24h') === range"
                      @click="loadHistory(activeNode.id, range)"
                    >
                      {{ range }}
                    </button>
                  </nav>
                  <span v-if="activeNode.sanwang" class="sw-seg-inline" role="group">
                    <button
                      type="button"
                      :class="{ active: nodeVer(activeNode) === 'v4' }"
                      @click="switchNodeVer(activeNode, 'v4')"
                    >
                      {{ t('swShortV4') }}
                    </button>
                    <button
                      type="button"
                      :class="{ active: nodeVer(activeNode) === 'v6' }"
                      :disabled="!nodeHasV6(activeNode)"
                      :title="nodeHasV6(activeNode) ? t('labelIpv6') : t('swNoIpv6Tip')"
                      @click="switchNodeVer(activeNode, 'v6')"
                    >
                      {{ t('swShortV6') }}
                    </button>
                  </span>
                </div>
              </header>

              <div class="drawer-body">
                <div class="availability">
                  <small>{{ t('statusCoverage90d') }}</small>
                  <span class="days">
                    <i
                      v-for="(day, i) in days"
                      :key="day"
                      :class="activeNode.daily?.[i] == null ? '' : activeNode.daily[i] === 100 ? 'covered' : 'partial'"
                      :title="day + ' · ' + (activeNode.daily?.[i] == null ? t('statusNoData') : percent(activeNode.daily[i]))"
                    ></i>
                  </span>
                  <small>{{ t('statusToday') }} {{ percent(activeNode.daily?.[89] ?? null) }}</small>
                </div>

                <div class="facts">
                  <span>{{
                    [activeNode.region, activeNode.provider, activeNode.group_name, activeNode.os_name, activeNode.arch, activeNode.kernel]
                      .filter(Boolean)
                      .join(' · ')
                  }}</span>
                  <span
                    >{{ t('statusExpiry') }} {{ activeNode.expires_on || '—' }} ·
                    {{ fmtExpiry(activeNode.days_until_expiry) }}
                    <template v-if="activeNode.valuation?.auto_renewed"> · {{ t('autoRenewedTag') }}</template></span
                  >
                  <span v-if="activeNode.valuation">
                    {{ t('cycleTotalLabel', { val: fmtMoney(activeNode.valuation.price_amount, activeNode.valuation.currency) }) }}
                    <template v-if="activeNode.valuation.daily_cost != null">
                      · {{ t('dailyCostLabel', { val: fmtMoney(activeNode.valuation.daily_cost, activeNode.valuation.currency) }) }}</template
                    >
                    <template v-if="activeNode.valuation.monthly_cost > 0 && activeNode.mem_total_bytes">
                      · {{ t('unitCostRam', { val: fmtMoney(activeNode.valuation.monthly_cost / (activeNode.mem_total_bytes / 1073741824), activeNode.valuation.currency) }) }}</template
                    >
                    <template v-if="activeNode.valuation.monthly_cost > 0 && activeNode.monthly_traffic?.quota_bytes">
                      · {{ t('unitCostQuota', { val: fmtMoney(activeNode.valuation.monthly_cost / (activeNode.monthly_traffic.quota_bytes / 1099511627776), activeNode.valuation.currency) }) }}</template
                    >
                  </span>
                  <span v-if="activeNode.monthly_traffic?.quota_bytes">
                    {{ t('forecastRemaining', { val: fmtBytes(Math.max(0, activeNode.monthly_traffic.quota_bytes - activeNode.monthly_traffic.total_bytes)) }) }} ·
                    <template v-if="activeNode.monthly_traffic.daily_avg_bytes != null">
                      {{ t('forecastDailyAvg', { val: fmtBytes(activeNode.monthly_traffic.daily_avg_bytes) }) }}
                      <template v-if="activeNode.monthly_traffic.projected_exhaust_date">
                        · {{ activeNode.monthly_traffic.projected_exceeds_quota ? t('forecastWillExceed', { date: activeNode.monthly_traffic.projected_exhaust_date }) : t('forecastSafe', { date: activeNode.monthly_traffic.projected_exhaust_date }) }}</template
                      >
                    </template>
                    <template v-else>{{ t('forecastInsufficient') }}</template>
                  </span>
                  <span
                    >{{ t('statusSeen') }}
                    {{ activeNode.last_seen ? new Date(activeNode.last_seen).toLocaleString() : '—' }}</span
                  >
                  <span
                    >{{ t('colLoad') }} {{ activeNode.load_avg?.join(' / ') || '—' }} ·
                    {{ fmtUptime(activeNode.uptime_seconds) }}</span
                  >
                  <span v-if="activeNode.monthly_traffic"
                    >{{ t('statusMonthPrefix') }} ↑ {{ fmtBytes(activeNode.monthly_traffic.tx_bytes) }} ↓
                    {{ fmtBytes(activeNode.monthly_traffic.rx_bytes) }} · {{ fmtBytes(activeNode.monthly_traffic.total_bytes) }} /
                    {{ fmtBytes(activeNode.monthly_traffic.quota_bytes) }}
                    {{ percent(trafficPct(activeNode.monthly_traffic)) }}</span
                  >
                  <span v-for="d in activeNode.mounts" :key="d.mount_point"
                    >{{ d.mount_point }} · {{ fmtBytes(d.used_bytes) }} / {{ fmtBytes(d.total_bytes) }}</span
                  >
                </div>

                <div v-if="charts[activeNode.id]" class="histories">
                  <MetricChart
                    :title="t('statusCpuChart', { range: ranges[activeNode.id] || '24h' })"
                    :timestamps="charts[activeNode.id].times"
                    :series="[charts[activeNode.id].usage[0]]"
                    :fixed-max="100"
                    :format-value="fmtPctVal"
                  />
                  <MetricChart
                    :title="t('statusRamChart', { range: ranges[activeNode.id] || '24h' })"
                    :timestamps="charts[activeNode.id].times"
                    :series="[charts[activeNode.id].usage[1]]"
                    :fixed-max="100"
                    :format-value="fmtPctVal"
                  />
                  <MetricChart
                    :title="t('statusNetworkChart', { range: ranges[activeNode.id] || '24h' })"
                    :timestamps="charts[activeNode.id].times"
                    :series="charts[activeNode.id].rates"
                    :format-value="(v) => fmtRate(v, true)"
                  />
                  <MetricChart
                    :title="t('chartDiskIoTitle', { range: ranges[activeNode.id] || '24h' })"
                    :timestamps="charts[activeNode.id].times"
                    :series="charts[activeNode.id].io"
                    :format-value="(v) => fmtRate(v, true)"
                  />
                  <template v-if="activeNode.sanwang && charts[activeNode.id].carriers.timestamps.length">
                    <MetricChart
                      :title="t('statusLatencyChart', { range: ranges[activeNode.id] || '24h' })"
                      :timestamps="charts[activeNode.id].carriers.timestamps"
                      :series="charts[activeNode.id].carriers.latencySeries"
                      :format-value="fmtMsVal"
                    />
                    <MetricChart
                      :title="t('statusLossChart', { range: ranges[activeNode.id] || '24h' })"
                      :timestamps="charts[activeNode.id].carriers.timestamps"
                      :series="charts[activeNode.id].carriers.lossSeries"
                      :fixed-max="100"
                      :format-value="fmtPctVal"
                    />
                  </template>
                </div>
              </div>
            </aside>
          </div>
        </Transition>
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
  </main>
</template>
