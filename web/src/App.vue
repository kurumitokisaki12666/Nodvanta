<script setup lang="ts">
import {applyTheme,builtins,packs,loadThemes} from "./themes"
import { computed, onMounted, onUnmounted, ref } from 'vue'
import MetricChart from './components/MetricChart.vue'
import AlertsPanel from './components/AlertsPanel.vue'
import ChecksPanel from './components/ChecksPanel.vue'
import PublicStatusView from './components/PublicStatusView.vue'
import OtpPanel from "./components/OtpPanel.vue"
import ToolsPanel from './components/ToolsPanel.vue'
import LedgerPanel from './components/LedgerPanel.vue'
import {
  currentLang,
  formatAgo,
  formatDuration,
  formatError,
  formatExpiry,
  toggleCurrentLang,
  translate,
  translateAuditAction,
  translateAuditActor,
  translateAuditDetail,
  translateStatus,
  translateThemeName,
  type MessageKey,
} from './i18n'
import { computeValuation, fmtMoney, formatCurrencyMap, normalizeCycle } from './valuation'
import { getNodeSanwangVer, setAllNodesSanwangVer, setNodeSanwangVer, type SanwangIpVer } from './sanwangPref'

type Tab = 'nodes' | 'ledger' | 'checks' | 'alerts' | 'tools' | 'security' | 'backup'
type TimeRange = '1h' | '6h' | '24h' | '7d' | '30d'
type SortKey = 'name' | 'status' | 'cpu' | 'expiry' | 'cost'
type DiskMount = {
  mount_point: string
  device: string
  fs_type: string
  total_bytes: number
  used_bytes: number
}
type MonthlyTraffic = {
  period_start: string
  rx_bytes: number
  tx_bytes: number
  total_bytes: number
  rx_offset_bytes?: number
  tx_offset_bytes?: number
  total_offset_bytes?: number
  calibrated_rx_bytes?: number
  calibrated_tx_bytes?: number
  calibrated_total_bytes?: number
  daily_avg_bytes?: number | null
  projected_exceeds_quota?: boolean | null
  projected_exhaust_date?: string | null
}
type Meta = {
  name: string
  group_name: string
  tags: string[]
  region: string
  provider: string
  price_amount: number | null
  currency: string
  billing_cycle: string
  expires_on: string | null
  traffic_quota_bytes: number | null
  traffic_reset_day: number | null
  traffic_mode?: string
  sort_order?: number
  maintenance_until?: string | null
  notes: string
  public: boolean
}
type Telemetry = {
  hostname: string
  os_name: string
  cpu_percent: number
  memory_total_bytes: number
  memory_used_bytes: number
  disk_total_bytes: number
  disk_used_bytes: number
  network_rx_bytes: number
  network_tx_bytes: number
  uptime_seconds: number
  cpu_cores?: number[]
  load_avg?: [number, number, number] | null
  swap_total_bytes?: number
  swap_used_bytes?: number
  disks?: DiskMount[]
  network_rx_bps?: number
  network_tx_bps?: number
  disk_read_bps?: number
  disk_write_bps?: number
  process_count?: number
  temperature_celsius?: number | null
  ipv4?: string | null
  ipv6?: string | null
  kernel_version?: string
  arch?: string
  agent_version?: string
  containers?: { id: string; name: string; status: string; cpu_percent: number; mem_usage: string }[]
  sanwang?: {
    ct?: { avg_ms: number | null; loss_percent: number; target: string } | null
    cu?: { avg_ms: number | null; loss_percent: number; target: string } | null
    cm?: { avg_ms: number | null; loss_percent: number; target: string } | null
    ct_v6?: { avg_ms: number | null; loss_percent: number; target: string } | null
    cu_v6?: { avg_ms: number | null; loss_percent: number; target: string } | null
    cm_v6?: { avg_ms: number | null; loss_percent: number; target: string } | null
    mode?: string
    available?: boolean
    error?: string | null
    v6_available?: boolean
    v6_error?: string | null
  } | null
}
type Node = {
  id: string
  metadata: Meta
  telemetry: null | Telemetry
  last_seen: string | null
  monthly_traffic?: MonthlyTraffic | null
  status?: string
}
type AlertSummary = { active_count: number; firing_count: number; acknowledged_count: number }
type MetricPoint = {
  io_read: number|null
  io_write: number|null
  ts: number
  cpu_percent: number
  cpu_max: number
  mem_used_bytes: number
  mem_total_bytes: number
  disk_used_bytes: number
  disk_total_bytes: number
  net_rx_bps: number
  net_tx_bps: number
}
type MetricsSeries = {
  node_id: string
  range: string
  bucket_seconds: number
  points: MetricPoint[]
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
type SessionInfo = {
  id: string
  created_at: string
  expires_at: string
  ip_address: string
  user_agent: string
  current: boolean
}
type AuditEntry = {
  id: number
  created_at: string
  actor: string
  action: string
  target: string
  ip_address: string
  detail: string
}
type ImportResult = {
  created_nodes: number
  updated_nodes: number
  settings_imported: number
  nodes_needing_token_rotation: string[]
}

const emptyMeta = (): Meta => ({
  name: '',
  group_name: '',
  tags: [],
  region: '',
  provider: '',
  price_amount: null,
  currency: 'USD',
  billing_cycle: 'monthly',
  expires_on: null,
  traffic_quota_bytes: null,
  traffic_reset_day: null,
  traffic_mode: 'both',
  sort_order: 0,
  maintenance_until: null,
  notes: '',
  public: false,
})

const tab = ref<Tab>('nodes')
const isPublicStatusRoute = ref(window.location.pathname === '/status')
const lang = currentLang
const theme = ref<string>(
  builtins.includes(localStorage.getItem('nodvanta_theme') || '')
    ? (localStorage.getItem('nodvanta_theme') as string)
    : 'dark',
)
const t = (key: MessageKey, params?: Record<string, string | number>) =>
  translate(lang.value, key, params)

function toggleLang() {
  toggleCurrentLang()
}

function setTheme(next: string) {
  theme.value = next
  localStorage.setItem('nodvanta_theme', next)
  applyTheme(next)
}

function toggleTheme() {
  const keys = [...builtins, ...packs.value.map((p) => p.name)]
  setTheme(keys[(keys.indexOf(theme.value) + 1) % keys.length])
}

const themeButtonLabel = computed(() => translateThemeName(lang.value, theme.value))

const barClass = (pctVal: number, isCpu = false) =>
  pctVal >= 90 ? 'danger' : pctVal >= 80 ? 'warn' : isCpu ? 'is-cpu' : ''

// Fleet filters, sorting & region view
const searchQuery = ref('')
const filterGroup = ref('')
const filterTag = ref('')
const sortBy = ref<SortKey>('name')
const regionView = ref(false)

const nodes = ref<Node[]>([])
const alertSummary = ref<AlertSummary>({ active_count: 0, firing_count: 0, acknowledged_count: 0 })
const sessions = ref<SessionInfo[]>([])
const auditLogs = ref<AuditEntry[]>([])
const csrf = ref('')
const loggedIn = ref(false)
const loginForm = ref({ username: 'admin', password: '',otp:'' })
const error = ref('')
const statusMsg = ref('')
const loading = ref(true)
const creating = ref(false)
const nodeId = ref('')
const metadata = ref<Meta>(emptyMeta())
const createdToken = ref('')
const enrollmentId = ref('')
const tagsText = ref('')
const editingId = ref<string | null>(null)
const now = ref(Date.now())

// v1.0.0 modal unit selectors, traffic calibration, batch selection & install generator
const quotaValue = ref<number | null>(null)
const quotaUnit = ref<'GB' | 'TB'>('GB')
const calMode = ref<'total' | 'split'>('total')
const calUnit = ref<'MB' | 'GB'>('GB')
const calTotalVal = ref<number | null>(null)
const calRxVal = ref<number | null>(null)
const calTxVal = ref<number | null>(null)
const calDirty = ref(false)
const maintenanceLocal = ref('')
const selectedBatchIds = ref<string[]>([])
const installOpts = ref({ disableRemote: false, ghProxy: '', iface: '' })

// Security tab state
const pwForm = ref({ current_password: '', new_password: '', confirm_password: '', revoke_other_sessions: true })
const pwBusy = ref(false)

// Backup tab state
const importJson = ref('')
const importBusy = ref(false)
const importResult = ref<ImportResult | null>(null)

// Node detail & charts state
const selectedNodeId = ref<string | null>(null)
const metricRange = ref<TimeRange>('1h')
const metricsSeries = ref<MetricsSeries | null>(null)
const metricsLoading = ref(false)

const selectedNode = computed(() => nodes.value.find(n => n.id === selectedNodeId.value) ?? null)
const chartTimestamps = computed(() => metricsSeries.value?.points.map(p => p.ts) ?? [])
const cpuChartSeries = computed(() => [
  { label: t('chartCpuUsageSeries'), color: '#83e5c0', values: metricsSeries.value?.points.map(p => p.cpu_percent) ?? [] },
])
const memChartSeries = computed(() => [
  {
    label: t('chartMemUsageSeries'),
    color: '#6bb8ff',
    values:
      metricsSeries.value?.points.map(p =>
        p.mem_total_bytes > 0 ? (p.mem_used_bytes / p.mem_total_bytes) * 100 : 0,
      ) ?? [],
  },
])
const ioSeries = computed(() => [
  { label: t('chartDiskReadSeries'), color: 'var(--accent)', values: metricsSeries.value?.points.map(p => p.io_read) ?? [] },
  { label: t('chartDiskWriteSeries'), color: 'var(--text-secondary)', values: metricsSeries.value?.points.map(p => p.io_write) ?? [] },
])
const diskChartSeries = computed(() => [
  {
    label: t('chartDiskUsageSeries'),
    color: '#f2b880',
    values:
      metricsSeries.value?.points.map(p =>
        p.disk_total_bytes > 0 ? (p.disk_used_bytes / p.disk_total_bytes) * 100 : 0,
      ) ?? [],
  },
])
const netChartSeries = computed(() => [
  { label: t('chartNetRxSeries'), color: '#83e5c0', values: metricsSeries.value?.points.map(p => p.net_rx_bps) ?? [] },
  { label: t('chartNetTxSeries'), color: '#c49bff', values: metricsSeries.value?.points.map(p => p.net_tx_bps) ?? [] },
])

const rate = (bps: number) => `${bytes(bps)}/s`
const pct = (v: number) => `${v.toFixed(1)}%`
const effectiveUsedBytes = (node: Node) =>
  node.monthly_traffic?.calibrated_total_bytes ?? node.monthly_traffic?.total_bytes ?? 0
const calibrationOffsetBytes = (node: Node) => {
  const mt = node.monthly_traffic
  if (!mt) return 0
  return (mt.total_offset_bytes ?? 0) + (mt.rx_offset_bytes ?? 0) + (mt.tx_offset_bytes ?? 0)
}
const trafficPercent = (node: Node) => {
  const quota = node.metadata.traffic_quota_bytes
  const used = effectiveUsedBytes(node)
  if (!quota || quota <= 0) return null
  return Math.min(100, (used / quota) * 100)
}
const nodeValuation = (node: Node) =>
  computeValuation(
    node.metadata.price_amount,
    node.metadata.currency,
    node.metadata.billing_cycle,
    node.metadata.expires_on,
  )
const isNodeInMaintenance = (node: Node) => {
  const until = node.metadata.maintenance_until
  if (!until) return false
  const ms = Date.parse(until)
  return !Number.isNaN(ms) && ms > now.value
}
const nodeIpStackLabel = (node: Node) => {
  const v4 = !!node.telemetry?.ipv4
  const v6 = !!node.telemetry?.ipv6
  if (v4 && v6) return t('stackDual')
  if (v4) return t('stackIpv4')
  if (v6) return t('stackIpv6')
  return ''
}

function syncAdminNodeQuery(id: string | null) {
  const url = new URL(window.location.href)
  if (id) url.searchParams.set('node', id)
  else url.searchParams.delete('node')
  window.history.replaceState({}, '', url.toString())
}

const selectedNodeIndex = computed(() =>
  selectedNodeId.value ? filteredNodes.value.findIndex(n => n.id === selectedNodeId.value) : -1,
)

async function openNodeDetail(node: Node) {
  selectedNodeId.value = node.id
  syncAdminNodeQuery(node.id)
  await loadNodeMetrics()
}

function closeNodeDetail() {
  selectedNodeId.value = null
  syncAdminNodeQuery(null)
}

function stepAdminNode(delta: -1 | 1) {
  const list = filteredNodes.value
  if (!list.length) return
  const idx = selectedNodeIndex.value
  const nextIdx = idx < 0 ? 0 : (idx + delta + list.length) % list.length
  const target = list[nextIdx]
  if (target) void openNodeDetail(target)
}

function onAdminKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape' && selectedNodeId.value && !creating.value && !createdToken.value) {
    closeNodeDetail()
  }
}

const sanwangSeries = ref<SanwangSeries | null>(null)

async function loadNodeMetrics() {
  if (!selectedNodeId.value || !loggedIn.value) return
  metricsLoading.value = true
  try {
    const swRange = metricRange.value
    const [r, swr] = await Promise.all([
      request(`/api/v1/nodes/${encodeURIComponent(selectedNodeId.value)}/metrics?range=${metricRange.value}`),
      request(`/api/v1/nodes/${encodeURIComponent(selectedNodeId.value)}/sanwang?range=${swRange}`),
    ])
    metricsSeries.value = (await r.json()) as MetricsSeries
    sanwangSeries.value = (await swr.json()) as SanwangSeries
  } catch (e) {
    error.value = formatError(lang.value, e)
  } finally {
    metricsLoading.value = false
  }
}

const nodeHasSanwangV6 = (node: Node) => {
  const sw = node.telemetry?.sanwang
  return Boolean(sw?.v6_available && (sw.ct_v6 || sw.cu_v6 || sw.cm_v6))
}
const nodeSwVer = (node: Node): SanwangIpVer => getNodeSanwangVer(node.id)
const switchNodeSwVer = (node: Node, ver: SanwangIpVer) => setNodeSanwangVer(node.id, ver)
const switchAllAdminSwVer = (ver: SanwangIpVer) =>
  setAllNodesSanwangVer(nodes.value.map(n => n.id), ver)

const sanwangChart = computed(() => {
  const s = sanwangSeries.value
  if (!s) return { timestamps: [] as number[], latency: [], loss: [] }
  const useV6 = selectedNodeId.value ? getNodeSanwangVer(selectedNodeId.value) === 'v6' : false
  const ctArr = useV6 ? (s.ct_v6 ?? []) : s.ct
  const cuArr = useV6 ? (s.cu_v6 ?? []) : s.cu
  const cmArr = useV6 ? (s.cm_v6 ?? []) : s.cm
  const tsSet = new Set<number>()
  for (const p of [...ctArr, ...cuArr, ...cmArr]) tsSet.add(p.ts)
  const timestamps = Array.from(tsSet).sort((a, b) => a - b)
  const pick = (arr: SanwangPoint[], key: 'avg_ms' | 'loss_percent') => {
    const m = new Map<number, number>()
    for (const p of arr) m.set(p.ts, key === 'avg_ms' ? (p.avg_ms ?? 0) : p.loss_percent)
    return timestamps.map(t => m.get(t) ?? 0)
  }
  return {
    timestamps,
    latency: [
      { label: t('carrierCtMs'), color: '#22c55e', values: pick(ctArr, 'avg_ms') },
      { label: t('carrierCuMs'), color: '#60a5fa', values: pick(cuArr, 'avg_ms') },
      { label: t('carrierCmMs'), color: '#f59e0b', values: pick(cmArr, 'avg_ms') },
    ],
    loss: [
      { label: t('carrierCtLoss'), color: '#22c55e', values: pick(ctArr, 'loss_percent') },
      { label: t('carrierCuLoss'), color: '#60a5fa', values: pick(cuArr, 'loss_percent') },
      { label: t('carrierCmLoss'), color: '#f59e0b', values: pick(cmArr, 'loss_percent') },
    ],
  }
})

const fmtMs = (v: number) => `${Math.round(v)} ms`
const fmtLossPct = (v: number) => `${v.toFixed(0)}%`
const fmtCarrierCell = (c?: { avg_ms: number | null; loss_percent: number } | null) => {
  if (!c) return '—'
  const ms = c.avg_ms != null ? `${Math.round(c.avg_ms)}ms` : '—'
  return `${ms}/${c.loss_percent.toFixed(0)}%`
}

function setMetricRange(range: TimeRange) {
  metricRange.value = range
  void loadNodeMetrics()
}

const online = (node: Node) =>
  node.status ? node.status === 'online' : !!node.last_seen && now.value - Date.parse(node.last_seen) < 90_000
const nodeStatusLabel = (node: Node) => {
  const s = node.status || (online(node) ? 'online' : node.last_seen ? 'offline' : 'pending')
  return translateStatus(lang.value, s)
}
const onlineCount = computed(() => nodes.value.filter(online).length)

function monthlyCost(meta: Meta): number {
  const p = meta.price_amount
  if (!p || !Number.isFinite(p) || p <= 0) return 0
  switch ((meta.billing_cycle || 'monthly').trim().toLowerCase()) {
    case 'daily': return p * 30
    case 'weekly': return p * 4.3333
    case 'quarterly': case '3m': return p / 3
    case 'semiannual': case 'semi-annual': case '6m': return p / 6
    case 'yearly': case 'annual': case 'annually': case '1y': case '12m': return p / 12
    case 'biennial': case '2y': case '24m': return p / 24
    case 'triennial': case '3y': case '36m': return p / 36
    default: return p
  }
}

function daysUntilExpiry(expiresOn: string | null): number | null {
  if (!expiresOn) return null
  const ms = Date.parse(`${expiresOn}T00:00:00Z`)
  if (Number.isNaN(ms)) return null
  const todayUtc = Date.UTC(new Date().getUTCFullYear(), new Date().getUTCMonth(), new Date().getUTCDate())
  return Math.round((ms - todayUtc) / 86_400_000)
}

const monthlyCostSummary = computed(() => {
  const totals: Record<string, number> = {}
  for (const n of nodes.value) {
    const val = nodeValuation(n)
    if (val && val.monthlyCost > 0) {
      totals[val.currency] = (totals[val.currency] ?? 0) + val.monthlyCost
    }
  }
  return formatCurrencyMap(totals)
})

const remainingValueSummary = computed(() => {
  const totals: Record<string, number> = {}
  for (const n of nodes.value) {
    const val = nodeValuation(n)
    if (val && val.remainingValue != null && val.remainingValue > 0) {
      totals[val.currency] = (totals[val.currency] ?? 0) + val.remainingValue
    }
  }
  return formatCurrencyMap(totals)
})

const unpricedNodeCount = computed(() =>
  nodes.value.filter(n => !n.metadata.price_amount || n.metadata.price_amount <= 0).length,
)

const upcomingRenewals = computed(() => {
  const items: string[] = []
  for (const n of nodes.value) {
    const val = nodeValuation(n)
    const days = val ? val.remainingDays : daysUntilExpiry(n.metadata.expires_on)
    if (days !== null && days >= 0 && days <= 7) {
      items.push(`${n.metadata.name || n.id} (${formatExpiry(lang.value, days)})`)
    }
  }
  return items
})

const allGroups = computed(() =>
  Array.from(new Set(nodes.value.map(n => n.metadata.group_name).filter(Boolean))).sort(),
)
const allTags = computed(() =>
  Array.from(new Set(nodes.value.flatMap(n => n.metadata.tags).filter(Boolean))).sort(),
)

const filteredNodes = computed(() => {
  const q = searchQuery.value.trim().toLowerCase()
  const list = nodes.value.filter(n => {
    if (filterGroup.value && n.metadata.group_name !== filterGroup.value) return false
    if (filterTag.value && !n.metadata.tags.includes(filterTag.value)) return false
    if (!q) return true
    const hay = [
      n.id,
      n.metadata.name,
      n.metadata.region,
      n.metadata.provider,
      n.metadata.group_name,
      ...n.metadata.tags,
    ]
      .join(' ')
      .toLowerCase()
    return hay.includes(q)
  })
  return [...list].sort((a, b) => {
    if (sortBy.value === 'cpu') {
      return (b.telemetry?.cpu_percent ?? -1) - (a.telemetry?.cpu_percent ?? -1)
    }
    if (sortBy.value === 'status') {
      return Number(online(b)) - Number(online(a))
    }
    if (sortBy.value === 'expiry') {
      return (daysUntilExpiry(a.metadata.expires_on) ?? 99999) - (daysUntilExpiry(b.metadata.expires_on) ?? 99999)
    }
    if (sortBy.value === 'cost') {
      return monthlyCost(b.metadata) - monthlyCost(a.metadata)
    }
    return (a.metadata.name || a.id).localeCompare(b.metadata.name || b.id)
  })
})

const nodesByRegion = computed(() => {
  const map = new Map<string, Node[]>()
  for (const n of filteredNodes.value) {
    const reg = n.metadata.region || 'Unassigned'
    const arr = map.get(reg) ?? []
    arr.push(n)
    map.set(reg, arr)
  }
  return Array.from(map.entries()).sort((a, b) => a[0].localeCompare(b[0]))
})
const cpuAverage = computed(() => {
  const values = nodes.value.filter(n => online(n) && n.telemetry).map(n => n.telemetry!.cpu_percent)
  return values.length ? (values.reduce((a, b) => a + b, 0) / values.length).toFixed(1) : '—'
})
const bytes = (n: number) => {
  if (!n) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.min(Math.floor(Math.log(n) / Math.log(1024)), 4)
  return `${(n / 1024 ** i).toFixed(i ? 1 : 0)} ${units[i]}`
}
const age = (iso: string | null) => {
  if (!iso) return t('never')
  const s = Math.max(0, Math.floor((now.value - Date.parse(iso)) / 1000))
  return formatAgo(lang.value, s)
}
const formatTime = (iso: string) => {
  const d = new Date(iso)
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString()
}

async function request(path: string, init: RequestInit = {}) {
  const headers = new Headers(init.headers)
  if (init.body) headers.set('Content-Type', 'application/json')
  if (csrf.value && init.method && init.method !== 'GET') headers.set('X-CSRF-Token', csrf.value)
  const r = await fetch(path, { ...init, headers, credentials: 'same-origin' })
  if (r.status === 401) {
    loggedIn.value = false
    csrf.value = ''
    createdToken.value = ''
    enrollmentId.value = ''
  }
  if (!r.ok) throw new Error(`Request failed (${r.status})`)
  return r
}

async function loadSession() {
  try {
    const r = await fetch('/api/v1/auth/me', { credentials: 'same-origin' })
    if (!r.ok) {
      loggedIn.value = false
      return
    }
    const data = (await r.json()) as { csrf_token: string }
    csrf.value = data.csrf_token
    loggedIn.value = true
    await refresh()
  } finally {
    loading.value = false
  }
}

async function login() {
  error.value = ''
  statusMsg.value = ''
  try {
    const r = await fetch('/api/v1/auth/login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(loginForm.value),
      credentials: 'same-origin',
    })
    if (!r.ok) {
      error.value = r.status === 429 ? t('errRateLimited') : t('loginFailed')
      return
    }
    const result = (await r.json()) as { csrf_token: string }
    csrf.value = result.csrf_token
    loggedIn.value = true
    loginForm.value.password = ''
    loginForm.value.otp = ''
    await refresh()
  } catch (e) {
    error.value = formatError(lang.value, e, 'loginFailed')
  }
}

async function logout() {
  try {
    await request('/api/v1/auth/logout', { method: 'POST' })
  } finally {
    loggedIn.value = false
    csrf.value = ''
    createdToken.value = ''
    enrollmentId.value = ''
    nodes.value = []
    sessions.value = []
    auditLogs.value = []
  }
}

async function refresh() {
  if (!loggedIn.value) return
  try {
    const [nr, ar] = await Promise.all([request('/api/v1/nodes'), request('/api/v1/alerts/summary')])
    nodes.value = (await nr.json()) as Node[]
    alertSummary.value = (await ar.json()) as AlertSummary
    if (tab.value === 'security') {
      await loadSecurityData()
    } else if (tab.value === 'nodes' && selectedNodeId.value) {
      await loadNodeMetrics()
    } else if (tab.value === 'nodes' && !selectedNodeId.value) {
      const deepId = new URLSearchParams(window.location.search).get('node')
      if (deepId) {
        const match = nodes.value.find(n => n.id === deepId)
        if (match) {
          selectedNodeId.value = match.id
          await loadNodeMetrics()
        }
      }
    }
    error.value = ''
  } catch (e) {
    error.value = formatError(lang.value, e, 'errNetwork')
  } finally {
    loading.value = false
  }
}

async function loadSecurityData() {
  try {
    const [sr, ar] = await Promise.all([
      request('/api/v1/auth/sessions'),
      request('/api/v1/audit-logs?limit=100'),
    ])
    sessions.value = (await sr.json()) as SessionInfo[]
    auditLogs.value = (await ar.json()) as AuditEntry[]
  } catch (e) {
    error.value = e instanceof Error ? e.message : 'Failed to load security data'
  }
}

function switchTab(next: Tab) {
  tab.value = next
  if (next !== 'nodes') {
    closeNodeDetail()
  }
  error.value = ''
  statusMsg.value = ''
  if (next === 'security') {
    void loadSecurityData()
  }
}

function openCreateNode() {
  editingId.value = null
  nodeId.value = ''
  metadata.value = emptyMeta()
  tagsText.value = ''
  quotaValue.value = null
  quotaUnit.value = 'GB'
  calMode.value = 'total'
  calUnit.value = 'GB'
  calTotalVal.value = null
  calRxVal.value = null
  calTxVal.value = null
  calDirty.value = false
  maintenanceLocal.value = ''
  creating.value = true
}

function toBytesUnit(val: number | null, unit: 'MB' | 'GB' | 'TB'): number {
  if (val == null || !Number.isFinite(val) || val <= 0) return 0
  const mult = unit === 'TB' ? 1024 ** 4 : unit === 'GB' ? 1024 ** 3 : 1024 ** 2
  return Math.round(val * mult)
}

async function createNode() {
  error.value = ''
  const quotaBytes = quotaValue.value && quotaValue.value > 0 ? toBytesUnit(quotaValue.value, quotaUnit.value) : null
  const maintIso = maintenanceLocal.value ? new Date(maintenanceLocal.value).toISOString() : null
  const payload = {
    ...metadata.value,
    billing_cycle: normalizeCycle(metadata.value.billing_cycle),
    traffic_quota_bytes: quotaBytes,
    traffic_mode: metadata.value.traffic_mode || 'both',
    maintenance_until: maintIso,
    tags: tagsText.value
      .split(',')
      .map(tag => tag.trim())
      .filter(Boolean),
    expires_on: metadata.value.expires_on || null,
  }
  try {
    const targetId = editingId.value || nodeId.value
    if (editingId.value) {
      await request(`/api/v1/nodes/${encodeURIComponent(editingId.value)}`, {
        method: 'PUT',
        body: JSON.stringify(payload),
      })
    } else {
      const r = await request('/api/v1/nodes', {
        method: 'POST',
        body: JSON.stringify({ id: nodeId.value, metadata: payload }),
      })
      const result = (await r.json()) as { token: string }
      enrollmentId.value = nodeId.value
      createdToken.value = result.token
    }
    const hasCalInput =
      calDirty.value ||
      (calMode.value === 'total' && (calTotalVal.value ?? 0) > 0) ||
      (calMode.value === 'split' && ((calRxVal.value ?? 0) > 0 || (calTxVal.value ?? 0) > 0))
    if (hasCalInput && targetId) {
      const calPayload =
        calMode.value === 'total'
          ? { rx_offset_bytes: 0, tx_offset_bytes: 0, total_offset_bytes: toBytesUnit(calTotalVal.value, calUnit.value) }
          : {
              rx_offset_bytes: toBytesUnit(calRxVal.value, calUnit.value),
              tx_offset_bytes: toBytesUnit(calTxVal.value, calUnit.value),
              total_offset_bytes: 0,
            }
      await request(`/api/v1/nodes/${encodeURIComponent(targetId)}/traffic-calibration`, {
        method: 'PUT',
        body: JSON.stringify(calPayload),
      })
    }
    creating.value = false
    nodeId.value = ''
    editingId.value = null
    metadata.value = emptyMeta()
    tagsText.value = ''
    calDirty.value = false
    await refresh()
  } catch (e) {
    error.value = formatError(lang.value, e)
  }
}

function editNode(node: Node) {
  editingId.value = node.id
  nodeId.value = node.id
  metadata.value = {
    ...emptyMeta(),
    ...node.metadata,
    billing_cycle: normalizeCycle(node.metadata.billing_cycle),
    traffic_mode: node.metadata.traffic_mode || 'both',
    expires_on: node.metadata.expires_on || null,
  }
  tagsText.value = node.metadata.tags.join(', ')
  const qb = node.metadata.traffic_quota_bytes
  if (qb && qb > 0) {
    if (qb >= 1024 ** 4 && qb % 1024 ** 4 === 0) {
      quotaUnit.value = 'TB'
      quotaValue.value = Number((qb / 1024 ** 4).toFixed(2))
    } else {
      quotaUnit.value = 'GB'
      quotaValue.value = Number((qb / 1024 ** 3).toFixed(2))
    }
  } else {
    quotaUnit.value = 'GB'
    quotaValue.value = null
  }
  const mt = node.monthly_traffic
  const rxOff = mt?.rx_offset_bytes ?? 0
  const txOff = mt?.tx_offset_bytes ?? 0
  const totOff = mt?.total_offset_bytes ?? 0
  calUnit.value = 'GB'
  if (rxOff > 0 || txOff > 0) {
    calMode.value = 'split'
    calRxVal.value = Number((rxOff / 1024 ** 3).toFixed(2))
    calTxVal.value = Number((txOff / 1024 ** 3).toFixed(2))
    calTotalVal.value = null
  } else {
    calMode.value = 'total'
    calTotalVal.value = totOff > 0 ? Number((totOff / 1024 ** 3).toFixed(2)) : null
    calRxVal.value = null
    calTxVal.value = null
  }
  calDirty.value = false
  if (node.metadata.maintenance_until) {
    const d = new Date(node.metadata.maintenance_until)
    maintenanceLocal.value = Number.isNaN(d.getTime())
      ? ''
      : new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 16)
  } else {
    maintenanceLocal.value = ''
  }
  creating.value = true
}

async function clearCalibration() {
  calTotalVal.value = 0
  calRxVal.value = 0
  calTxVal.value = 0
  calDirty.value = true
  if (!editingId.value) return
  try {
    await request(`/api/v1/nodes/${encodeURIComponent(editingId.value)}/traffic-calibration`, {
      method: 'PUT',
      body: JSON.stringify({ rx_offset_bytes: 0, tx_offset_bytes: 0, total_offset_bytes: 0 }),
    })
    statusMsg.value = t('calibrationSavedMsg')
    calDirty.value = false
    await refresh()
  } catch (e) {
    error.value = formatError(lang.value, e)
  }
}

function toggleBatchSelect(id: string) {
  const idx = selectedBatchIds.value.indexOf(id)
  if (idx >= 0) selectedBatchIds.value.splice(idx, 1)
  else selectedBatchIds.value.push(id)
}

async function batchDeleteSelected() {
  if (!selectedBatchIds.value.length) return
  if (!window.confirm(t('confirmBatchDelete', { n: selectedBatchIds.value.length }))) return
  try {
    const r = await request('/api/v1/nodes/batch-delete', {
      method: 'POST',
      body: JSON.stringify({ ids: selectedBatchIds.value }),
    })
    const res = (await r.json()) as { deleted: number }
    statusMsg.value = t('batchDeletedMsg', { n: res.deleted })
    selectedBatchIds.value = []
    await refresh()
  } catch (e) {
    error.value = formatError(lang.value, e)
  }
}

async function removeNode(node: Node) {
  if (!window.confirm(t('confirmDeleteNode', { id: node.id }))) return
  try {
    await request(`/api/v1/nodes/${encodeURIComponent(node.id)}`, { method: 'DELETE' })
    await refresh()
  } catch (e) {
    error.value = formatError(lang.value, e)
  }
}

async function rotate(node: Node) {
  try {
    const r = await request(`/api/v1/nodes/${encodeURIComponent(node.id)}/token/rotate`, {
      method: 'POST',
    })
    const result = (await r.json()) as { token: string }
    enrollmentId.value = node.id
    createdToken.value = result.token
  } catch (e) {
    error.value = formatError(lang.value, e)
  }
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    statusMsg.value = t('copied')
  } catch {
    error.value = t('clipboardUnavailable')
  }
}

const installScriptCommand = computed(() => {
  const rawUrl = 'https://raw.githubusercontent.com/kurumitokisaki12666/Nodvanta/main/scripts/install-agent.sh'
  const proxy = installOpts.value.ghProxy.trim().replace(/\/+$/, '')
  const scriptUrl = proxy ? `${proxy}/${rawUrl}` : rawUrl
  const extras: string[] = []
  if (installOpts.value.disableRemote) extras.push("NODVANTA_DISABLE_TASKS='true'")
  if (installOpts.value.iface.trim()) extras.push(`NODVANTA_NET_IFACE='${installOpts.value.iface.trim()}'`)
  if (proxy) extras.push(`NODVANTA_GITHUB_PROXY='${proxy}'`)
  const extraPart = extras.length ? ` ${extras.join(' ')}` : ''
  return `curl -fsSLg ${scriptUrl} | sudo env NODVANTA_SERVER='${window.location.origin}' NODVANTA_NODE_ID='${enrollmentId.value || 'your-node-id'}' NODVANTA_NODE_TOKEN='${createdToken.value}'${extraPart} sh`
})

const binaryRunCommand = computed(
  () =>
    `NODVANTA_SERVER='${window.location.origin}' NODVANTA_NODE_ID='${enrollmentId.value || 'your-node-id'}' NODVANTA_NODE_TOKEN='${createdToken.value}' /usr/local/bin/nodvanta-agent`,
)

async function submitPasswordChange() {
  error.value = ''
  statusMsg.value = ''
  if (pwForm.value.new_password !== pwForm.value.confirm_password) {
    error.value = t('pwMismatchErr')
    return
  }
  pwBusy.value = true
  try {
    await request('/api/v1/auth/password', {
      method: 'POST',
      body: JSON.stringify({
        current_password: pwForm.value.current_password,
        new_password: pwForm.value.new_password,
        revoke_other_sessions: pwForm.value.revoke_other_sessions,
      }),
    })
    pwForm.value = { current_password: '', new_password: '', confirm_password: '', revoke_other_sessions: true }
    statusMsg.value = t('pwUpdatedMsg')
    await loadSecurityData()
  } catch (e) {
    error.value = formatError(lang.value, e)
  } finally {
    pwBusy.value = false
  }
}

async function revokeSession(s: SessionInfo) {
  if (!window.confirm(s.current ? t('confirmRevokeCurrent') : t('confirmRevokeSession', { id: s.id }))) return
  try {
    await request(`/api/v1/auth/sessions/${encodeURIComponent(s.id)}`, { method: 'DELETE' })
    if (s.current) {
      loggedIn.value = false
      csrf.value = ''
    } else {
      await loadSecurityData()
    }
  } catch (e) {
    error.value = formatError(lang.value, e)
  }
}

async function exportBackup() {
  error.value = ''
  statusMsg.value = ''
  try {
    const r = await request('/api/v1/backup/export')
    const data = await r.text()
    const blob = new Blob([data], { type: 'application/json' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `nodvanta-backup-${new Date().toISOString().slice(0, 10)}.json`
    a.click()
    URL.revokeObjectURL(url)
    statusMsg.value = t('exportSuccessMsg')
  } catch (e) {
    error.value = formatError(lang.value, e)
  }
}

function handleFileUpload(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  const reader = new FileReader()
  reader.onload = () => {
    importJson.value = typeof reader.result === 'string' ? reader.result : ''
  }
  reader.readAsText(file)
}

async function submitImport() {
  error.value = ''
  statusMsg.value = ''
  importResult.value = null
  if (!importJson.value.trim()) {
    error.value = t('importEmptyErr')
    return
  }
  importBusy.value = true
  try {
    JSON.parse(importJson.value)
    const r = await request('/api/v1/backup/import', {
      method: 'POST',
      body: importJson.value,
    })
    importResult.value = (await r.json()) as ImportResult
    statusMsg.value = t('importDoneMsg', {
      created: importResult.value.created_nodes,
      updated: importResult.value.updated_nodes,
    })
    await refresh()
  } catch (e) {
    error.value = formatError(lang.value, e)
  } finally {
    importBusy.value = false
  }
}

onMounted(() => {
  applyTheme(theme.value)
  void loadThemes().then(active=>{
    const saved=localStorage.getItem('nodvanta_theme')??''
    const keys=[...builtins,...packs.value.map(p=>p.name)]
    theme.value=keys.includes(saved)?saved:keys.includes(active)?active:'dark'
    applyTheme(theme.value)
  }).catch(()=>applyTheme(theme.value))
  if (isPublicStatusRoute.value) {
    loading.value = false
    return
  }
  void loadSession()
  window.addEventListener('keydown', onAdminKeydown)
  window.setInterval(() => {
    now.value = Date.now()
  }, 1000)
  window.setInterval(() => {
    void refresh()
  }, 15_000)
})

onUnmounted(() => {
  window.removeEventListener('keydown', onAdminKeydown)
})
</script>

<template>
  <PublicStatusView
    v-if="isPublicStatusRoute"
    :lang="lang"
    :theme="theme"
    @toggle-lang="toggleLang"
    @toggle-theme="toggleTheme"
  />

  <main v-else-if="!loggedIn" class="auth-page">
    <form class="auth-card" @submit.prevent="login">
      <p class="eyebrow">{{ t('adminEyebrow') }}</p>
      <h1>{{ t('signIn') }}</h1>
      <p class="hint">{{ t('loginHint') }}</p>
      <label>{{ t('username') }}<input v-model="loginForm.username" autocomplete="username" required /></label>
      <label>{{ t('password') }}<input v-model="loginForm.password" type="password" autocomplete="current-password" required minlength="12" /></label>
      <label>{{ t('totpOptionalLabel') }}<input v-model="loginForm.otp" inputmode="numeric" autocomplete="one-time-code" maxlength="6" /></label>
      <p v-if="error" class="error">{{ error }}</p>
      <button class="primary" :disabled="loading">{{ loading ? t('loading') : t('signIn') }}</button>
      <p class="hint recovery-note">{{ t('recoveryNote') }}</p>
    </form>
  </main>

  <main v-else class="shell">
    <aside class="rail">
      <div class="rail-icons">
        <button type="button" :class="{ active: tab === 'nodes' }" :title="t('nodes')" @click="switchTab('nodes')">▦</button>
        <button type="button" :class="{ active: tab === 'ledger' }" :title="t('ledger')" @click="switchTab('ledger')">¥</button>
        <button type="button" :class="{ active: tab === 'checks' }" :title="t('checks')" @click="switchTab('checks')">◎</button>
        <button type="button" :class="{ active: tab === 'alerts' }" :title="t('alerts')" @click="switchTab('alerts')">⚠</button>
        <button type="button" :class="{ active: tab === 'tools' }" :title="t('tools')" @click="switchTab('tools')">⚙</button>
        <button type="button" :class="{ active: tab === 'security' }" :title="t('security')" @click="switchTab('security')">⛨</button>
        <button type="button" :class="{ active: tab === 'backup' }" :title="t('backup')" @click="switchTab('backup')">⇪</button>
      </div>
    </aside>

    <section class="content">
      <header class="topbar">
        <div class="wordmark">{{ t('brandName') }} <span>{{ t('brandInfra') }}</span></div>
        <div class="top-nav">
          <button type="button" class="nav-pill" :class="{ active: tab === 'nodes' }" @click="switchTab('nodes')">{{ t('nodes') }}</button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'ledger' }" @click="switchTab('ledger')">{{ t('ledger') }}</button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'checks' }" @click="switchTab('checks')">{{ t('checks') }}</button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'alerts' }" @click="switchTab('alerts')">
            {{ t('alerts') }}<template v-if="alertSummary.active_count"> ({{ alertSummary.active_count }})</template>
          </button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'tools' }" @click="switchTab('tools')">{{ t('tools') }}</button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'security' }" @click="switchTab('security')">{{ t('security') }}</button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'backup' }" @click="switchTab('backup')">{{ t('backup') }}</button>
          <a class="nav-pill" href="/status" target="_blank" rel="noopener">{{ t('publicStatus') }} ↗</a>
          <button type="button" class="text-button" @click="toggleTheme">{{ themeButtonLabel }}</button>
          <button type="button" class="text-button" @click="toggleLang">{{ t('langSwitch') }}</button>
          <button type="button" class="text-button" @click="logout">{{ t('signOut') }}</button>
        </div>
      </header>

      <div v-if="upcomingRenewals.length" class="renewal-banner">
        {{ t('renewalBannerText', { items: upcomingRenewals.join(' · ') }) }}
      </div>

      <p v-if="error" class="notice">{{ error }}</p>
      <p v-if="statusMsg" class="notice ok">{{ statusMsg }}</p>

      <!-- NODES TAB -->
      <template v-if="tab === 'nodes'">
        <!-- FLEET LIST VIEW (stays mounted behind drawer so scroll position is preserved) -->
        <div class="page-head">
            <div>
              <h1>{{ t('nodes') }}</h1>
              <p>{{ t('overviewDesc') }}</p>
            </div>
            <button class="refresh" @click="refresh">↻ {{ t('refresh') }}</button>
          </div>

          <div class="summary-strip">
            <span class="summary-item">{{ t('currentlyOnline') }} <strong class="green">{{ onlineCount }}/{{ nodes.length }}</strong></span>
            <span class="summary-sep">·</span>
            <span class="summary-item">{{ t('avgCpu') }} <strong>{{ cpuAverage }}%</strong></span>
            <span class="summary-sep">·</span>
            <span class="summary-item">{{ t('activeAlerts') }} <strong :class="alertSummary.firing_count ? 'red' : ''">{{ alertSummary.active_count }}</strong></span>
            <span class="summary-sep">·</span>
            <span class="summary-item">{{ t('monthlyCost') }} <strong>{{ monthlyCostSummary }}</strong></span>
            <span class="summary-sep">·</span>
            <span class="summary-item">{{ t('remainingTotalLabel') }} <strong>{{ remainingValueSummary }}</strong></span>
            <template v-if="unpricedNodeCount > 0">
              <span class="summary-sep">·</span>
              <span class="summary-item"><small>{{ t('unpricedNodesTag', { n: unpricedNodeCount }) }}</small></span>
            </template>
          </div>

          <section class="panel">
            <div class="panel-head">
              <div>
                <div class="eyebrow">{{ t('yourFleet') }}</div>
                <h2>{{ t('nodes') }} <span>{{ filteredNodes.length }} / {{ nodes.length }}</span></h2>
              </div>
              <div class="panel-actions">
                <button
                  v-if="selectedBatchIds.length"
                  type="button"
                  class="mini danger"
                  @click="batchDeleteSelected"
                >
                  {{ t('batchDeleteBtn', { n: selectedBatchIds.length }) }}
                </button>
                <button type="button" class="nav-pill" @click="switchAllAdminSwVer('v4')">{{ t('swAllV4Btn') }}</button>
                <button type="button" class="nav-pill" @click="switchAllAdminSwVer('v6')">{{ t('swAllV6Btn') }}</button>
                <button type="button" class="nav-pill" @click="regionView = !regionView">
                  {{ regionView ? t('tableView') : t('regionView') }}
                </button>
                <button class="add" @click="openCreateNode">＋ {{ t('addNode') }}</button>
              </div>
            </div>

            <div v-if="nodes.length" class="filter-bar">
              <input v-model="searchQuery" :placeholder="t('searchPlaceholder')" />
              <select v-model="filterGroup">
                <option value="">{{ t('allGroups') }}</option>
                <option v-for="g in allGroups" :key="g" :value="g">{{ g }}</option>
              </select>
              <select v-model="filterTag">
                <option value="">{{ t('allTags') }}</option>
                <option v-for="tg in allTags" :key="tg" :value="tg">#{{ tg }}</option>
              </select>
              <select v-model="sortBy">
                <option value="name">{{ t('sortName') }}</option>
                <option value="status">{{ t('sortStatus') }}</option>
                <option value="cpu">{{ t('sortCpu') }}</option>
                <option value="expiry">{{ t('sortExpiry') }}</option>
                <option value="cost">{{ t('sortCost') }}</option>
              </select>
            </div>

            <div v-if="loading" class="empty">{{ t('loading') }}</div>
            <div v-else-if="!nodes.length" class="empty">
              <div class="empty-orbit">◉</div>
              <strong>{{ t('noNodes') }}</strong>
              <span>{{ t('noNodesHint') }}</span>
            </div>

            <!-- REGION VIEW -->
            <div v-else-if="regionView" class="region-grid">
              <article v-for="[region, list] in nodesByRegion" :key="region" class="region-card">
                <div class="region-head">
                  <strong>{{ region }}</strong>
                  <span>{{ t('onlineSummary', { online: list.filter(online).length, total: list.length }) }}</span>
                </div>
                <div v-for="node in list" :key="node.id" class="region-node" @click="openNodeDetail(node)">
                  <div>
                    <span class="status" :class="online(node) ? 'is-online' : 'is-offline'"><i></i></span>
                    <b>{{ node.metadata.name || node.id }}</b>
                  </div>
                  <small>{{ node.telemetry ? t('cpuShort', { val: node.telemetry.cpu_percent.toFixed(0) }) : '—' }}</small>
                </div>
              </article>
            </div>

            <!-- TABLE VIEW -->
            <div v-else class="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th></th>
                    <th>{{ t('colNode') }}</th>
                    <th>{{ t('colStatus') }}</th>
                    <th>{{ t('colCpu') }}</th>
                    <th>{{ t('colMemory') }}</th>
                    <th>{{ t('colStorage') }}</th>
                    <th>{{ t('colLoad') }}</th>
                    <th>{{ t('colNetwork') }}</th>
                    <th>{{ t('colTraffic') }}</th>
                    <th>{{ t('colExpiryCost') }}</th>
                    <th>{{ t('colActions') }}</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="node in filteredNodes" :key="node.id">
                    <td>
                      <input
                        type="checkbox"
                        :checked="selectedBatchIds.includes(node.id)"
                        @change="toggleBatchSelect(node.id)"
                      />
                    </td>
                    <td class="clickable-cell" @click="openNodeDetail(node)">
                      <span class="node-name">
                        {{ node.metadata.name || node.telemetry?.hostname || node.id }}
                        <small v-if="nodeIpStackLabel(node)"> · {{ nodeIpStackLabel(node) }}</small>
                        <small v-if="isNodeInMaintenance(node)" class="warn"> · {{ t('inMaintenance') }}</small>
                        <small>
                          {{ node.metadata.region || node.telemetry?.os_name || t('noHeartbeatYet') }} · {{ node.id }}
                          <template v-if="node.metadata.group_name"> · [{{ node.metadata.group_name }}]</template>
                        </small>
                        <small v-if="node.telemetry?.sanwang?.available === false && !node.telemetry?.sanwang?.v6_available" class="red">
                          {{ t('sanwangShortUnavailable', { reason: node.telemetry.sanwang.error || t('sanwangShortMissingCap') }) }}
                        </small>
                        <small v-else-if="node.telemetry?.sanwang" class="sw-inline-row" @click.stop>
                          <span class="sw-seg-inline" role="group" :aria-label="t('swSwitchAria', { name: node.metadata.name || node.id })">
                            <button
                              type="button"
                              :class="{ active: nodeSwVer(node) === 'v4' }"
                              @click.stop="switchNodeSwVer(node, 'v4')"
                            >
                              {{ t('swShortV4') }}
                            </button>
                            <button
                              type="button"
                              :class="{ active: nodeSwVer(node) === 'v6' }"
                              :disabled="!nodeHasSanwangV6(node)"
                              :title="nodeHasSanwangV6(node) ? t('labelIpv6') : t('swNoIpv6Tip')"
                              @click.stop="switchNodeSwVer(node, 'v6')"
                            >
                              {{ t('swShortV6') }}
                            </button>
                          </span>
                          <span v-if="nodeSwVer(node) === 'v6'">
                            <template v-if="nodeHasSanwangV6(node)">
                              {{ t('carrierCt') }} {{ fmtCarrierCell(node.telemetry.sanwang.ct_v6) }} · {{ t('carrierCu') }} {{ fmtCarrierCell(node.telemetry.sanwang.cu_v6) }} · {{ t('carrierCm') }} {{ fmtCarrierCell(node.telemetry.sanwang.cm_v6) }}
                            </template>
                            <template v-else>{{ t('carrierCt') }} — · {{ t('carrierCu') }} — · {{ t('carrierCm') }} —</template>
                          </span>
                          <span v-else>
                            <template v-if="node.telemetry.sanwang.available !== false">
                              {{ t('carrierCt') }} {{ fmtCarrierCell(node.telemetry.sanwang.ct) }} · {{ t('carrierCu') }} {{ fmtCarrierCell(node.telemetry.sanwang.cu) }} · {{ t('carrierCm') }} {{ fmtCarrierCell(node.telemetry.sanwang.cm) }}
                            </template>
                            <template v-else>{{ t('carrierCt') }} — · {{ t('carrierCu') }} — · {{ t('carrierCm') }} —</template>
                          </span>
                        </small>
                      </span>
                    </td>
                    <td>
                      <span class="status" :class="node.status === 'suspected' ? 'is-suspected' : online(node) ? 'is-online' : 'is-offline'">
                        <i></i>{{ nodeStatusLabel(node) }}
                      </span>
                    </td>
                    <td>
                      <template v-if="node.telemetry">
                        <div>{{ node.telemetry.cpu_percent.toFixed(1) }}%</div>
                        <div class="inline-bar"><div class="bar-fill" :class="barClass(node.telemetry.cpu_percent, true)" :style="{ width: `${Math.min(100, node.telemetry.cpu_percent)}%` }"></div></div>
                      </template>
                      <template v-else>—</template>
                    </td>
                    <td>
                      <template v-if="node.telemetry && node.telemetry.memory_total_bytes">
                        <div>{{ bytes(node.telemetry.memory_used_bytes) }} / {{ bytes(node.telemetry.memory_total_bytes) }}</div>
                        <div class="inline-bar"><div class="bar-fill" :class="barClass((node.telemetry.memory_used_bytes / node.telemetry.memory_total_bytes) * 100)" :style="{ width: `${Math.min(100, (node.telemetry.memory_used_bytes / node.telemetry.memory_total_bytes) * 100)}%` }"></div></div>
                      </template>
                      <template v-else>—</template>
                    </td>
                    <td>
                      <template v-if="node.telemetry && node.telemetry.disk_total_bytes">
                        <div>{{ bytes(node.telemetry.disk_used_bytes) }} / {{ bytes(node.telemetry.disk_total_bytes) }}</div>
                        <div class="inline-bar"><div class="bar-fill" :class="barClass((node.telemetry.disk_used_bytes / node.telemetry.disk_total_bytes) * 100)" :style="{ width: `${Math.min(100, (node.telemetry.disk_used_bytes / node.telemetry.disk_total_bytes) * 100)}%` }"></div></div>
                      </template>
                      <template v-else>—</template>
                    </td>
                    <td>{{ node.telemetry?.load_avg ? node.telemetry.load_avg[0].toFixed(2) : '—' }}</td>
                    <td>
                      <template v-if="node.telemetry">
                        ↓ {{ rate(node.telemetry.network_rx_bps ?? 0) }}<br />
                        <small>↑ {{ rate(node.telemetry.network_tx_bps ?? 0) }}</small>
                      </template>
                      <template v-else>—</template>
                    </td>
                    <td>
                      <div>
                        {{ bytes(effectiveUsedBytes(node)) }}
                        <small v-if="calibrationOffsetBytes(node) > 0"> · {{ t('calibrationBadge') }}</small>
                      </div>
                      <template v-if="node.metadata.traffic_quota_bytes">
                        <div class="quota-bar">
                          <div
                            class="quota-fill"
                            :class="{ warn: (trafficPercent(node) ?? 0) >= 80, danger: (trafficPercent(node) ?? 0) >= 95 }"
                            :style="{ width: `${trafficPercent(node) ?? 0}%` }"
                          ></div>
                        </div>
                        <small>/ {{ bytes(node.metadata.traffic_quota_bytes) }} ({{ trafficPercent(node)?.toFixed(0) }}%)</small>
                      </template>
                    </td>
                    <td>
                      <template v-if="nodeValuation(node)">
                        <div v-if="nodeValuation(node)!.remainingValue != null">
                          <span :class="(nodeValuation(node)!.remainingDays ?? 99) < 7 ? 'red' : ''">
                            {{
                              t('remainingValuePair', {
                                val: fmtMoney(nodeValuation(node)!.remainingValue!, nodeValuation(node)!.currency),
                                days: formatExpiry(lang, nodeValuation(node)!.remainingDays),
                              })
                            }}
                          </span>
                        </div>
                        <div v-else-if="nodeValuation(node)!.remainingDays !== null">
                          <span :class="(nodeValuation(node)!.remainingDays ?? 99) < 7 ? 'red' : ''">
                            {{ formatExpiry(lang, nodeValuation(node)!.remainingDays) }}
                          </span>
                        </div>
                        <small>
                          {{ fmtMoney(nodeValuation(node)!.monthlyCost, nodeValuation(node)!.currency) }}{{ t('perMonth') }}
                          <template v-if="nodeValuation(node)!.autoRenewed"> · {{ t('autoRenewedTag') }}</template>
                        </small>
                      </template>
                      <template v-else-if="daysUntilExpiry(node.metadata.expires_on) !== null">
                        <span :class="(daysUntilExpiry(node.metadata.expires_on) ?? 99) < 7 ? 'red' : ''">
                          {{ formatExpiry(lang, daysUntilExpiry(node.metadata.expires_on)) }}
                        </span>
                      </template>
                      <template v-else>—</template>
                    </td>
                    <td>
                      <button class="mini" @click="openNodeDetail(node)">{{ t('details') }}</button>
                      <button class="mini" @click="editNode(node)">{{ t('edit') }}</button>
                      <button class="mini" @click="rotate(node)">{{ t('rotate') }}</button>
                      <button class="mini danger" @click="removeNode(node)">{{ t('delete') }}</button>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </section>

        <!-- RIGHT-SIDE NODE DETAIL DRAWER -->
        <Transition name="drawer">
          <div v-if="selectedNode" class="drawer-backdrop" @click.self="closeNodeDetail">
            <aside class="drawer-panel" role="dialog" aria-modal="true" :aria-label="selectedNode.metadata.name || selectedNode.id">
              <header class="drawer-head">
                <div class="drawer-head-top">
                  <div class="drawer-head-title">
                    <div class="eyebrow">{{ t('nodeTelemetryEyebrow', { id: selectedNode.id }) }}</div>
                    <h2>{{ selectedNode.metadata.name || selectedNode.telemetry?.hostname || selectedNode.id }}</h2>
                    <p>
                      {{ selectedNode.telemetry?.os_name || t('noTelemetryYet') }}
                      <template v-if="selectedNode.telemetry?.kernel_version"> · {{ t('kernelLabel', { ver: selectedNode.telemetry.kernel_version }) }}</template>
                      <template v-if="selectedNode.telemetry?.arch"> ({{ selectedNode.telemetry.arch }})</template>
                      <template v-if="selectedNode.telemetry?.agent_version"> · {{ t('agentLabel', { ver: selectedNode.telemetry.agent_version }) }}</template>
                    </p>
                  </div>
                  <div class="drawer-nav">
                    <button
                      type="button"
                      class="mini"
                      :disabled="filteredNodes.length < 2"
                      @click="stepAdminNode(-1)"
                    >
                      ‹ {{ t('drawerPrevNode') }}
                    </button>
                    <span v-if="selectedNodeIndex >= 0" class="drawer-idx">
                      {{ t('drawerIndexLabel', { cur: selectedNodeIndex + 1, total: filteredNodes.length }) }}
                    </span>
                    <button
                      type="button"
                      class="mini"
                      :disabled="filteredNodes.length < 2"
                      @click="stepAdminNode(1)"
                    >
                      {{ t('drawerNextNode') }} ›
                    </button>
                    <button type="button" class="drawer-close-btn" :aria-label="t('close')" @click="closeNodeDetail">
                      × {{ t('drawerCloseBtn') }}
                    </button>
                  </div>
                </div>
                <div class="drawer-head-controls">
                  <div class="range-bar">
                    <button
                      v-for="r in (['1h', '6h', '24h', '7d', '30d'] as const)"
                      :key="r"
                      type="button"
                      class="nav-pill"
                      :class="{ active: metricRange === r }"
                      @click="setMetricRange(r)"
                    >
                      {{ r }}
                    </button>
                  </div>
                  <div class="drawer-nav">
                    <span v-if="selectedNode.telemetry?.sanwang" class="sw-seg-inline" role="group">
                      <button
                        type="button"
                        :class="{ active: nodeSwVer(selectedNode) === 'v4' }"
                        @click="switchNodeSwVer(selectedNode, 'v4')"
                      >
                        {{ t('swShortV4') }}
                      </button>
                      <button
                        type="button"
                        :class="{ active: nodeSwVer(selectedNode) === 'v6' }"
                        :disabled="!nodeHasSanwangV6(selectedNode)"
                        :title="nodeHasSanwangV6(selectedNode) ? t('labelIpv6') : t('swNoIpv6Tip')"
                        @click="switchNodeSwVer(selectedNode, 'v6')"
                      >
                        {{ t('swShortV6') }}
                      </button>
                    </span>
                    <button type="button" class="mini" :title="t('refresh')" @click="loadNodeMetrics">↻</button>
                  </div>
                </div>
              </header>

              <div class="drawer-body">
                <div class="detail-meta-grid">
                  <article class="stat-card">
                    <span>{{ t('cardStatusUptime') }}</span>
                    <strong :class="online(selectedNode) ? 'green' : ''">{{ nodeStatusLabel(selectedNode) }}</strong>
                    <small>
                      {{ selectedNode.telemetry ? formatDuration(lang, selectedNode.telemetry.uptime_seconds) : '—' }}
                      · {{ age(selectedNode.last_seen) }}
                    </small>
                  </article>
                  <article class="stat-card">
                    <span>{{ t('cardLoadProcesses') }}</span>
                    <strong>{{ selectedNode.telemetry?.load_avg ? selectedNode.telemetry.load_avg.map(v => v.toFixed(2)).join(' / ') : t('unknown') }}</strong>
                    <small>
                      {{ t('processesCount', { n: selectedNode.telemetry?.process_count ?? '—' }) }} ·
                      {{ t('tempLabel', { val: selectedNode.telemetry?.temperature_celsius != null ? `${selectedNode.telemetry.temperature_celsius.toFixed(1)} °C` : t('unknown') }) }}
                    </small>
                  </article>
                  <article class="stat-card">
                    <span>{{ t('cardNetworkIp') }}</span>
                    <strong>{{ selectedNode.telemetry ? `↓ ${rate(selectedNode.telemetry.network_rx_bps ?? 0)}` : '—' }}</strong>
                    <small>
                      ↑ {{ selectedNode.telemetry ? rate(selectedNode.telemetry.network_tx_bps ?? 0) : '—' }} ·
                      IPv4: {{ selectedNode.telemetry?.ipv4 || t('unknown') }}
                      <template v-if="selectedNode.telemetry?.ipv6"> · IPv6: {{ selectedNode.telemetry.ipv6 }}</template>
                    </small>
                  </article>
                  <article class="stat-card">
                    <span>{{ t('cardTrafficSwap') }}</span>
                    <strong>
                      {{ bytes(effectiveUsedBytes(selectedNode)) }}
                      <small v-if="calibrationOffsetBytes(selectedNode) > 0" class="muted"> · {{ t('calibrationBadge') }}</small>
                    </strong>
                    <small>
                      <template v-if="selectedNode.metadata.traffic_quota_bytes">
                        {{ t('quotaLabel', { total: bytes(selectedNode.metadata.traffic_quota_bytes), pct: trafficPercent(selectedNode)?.toFixed(1) ?? '0' }) }}
                      </template>
                      <template v-else>{{ t('noQuotaConfigured') }}</template>
                      · {{ t('swapLabel', { val: selectedNode.telemetry?.swap_total_bytes ? `${bytes(selectedNode.telemetry.swap_used_bytes ?? 0)} / ${bytes(selectedNode.telemetry.swap_total_bytes)}` : '0 B' }) }}
                    </small>
                  </article>
                </div>

                <div v-if="nodeValuation(selectedNode)" class="summary-strip">
                  <span class="summary-item">
                    {{ t('cycleTotalLabel', { val: fmtMoney(nodeValuation(selectedNode)!.price, nodeValuation(selectedNode)!.currency) }) }}
                  </span>
                  <template v-if="nodeValuation(selectedNode)!.dailyCost != null">
                    <span class="summary-sep">·</span>
                    <span class="summary-item">
                      {{ t('dailyCostLabel', { val: fmtMoney(nodeValuation(selectedNode)!.dailyCost!, nodeValuation(selectedNode)!.currency) }) }}
                    </span>
                  </template>
                  <template v-if="nodeValuation(selectedNode)!.remainingValue != null">
                    <span class="summary-sep">·</span>
                    <span class="summary-item">
                      {{ t('remainingValueShort', { val: fmtMoney(nodeValuation(selectedNode)!.remainingValue!, nodeValuation(selectedNode)!.currency) }) }}
                    </span>
                  </template>
                  <template v-if="selectedNode.telemetry?.cpu_cores?.length && nodeValuation(selectedNode)!.monthlyCost > 0">
                    <span class="summary-sep">·</span>
                    <span class="summary-item">
                      {{ t('unitCostCpu', { val: fmtMoney(nodeValuation(selectedNode)!.monthlyCost / selectedNode.telemetry.cpu_cores.length, nodeValuation(selectedNode)!.currency) }) }}
                    </span>
                  </template>
                  <template v-if="selectedNode.telemetry?.memory_total_bytes && nodeValuation(selectedNode)!.monthlyCost > 0">
                    <span class="summary-sep">·</span>
                    <span class="summary-item">
                      {{ t('unitCostRam', { val: fmtMoney(nodeValuation(selectedNode)!.monthlyCost / (selectedNode.telemetry.memory_total_bytes / 1024 ** 3), nodeValuation(selectedNode)!.currency) }) }}
                    </span>
                  </template>
                  <template v-if="selectedNode.metadata.traffic_quota_bytes && nodeValuation(selectedNode)!.monthlyCost > 0">
                    <span class="summary-sep">·</span>
                    <span class="summary-item">
                      {{ t('unitCostQuota', { val: fmtMoney(nodeValuation(selectedNode)!.monthlyCost / (selectedNode.metadata.traffic_quota_bytes / 1024 ** 4), nodeValuation(selectedNode)!.currency) }) }}
                    </span>
                  </template>
                </div>

                <p v-if="selectedNode.telemetry?.sanwang?.available === false && !selectedNode.telemetry?.sanwang?.v6_available" class="notice">
                  {{
                    t('sanwangUnavailable', {
                      mode: (selectedNode.telemetry.sanwang.mode || 'icmp').toUpperCase(),
                      reason: selectedNode.telemetry.sanwang.error || t('sanwangMissingCap'),
                    })
                  }}
                </p>

                <section class="charts-grid">
                  <MetricChart :title="t('chartCpuTitle')" :timestamps="chartTimestamps" :series="cpuChartSeries" :fixed-max="100" :format-value="pct" />
                  <MetricChart :title="t('chartMemTitle')" :timestamps="chartTimestamps" :series="memChartSeries" :fixed-max="100" :format-value="pct" />
                  <MetricChart :title="t('chartNetTitle')" :timestamps="chartTimestamps" :series="netChartSeries" :format-value="rate" />
                  <MetricChart :title="t('chartDiskIoTitle', { range: metricRange })" :timestamps="chartTimestamps" :series="ioSeries" :format-value="rate" />
                  <MetricChart :title="t('chartDiskTitle')" :timestamps="chartTimestamps" :series="diskChartSeries" :fixed-max="100" :format-value="pct" />
                  <MetricChart
                    v-if="sanwangChart.timestamps.length"
                    :title="t('chartSanwangLatencyTitle')"
                    :timestamps="sanwangChart.timestamps"
                    :series="sanwangChart.latency"
                    :format-value="fmtMs"
                  />
                  <MetricChart
                    v-if="sanwangChart.timestamps.length"
                    :title="t('chartSanwangLossTitle')"
                    :timestamps="sanwangChart.timestamps"
                    :series="sanwangChart.loss"
                    :fixed-max="100"
                    :format-value="fmtLossPct"
                  />
                </section>

                <section v-if="selectedNode.telemetry?.cpu_cores?.length" class="panel panel-body">
                  <div class="eyebrow">{{ t('perCoreEyebrow') }}</div>
                  <h2>{{ t('cpuCoresHeading') }} <span>{{ selectedNode.telemetry.cpu_cores.length }}</span></h2>
                  <div class="cores-grid">
                    <div v-for="(val, idx) in selectedNode.telemetry.cpu_cores" :key="idx" class="core-item">
                      <span>C{{ idx }}</span>
                      <div class="bar-track"><div class="bar-fill" :style="{ width: `${Math.min(100, val)}%` }"></div></div>
                      <b>{{ val.toFixed(0) }}%</b>
                    </div>
                  </div>
                </section>

                <section v-if="selectedNode.telemetry?.disks?.length" class="panel">
                  <div class="panel-head">
                    <div>
                      <div class="eyebrow">{{ t('storageMountsEyebrow') }}</div>
                      <h2>{{ t('mountpointsHeading') }} <span>{{ selectedNode.telemetry.disks.length }}</span></h2>
                    </div>
                    <small class="hint">
                      {{
                        t('diskIoSummary', {
                          read: rate(selectedNode.telemetry.disk_read_bps ?? 0),
                          write: rate(selectedNode.telemetry.disk_write_bps ?? 0),
                        })
                      }}
                    </small>
                  </div>
                  <div class="table-wrap">
                    <table>
                      <thead>
                        <tr>
                          <th>{{ t('colMount') }}</th>
                          <th>{{ t('colDevice') }}</th>
                          <th>{{ t('colFs') }}</th>
                          <th>{{ t('colUsedTotal') }}</th>
                          <th>{{ t('colUsage') }}</th>
                        </tr>
                      </thead>
                      <tbody>
                        <tr v-for="d in selectedNode.telemetry.disks" :key="d.mount_point">
                          <td>{{ d.mount_point }}</td>
                          <td>{{ d.device || '—' }}</td>
                          <td>{{ d.fs_type || '—' }}</td>
                          <td>{{ bytes(d.used_bytes) }} / {{ bytes(d.total_bytes) }}</td>
                          <td>{{ d.total_bytes ? `${((d.used_bytes / d.total_bytes) * 100).toFixed(1)}%` : '—' }}</td>
                        </tr>
                      </tbody>
                    </table>
                  </div>
                </section>

                <section v-if="selectedNode.telemetry?.containers?.length" class="panel">
                  <div class="panel-head">
                    <div>
                      <div class="eyebrow">{{ t('dockerEyebrow') }}</div>
                      <h2>{{ t('containersHeading') }} <span>{{ selectedNode.telemetry.containers.length }}</span></h2>
                    </div>
                  </div>
                  <div class="table-wrap">
                    <table class="containers">
                      <thead>
                        <tr>
                          <th>{{ t('colName') }}</th>
                          <th>{{ t('colStatus') }}</th>
                          <th>{{ t('colCpu') }}</th>
                          <th>{{ t('colMemory') }}</th>
                          <th>{{ t('colId') }}</th>
                        </tr>
                      </thead>
                      <tbody>
                        <tr v-for="c in selectedNode.telemetry.containers" :key="c.id">
                          <td>{{ c.name }}</td>
                          <td>{{ translateStatus(lang, c.status) }}</td>
                          <td>{{ c.cpu_percent.toFixed(1) }}%</td>
                          <td>{{ c.mem_usage }}</td>
                          <td><code>{{ c.id }}</code></td>
                        </tr>
                      </tbody>
                    </table>
                  </div>
                </section>
              </div>
            </aside>
          </div>
        </Transition>
      </template>

      <!-- LEDGER TAB -->
      <template v-else-if="tab === 'ledger'">
        <LedgerPanel :nodes="nodes" />
      </template>

      <!-- CHECKS TAB -->
      <template v-else-if="tab === 'checks'">
        <ChecksPanel :request="request" @changed="refresh" />
      </template>

      <!-- ALERTS TAB -->
      <template v-else-if="tab === 'alerts'">
        <AlertsPanel :request="request" :node-ids="nodes.map(n => n.id)" @changed="refresh" />
      </template>

      <!-- P2 TOOLS TAB -->
      <template v-else-if="tab === 'tools'">
        <ToolsPanel :request="request" :current-theme="theme" @set-theme="setTheme" />
      </template>

      <!-- SECURITY TAB -->
      <template v-else-if="tab === 'security'">
        <OtpPanel :request="request" />
        <div class="page-head">
          <div>
            <div class="eyebrow">{{ t('securityEyebrow') }}</div>
            <h1>{{ t('securityTitle1') }}<em>{{ t('securityTitle2') }}</em></h1>
            <p>{{ t('securityDesc') }}</p>
          </div>
          <button class="refresh" @click="loadSecurityData">↻ {{ t('refresh') }}</button>
        </div>

        <section class="panel panel-body">
          <div class="eyebrow">{{ t('adminPwEyebrow') }}</div>
          <h2>{{ t('changePwHeading') }}</h2>
          <form class="sec-form" @submit.prevent="submitPasswordChange">
            <div class="form-grid">
              <label>{{ t('currentPwLabel') }}<input v-model="pwForm.current_password" type="password" autocomplete="current-password" required /></label>
              <label>{{ t('newPwLabel') }}<input v-model="pwForm.new_password" type="password" autocomplete="new-password" minlength="12" required /></label>
              <label>{{ t('confirmPwLabel') }}<input v-model="pwForm.confirm_password" type="password" autocomplete="new-password" minlength="12" required /></label>
            </div>
            <label class="check">
              <input v-model="pwForm.revoke_other_sessions" type="checkbox" />
              {{ t('revokeOtherSessionsLabel') }}
            </label>
            <button class="add" :disabled="pwBusy">{{ pwBusy ? t('updatingPw') : t('updatePwBtn') }}</button>
          </form>
        </section>

        <section class="panel">
          <div class="panel-head">
            <div>
              <div class="eyebrow">{{ t('sessionsEyebrow') }}</div>
              <h2>{{ t('sessionsHeading') }} <span>{{ sessions.length }}</span></h2>
            </div>
          </div>
          <div class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>{{ t('colSessionId') }}</th>
                  <th>{{ t('colIpAddress') }}</th>
                  <th>{{ t('colUserAgent') }}</th>
                  <th>{{ t('colCreated') }}</th>
                  <th>{{ t('colExpires') }}</th>
                  <th>{{ t('colActions') }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="s in sessions" :key="s.id">
                  <td>{{ s.id }} <span v-if="s.current" class="status is-online">{{ t('currentSessionTag') }}</span></td>
                  <td>{{ s.ip_address || '—' }}</td>
                  <td class="ua-cell">{{ s.user_agent || '—' }}</td>
                  <td>{{ formatTime(s.created_at) }}</td>
                  <td>{{ formatTime(s.expires_at) }}</td>
                  <td><button class="mini danger" @click="revokeSession(s)">{{ t('revoke') }}</button></td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>

        <section class="panel">
          <div class="panel-head">
            <div>
              <div class="eyebrow">{{ t('auditEyebrow') }}</div>
              <h2>{{ t('auditHeading') }} <span>{{ auditLogs.length }}</span></h2>
            </div>
          </div>
          <div v-if="!auditLogs.length" class="empty"><strong>{{ t('noAuditLogs') }}</strong></div>
          <div v-else class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>{{ t('colTime') }}</th>
                  <th>{{ t('colActor') }}</th>
                  <th>{{ t('colAction') }}</th>
                  <th>{{ t('colTarget') }}</th>
                  <th>{{ t('colIpAddress') }}</th>
                  <th>{{ t('colDetail') }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="a in auditLogs" :key="a.id">
                  <td>{{ formatTime(a.created_at) }}</td>
                  <td>{{ translateAuditActor(lang, a.actor) }}</td>
                  <td :title="a.action">{{ translateAuditAction(lang, a.action) }}</td>
                  <td>{{ a.target || '—' }}</td>
                  <td>{{ a.ip_address || '—' }}</td>
                  <td>{{ translateAuditDetail(lang, a.detail) }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>
      </template>

      <!-- BACKUP TAB -->
      <template v-else-if="tab === 'backup'">
        <div class="page-head">
          <div>
            <div class="eyebrow">{{ t('backupEyebrow') }}</div>
            <h1>{{ t('backupTitle1') }}<em>{{ t('backupTitle2') }}</em></h1>
            <p>{{ t('backupDesc') }}</p>
          </div>
        </div>

        <section class="panel panel-body">
          <div class="eyebrow">{{ t('exportEyebrow') }}</div>
          <h2>{{ t('exportHeading') }}</h2>
          <p class="hint">{{ t('exportHint') }}</p>
          <button class="add" @click="exportBackup">{{ t('exportBtn') }}</button>
        </section>

        <section class="panel panel-body">
          <div class="eyebrow">{{ t('importEyebrow') }}</div>
          <h2>{{ t('importHeading') }}</h2>
          <p class="hint">{{ t('importHint') }}</p>
          <div class="sec-form">
            <label>{{ t('importFileLabel') }}<input type="file" accept=".json,application/json" @change="handleFileUpload" /></label>
            <label>{{ t('importPasteLabel') }}<textarea v-model="importJson" rows="8" placeholder='{"format_version": 1, ...}'></textarea></label>
            <button class="add" :disabled="importBusy" @click="submitImport">{{ importBusy ? t('importing') : t('importBtn') }}</button>
          </div>
          <div v-if="importResult" class="import-summary">
            <p>
              {{
                t('importSummaryText', {
                  created: importResult.created_nodes,
                  updated: importResult.updated_nodes,
                  settings: importResult.settings_imported,
                })
              }}
            </p>
            <p v-if="importResult.nodes_needing_token_rotation.length" class="notice">
              {{ t('importRotateNotice') }}
              <code>{{ importResult.nodes_needing_token_rotation.join(', ') }}</code>
            </p>
          </div>
        </section>
      </template>

      <footer class="footer">
        <span>{{ t('footerAdmin') }}</span>
        <span>{{ t('footerSessionConnected') }}</span>
      </footer>
    </section>

    <!-- CREATE / EDIT NODE MODAL -->
    <div v-if="creating" class="modal-backdrop" @click.self="creating = false">
      <form class="modal" @submit.prevent="createNode">
        <button type="button" class="close" :aria-label="t('close')" @click="creating = false">×</button>
        <div class="eyebrow">{{ t('enrollmentEyebrow') }}</div>
        <h2>{{ editingId ? t('editNodeTitle') : t('addNodeTitle') }}</h2>
        <div class="modal-scroll">
          <label>{{ t('fieldNodeId') }}<input v-model="nodeId" :readonly="!!editingId" pattern="[a-z0-9][a-z0-9_-]{0,62}" maxlength="63" required :placeholder="t('fieldNodeIdPh')" /></label>
          <label>{{ t('fieldDisplayName') }}<input v-model="metadata.name" maxlength="120" required :placeholder="t('fieldDisplayNamePh')" /></label>
          <div class="form-grid">
            <label>{{ t('fieldGroup') }}<input v-model="metadata.group_name" maxlength="120" /></label>
            <label>{{ t('fieldTags') }}<input v-model="tagsText" maxlength="512" /></label>
            <label>{{ t('fieldRegion') }}<input v-model="metadata.region" maxlength="120" /></label>
            <label>{{ t('fieldProvider') }}<input v-model="metadata.provider" maxlength="120" /></label>
            <label>{{ t('fieldPrice') }}<input v-model.number="metadata.price_amount" type="number" min="0" step="0.01" /></label>
            <label>{{ t('fieldCurrency') }}<input v-model="metadata.currency" maxlength="8" /></label>
            <label>
              {{ t('fieldBillingCycle') }}
              <select v-model="metadata.billing_cycle">
                <option value="monthly">{{ t('cycleMonthly') }}</option>
                <option value="quarterly">{{ t('cycleQuarterly') }}</option>
                <option value="semiannual">{{ t('cycleSemiannual') }}</option>
                <option value="yearly">{{ t('cycleYearly') }}</option>
                <option value="biennial">{{ t('cycleBiennial') }}</option>
                <option value="triennial">{{ t('cycleTriennial') }}</option>
                <option value="onetime">{{ t('cycleOnetime') }}</option>
              </select>
            </label>
            <label>{{ t('fieldExpiryDate') }}<input v-model="metadata.expires_on" type="date" /></label>
            <label>
              {{ t('fieldQuotaAmount') }}
              <div class="unit-row">
                <input v-model.number="quotaValue" type="number" min="0" step="0.1" />
                <select v-model="quotaUnit">
                  <option value="GB">GB</option>
                  <option value="TB">TB</option>
                </select>
              </div>
            </label>
            <label>{{ t('fieldTrafficResetDay') }}<input v-model.number="metadata.traffic_reset_day" type="number" min="1" max="31" /></label>
            <label>
              {{ t('trafficModeLabel') }}
              <select v-model="metadata.traffic_mode">
                <option value="both">{{ t('trafficModeBoth') }}</option>
                <option value="tx">{{ t('trafficModeTx') }}</option>
                <option value="rx">{{ t('trafficModeRx') }}</option>
                <option value="max">{{ t('trafficModeMax') }}</option>
              </select>
            </label>
            <label>{{ t('fieldMaintenanceUntil') }}<input v-model="maintenanceLocal" type="datetime-local" /></label>
          </div>

          <div class="cal-box">
            <div class="cal-head">
              <strong>{{ t('calibrationHeading') }}</strong>
              <button v-if="editingId" type="button" class="mini" @click="clearCalibration">{{ t('calibrationClearBtn') }}</button>
            </div>
            <p class="hint">{{ t('calibrationHint') }}</p>
            <div class="form-grid">
              <label>
                <select v-model="calMode" @change="calDirty = true">
                  <option value="total">{{ t('calibrationModeTotal') }}</option>
                  <option value="split">{{ t('calibrationModeSplit') }}</option>
                </select>
              </label>
              <label>
                <select v-model="calUnit" @change="calDirty = true">
                  <option value="GB">GB</option>
                  <option value="MB">MB</option>
                </select>
              </label>
              <label v-if="calMode === 'total'">
                {{ t('calibrationTotalInput') }}
                <input v-model.number="calTotalVal" type="number" min="0" step="0.1" @input="calDirty = true" />
              </label>
              <template v-else>
                <label>
                  {{ t('calibrationRxInput') }}
                  <input v-model.number="calRxVal" type="number" min="0" step="0.1" @input="calDirty = true" />
                </label>
                <label>
                  {{ t('calibrationTxInput') }}
                  <input v-model.number="calTxVal" type="number" min="0" step="0.1" @input="calDirty = true" />
                </label>
              </template>
            </div>
          </div>

          <label>{{ t('fieldNotes') }}<textarea v-model="metadata.notes" maxlength="2000"></textarea></label>
          <label class="check"><input v-model="metadata.public" type="checkbox" /> {{ t('fieldPublicToggle') }}</label>
        </div>
        <div class="modal-actions">
          <button class="primary">{{ editingId ? t('saveChanges') : t('createShowToken') }}</button>
        </div>
      </form>
    </div>

    <!-- ONE-TIME TOKEN & PRODUCTION INSTALL COMMAND MODAL -->
    <div v-if="createdToken" class="modal-backdrop" @click.self="createdToken = ''">
      <section class="modal token-modal">
        <button class="close" :aria-label="t('close')" @click="createdToken = ''">×</button>
        <div class="eyebrow">{{ t('tokenEyebrow') }}</div>
        <h2>{{ t('tokenModalTitle') }}</h2>
        <div class="modal-scroll">
          <p>{{ t('tokenModalDesc') }}</p>
          <pre>{{ createdToken }}</pre>
          <button class="primary" @click="copyText(createdToken)">{{ t('copyToken') }}</button>
          <div class="cal-box">
            <strong>{{ t('installGenTitle') }}</strong>
            <label class="check"><input v-model="installOpts.disableRemote" type="checkbox" /> {{ t('installOptDisableRemote') }}</label>
            <div class="form-grid">
              <label>{{ t('installOptGhProxy') }}<input v-model="installOpts.ghProxy" placeholder="https://ghproxy.net" /></label>
              <label>{{ t('installOptIface') }}<input v-model="installOpts.iface" placeholder="eth0" /></label>
            </div>
          </div>
          <p>{{ t('tokenInstallScriptDesc') }}</p>
          <pre>{{ installScriptCommand }}</pre>
          <button class="primary" @click="copyText(installScriptCommand)">{{ t('copyInstallCmd') }}</button>
          <p>{{ t('tokenBinaryCmdDesc') }}</p>
          <pre>{{ binaryRunCommand }}</pre>
          <button class="primary" @click="copyText(binaryRunCommand)">{{ t('copyBinaryCmd') }}</button>
        </div>
      </section>
    </div>
  </main>
</template>
