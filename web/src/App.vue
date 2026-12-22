<script setup lang="ts">
import {applyTheme,builtins,packs,loadThemes} from "./themes"
import { computed, nextTick, onMounted, ref } from 'vue'
import MetricChart from './components/MetricChart.vue'
import NodeDrawer from './components/NodeDrawer.vue'
import SearchCombobox, { type ComboOption } from './components/SearchCombobox.vue'
import {
  CURRENCY_PRESETS,
  DEFAULT_CURRENCY,
  REGION_PRESETS,
  findRegionPreset,
  formatRegionDisplay,
  formatRegionValue,
  getAllProviderOptions,
  parseRegionValue,
  rememberCustomProvider,
} from './presets'
import AlertsPanel from './components/AlertsPanel.vue'
import ChecksPanel from './components/ChecksPanel.vue'
import PublicStatusView from './components/PublicStatusView.vue'
import OtpPanel from "./components/OtpPanel.vue"
import ToolsPanel from './components/ToolsPanel.vue'
import LedgerPanel from './components/LedgerPanel.vue'
import AppearancePanel from './components/AppearancePanel.vue'
import DiagPanel from './components/DiagPanel.vue'
import Themes from './components/Themes.vue'
import { dismissToast, pushToast, toasts } from './toast'
import {
  appearanceConfig,
  applyAppearance,
  loadPublicAppearance,
  resolveBaseTheme,
  type AppearanceConfig,
} from './appearance'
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
import { alignSanwangSeries, buildCarrierSparkAreaPath, buildCarrierSparkPath } from './chartData'

type Tab =
  | 'nodes'
  | 'ledger'
  | 'checks'
  | 'alerts'
  | 'sanwang'
  | 'status_policy'
  | 'appearance'
  | 'security'
  | 'backup'
  | 'route'
  | 'unlock'
  | 'tools'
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
type DiskForecast = {
  growth_bytes_per_day: number
  days_until_full: number | null
  projected_full_date: string | null
  sample_days: number
}
type RollingLossStat = { loss_percent: number; samples: number }
type CarrierCityMeta = { city: string; distance_km: number }

type Node = {
  id: string
  metadata: Meta
  telemetry: null | Telemetry
  last_seen: string | null
  monthly_traffic?: MonthlyTraffic | null
  status?: string
  sanwang_sparklines?: Record<string, (number | null)[]>
  sanwang_rolling_5m?: Record<string, RollingLossStat>
  sanwang_cities?: Record<string, CarrierCityMeta>
  disk_forecast?: DiskForecast | null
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

const VALID_TABS: Tab[] = [
  'nodes',
  'ledger',
  'checks',
  'alerts',
  'sanwang',
  'status_policy',
  'appearance',
  'security',
  'backup',
  'route',
  'unlock',
  'tools',
]
const initialHashTab = (window.location.hash.replace(/^#/, '') as Tab)
const tab = ref<Tab>(VALID_TABS.includes(initialHashTab) ? initialHashTab : 'nodes')
const sidebarCollapsed = ref(localStorage.getItem('nodvanta_sidebar_collapsed') === '1')
function toggleSidebar() {
  sidebarCollapsed.value = !sidebarCollapsed.value
  localStorage.setItem('nodvanta_sidebar_collapsed', sidebarCollapsed.value ? '1' : '0')
}
const adminViewMode = ref<'card' | 'list'>(
  localStorage.getItem('nodvanta_admin_view') === 'list' ? 'list' : 'card',
)
function setAdminViewMode(m: 'card' | 'list') {
  adminViewMode.value = m
  localStorage.setItem('nodvanta_admin_view', m)
}
const adminFilter = ref<'all' | 'online' | 'offline' | 'highload' | 'expiring'>('all')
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

// Node inline multi-expand & per-node charts state
const ADMIN_EXPAND_KEY = 'nodvanta_admin_expanded'
function loadAdminExpanded(): Set<string> {
  try {
    const raw = localStorage.getItem(ADMIN_EXPAND_KEY)
    if (!raw) return new Set()
    const arr = JSON.parse(raw)
    return Array.isArray(arr) ? new Set(arr.filter((x): x is string => typeof x === 'string')) : new Set()
  } catch {
    return new Set()
  }
}
const expandedAdminIds = ref<Set<string>>(loadAdminExpanded())
const rangeByNode = ref<Record<string, TimeRange>>({})
const metricsByNode = ref<Record<string, MetricsSeries>>({})
const sanwangByNode = ref<Record<string, SanwangSeries>>({})

function persistAdminExpanded() {
  try {
    localStorage.setItem(ADMIN_EXPAND_KEY, JSON.stringify(Array.from(expandedAdminIds.value)))
  } catch {
    // Ignore storage errors
  }
}

const nodeRange = (id: string): TimeRange => rangeByNode.value[id] ?? '1h'

function buildAdminNodeCharts(id: string) {
  const m = metricsByNode.value[id]
  const pts = m?.points ?? []
  const timestamps = pts.map(p => p.ts)
  const s = sanwangByNode.value[id]
  const useV6 = getNodeSanwangVer(id) === 'v6'
  const ctArr = useV6 ? (s?.ct_v6 ?? []) : (s?.ct ?? [])
  const cuArr = useV6 ? (s?.cu_v6 ?? []) : (s?.cu ?? [])
  const cmArr = useV6 ? (s?.cm_v6 ?? []) : (s?.cm ?? [])
  const alignedSw = alignSanwangSeries(ctArr, cuArr, cmArr, {
    ctMs: t('carrierCtMs'),
    cuMs: t('carrierCuMs'),
    cmMs: t('carrierCmMs'),
    ctLoss: t('carrierCtLoss'),
    cuLoss: t('carrierCuLoss'),
    cmLoss: t('carrierCmLoss'),
  })
  return {
    timestamps,
    cpu: [{ label: t('chartCpuUsageSeries'), color: '#83e5c0', values: pts.map(p => p.cpu_percent) }],
    mem: [
      {
        label: t('chartMemUsageSeries'),
        color: '#6bb8ff',
        values: pts.map(p => (p.mem_total_bytes > 0 ? (p.mem_used_bytes / p.mem_total_bytes) * 100 : null)),
      },
    ],
    net: [
      { label: t('chartNetRxSeries'), color: '#83e5c0', values: pts.map(p => p.net_rx_bps) },
      { label: t('chartNetTxSeries'), color: '#c49bff', values: pts.map(p => p.net_tx_bps) },
    ],
    io: [
      { label: t('chartDiskReadSeries'), color: 'var(--accent)', values: pts.map(p => p.io_read ?? null) },
      { label: t('chartDiskWriteSeries'), color: 'var(--text-secondary)', values: pts.map(p => p.io_write ?? null) },
    ],
    disk: [
      {
        label: t('chartDiskUsageSeries'),
        color: '#f2b880',
        values: pts.map(p => (p.disk_total_bytes > 0 ? (p.disk_used_bytes / p.disk_total_bytes) * 100 : null)),
      },
    ],
    swTimestamps: alignedSw.timestamps,
    swLatency: alignedSw.latencySeries,
    swLoss: alignedSw.lossSeries,
  }
}

const adminChartsMap = computed(() => {
  const out: Record<string, ReturnType<typeof buildAdminNodeCharts>> = {}
  for (const id of expandedAdminIds.value) {
    out[id] = buildAdminNodeCharts(id)
  }
  return out
})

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

async function loadAdminNodeMetrics(id: string, range?: TimeRange) {
  if (!loggedIn.value) return
  const rVal = range ?? nodeRange(id)
  rangeByNode.value = { ...rangeByNode.value, [id]: rVal }
  try {
    const [r, swr] = await Promise.all([
      request(`/api/v1/nodes/${encodeURIComponent(id)}/metrics?range=${rVal}`),
      request(`/api/v1/nodes/${encodeURIComponent(id)}/sanwang?range=${rVal}`),
    ])
    metricsByNode.value = { ...metricsByNode.value, [id]: (await r.json()) as MetricsSeries }
    sanwangByNode.value = { ...sanwangByNode.value, [id]: (await swr.json()) as SanwangSeries }
  } catch (e) {
    error.value = formatError(lang.value, e)
  }
}

const adminDrawerNodeId = ref<string | null>(null)
const adminDrawerNode = computed(() =>
  adminDrawerNodeId.value ? filteredNodes.value.find(n => n.id === adminDrawerNodeId.value) ?? null : null,
)
const adminDrawerIndex = computed(() =>
  adminDrawerNodeId.value ? filteredNodes.value.findIndex(n => n.id === adminDrawerNodeId.value) : -1,
)
const adminDrawerHasPrev = computed(() => adminDrawerIndex.value > 0)
const adminDrawerHasNext = computed(() =>
  adminDrawerIndex.value >= 0 && adminDrawerIndex.value < filteredNodes.value.length - 1,
)

function openAdminDrawer(node: Node) {
  adminDrawerNodeId.value = node.id
  const url = new URL(window.location.href)
  url.searchParams.set('node', node.id)
  window.history.replaceState({}, '', url.pathname + url.search + url.hash)
  void loadAdminNodeMetrics(node.id)
}

function closeAdminDrawer() {
  adminDrawerNodeId.value = null
  const url = new URL(window.location.href)
  url.searchParams.delete('node')
  window.history.replaceState({}, '', url.pathname + url.search + url.hash)
}

function prevAdminDrawerNode() {
  if (adminDrawerHasPrev.value) openAdminDrawer(filteredNodes.value[adminDrawerIndex.value - 1])
}

function nextAdminDrawerNode() {
  if (adminDrawerHasNext.value) openAdminDrawer(filteredNodes.value[adminDrawerIndex.value + 1])
}

function toggleNodeDetail(node: Node) {
  openAdminDrawer(node)
}

const nodeHasSanwangV6 = (node: Node) => {
  const sw = node.telemetry?.sanwang
  return Boolean(sw?.v6_available && (sw.ct_v6 || sw.cu_v6 || sw.cm_v6))
}
const nodeSwVer = (node: Node): SanwangIpVer => getNodeSanwangVer(node.id)
const switchNodeSwVer = (node: Node, ver: SanwangIpVer) => setNodeSanwangVer(node.id, ver)
const switchAllAdminSwVer = (ver: SanwangIpVer) =>
  setAllNodesSanwangVer(nodes.value.map(n => n.id), ver)

const fmtMs = (v: number) => `${Math.round(v)} ms`
const fmtLossPct = (v: number) => `${v.toFixed(0)}%`
const fmtCarrierCell = (c?: { avg_ms: number | null; loss_percent: number } | null) => {
  if (!c) return '—'
  const ms = c.avg_ms != null ? `${Math.round(c.avg_ms)}ms` : '—'
  return `${ms}/${c.loss_percent.toFixed(0)}%`
}

const online = (node: Node) =>
  node.status ? node.status === 'online' : !!node.last_seen && now.value - Date.parse(node.last_seen) < 90_000
const nodeStatusLabel = (node: Node) => {
  const s = node.status || (online(node) ? 'online' : node.last_seen ? 'offline' : 'pending')
  return translateStatus(lang.value, s)
}
const onlineCount = computed(() => nodes.value.filter(online).length)
const serverVersion = ref(__APP_VERSION__)
const channelsCount = ref<number | null>(null)
const onboardDismissed = ref(localStorage.getItem('nodvanta_onboard_dismissed') === '1')
function dismissOnboard() {
  onboardDismissed.value = true
  localStorage.setItem('nodvanta_onboard_dismissed', '1')
}

function compareSemver(a: string, b: string): number {
  const pa = a.replace(/^v/i, '').split('.').map(x => parseInt(x, 10) || 0)
  const pb = b.replace(/^v/i, '').split('.').map(x => parseInt(x, 10) || 0)
  for (let i = 0; i < 3; i++) {
    const diff = (pa[i] ?? 0) - (pb[i] ?? 0)
    if (diff !== 0) return diff
  }
  return 0
}

function isAgentOutdated(node: Node): boolean {
  const av = node.telemetry?.agent_version?.trim()
  if (!av) return false
  return compareSemver(av, serverVersion.value) < 0
}

async function copyAgentUpgradeCmd(node: Node) {
  const arch = (node.telemetry?.arch || '').toLowerCase().includes('arm') || (node.telemetry?.arch || '').toLowerCase().includes('aarch64')
    ? 'arm64'
    : 'amd64'
  const ver = serverVersion.value
  const cmd = `curl -fsSL https://github.com/kurumitokisaki12666/Nodvanta/releases/download/v${ver}/nodvanta-agent-linux-${arch} -o /tmp/nodvanta-agent && curl -fsSL https://github.com/kurumitokisaki12666/Nodvanta/releases/download/v${ver}/SHA256SUMS.txt | grep nodvanta-agent-linux-${arch} | sed 's/nodvanta-agent-linux-${arch}/\\/tmp\\/nodvanta-agent/' | sha256sum -c - && sudo install -m 755 /tmp/nodvanta-agent /usr/local/bin/nodvanta-agent && sudo systemctl restart nodvanta-agent`
  try {
    await navigator.clipboard.writeText(cmd)
    pushToast(t('agentVerUpgradeCopied'), 'success')
  } catch {
    window.prompt(t('agentVerCopyUpgrade'), cmd)
  }
}

function formatAdminCarrierCity(node: Node, key: string): string {
  const meta = node.sanwang_cities?.[key]
  if (!meta?.city) return t('carrierCustomCity')
  return meta.distance_km > 0 ? `${meta.city} +${meta.distance_km}km` : meta.city
}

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

const adminFilterCounts = computed(() => ({
  all: nodes.value.length,
  online: nodes.value.filter(online).length,
  offline: nodes.value.filter(n => !online(n)).length,
  highload: nodes.value.filter(n => (n.telemetry?.cpu_percent ?? 0) >= 80).length,
  expiring: nodes.value.filter(n => {
    const d = nodeValuation(n)?.remainingDays ?? daysUntilExpiry(n.metadata.expires_on)
    return d !== null && d <= 7
  }).length,
}))

const totalMonthlyTrafficAdmin = computed(() =>
  nodes.value.reduce((acc, n) => acc + effectiveUsedBytes(n), 0),
)
const totalLiveRxAdmin = computed(() =>
  nodes.value.reduce((acc, n) => acc + (n.telemetry?.network_rx_bps ?? 0), 0),
)
const totalLiveTxAdmin = computed(() =>
  nodes.value.reduce((acc, n) => acc + (n.telemetry?.network_tx_bps ?? 0), 0),
)
const adminHealthRating = computed(() => {
  if (nodes.value.length > 0 && onlineCount.value === nodes.value.length)
    return { cls: 'ok', text: t('kpiAllHealthy') }
  if (onlineCount.value === 0 && nodes.value.length > 0)
    return { cls: 'danger', text: t('kpiAllOffline') }
  return { cls: 'warn', text: t('kpiPartialWarn') }
})

function toggleSelectAllFiltered() {
  const ids = filteredNodes.value.map(n => n.id)
  if (ids.length && ids.every(id => selectedBatchIds.value.includes(id))) {
    selectedBatchIds.value = []
  } else {
    selectedBatchIds.value = ids
  }
}

const filteredNodes = computed(() => {
  const q = searchQuery.value.trim().toLowerCase()
  const list = nodes.value.filter(n => {
    if (adminFilter.value === 'online' && !online(n)) return false
    if (adminFilter.value === 'offline' && online(n)) return false
    if (adminFilter.value === 'highload' && (n.telemetry?.cpu_percent ?? 0) < 80) return false
    if (adminFilter.value === 'expiring') {
      const d = nodeValuation(n)?.remainingDays ?? daysUntilExpiry(n.metadata.expires_on)
      if (d === null || d > 7) return false
    }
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
    const [nr, ar, cr] = await Promise.all([
      request('/api/v1/nodes'),
      request('/api/v1/alerts/summary'),
      request('/api/v1/notification-channels'),
    ])
    nodes.value = (await nr.json()) as Node[]
    alertSummary.value = (await ar.json()) as AlertSummary
    if (cr.ok) {
      const chList = (await cr.json()) as unknown[]
      channelsCount.value = Array.isArray(chList) ? chList.length : 0
    }
    if (tab.value === 'security') {
      await loadSecurityData()
    } else if (tab.value === 'nodes') {
      const deepId = new URLSearchParams(window.location.search).get('node')
      let deepScroll: string | null = null
      if (deepId && nodes.value.some(n => n.id === deepId) && adminDrawerNodeId.value !== deepId) {
        adminDrawerNodeId.value = deepId
        void loadAdminNodeMetrics(deepId)
      } else if (adminDrawerNodeId.value && nodes.value.some(n => n.id === adminDrawerNodeId.value)) {
        void loadAdminNodeMetrics(adminDrawerNodeId.value)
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
  window.location.hash = next
  error.value = ''
  statusMsg.value = ''
  if (next === 'security') {
    void loadSecurityData()
  }
}

const regionCountry = ref('')
const regionCity = ref('')
const providerVersion = ref(0)

const countryOptions = computed<ComboOption[]>(() =>
  REGION_PRESETS.map((r) => ({
    value: r.zh,
    label: `${r.flag} ${r.zh}`,
    sub: r.en,
    keywords: `${r.code} ${r.en} ${r.zh}`,
  })),
)

const cityOptions = computed<ComboOption[]>(() => {
  const preset = findRegionPreset(regionCountry.value)
  if (!preset || !preset.cities?.length) return []
  return preset.cities.map((c) => ({
    value: c.zh,
    label: c.zh,
    sub: c.en,
    keywords: `${c.en} ${c.zh}`,
  }))
})

const providerOptions = computed<ComboOption[]>(() => {
  // Depend on providerVersion so newly saved custom providers appear immediately next time
  void providerVersion.value
  return getAllProviderOptions().map((p) => ({
    value: p,
    label: p,
  }))
})

const currencyOptions = computed<string[]>(() => {
  const cur = (metadata.value.currency || '').trim().toUpperCase()
  const base = [...CURRENCY_PRESETS] as string[]
  if (cur && !base.includes(cur)) base.unshift(cur)
  return base
})

function onCountrySelect(opt: ComboOption) {
  regionCountry.value = opt.value
  const preset = findRegionPreset(opt.value)
  if (preset && preset.cities && preset.cities.length === 1) {
    regionCity.value = preset.cities[0].zh
  } else if (preset && regionCity.value) {
    const ok = preset.cities?.some((c) => c.zh === regionCity.value)
    if (!ok) regionCity.value = ''
  }
}

function fmtRegion(raw: string | null | undefined, compact = true): string {
  return formatRegionDisplay(raw, compact)
}

function openCreateNode() {
  editingId.value = null
  nodeId.value = ''
  metadata.value = { ...emptyMeta(), currency: DEFAULT_CURRENCY }
  regionCountry.value = ''
  regionCity.value = ''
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
  providerVersion.value++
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
  const composedRegion = formatRegionValue(regionCountry.value, regionCity.value)
  const payload = {
    ...metadata.value,
    region: composedRegion,
    currency: (metadata.value.currency || DEFAULT_CURRENCY).trim().toUpperCase(),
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
  if (payload.provider.trim()) {
    rememberCustomProvider(payload.provider)
    providerVersion.value++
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
    currency: node.metadata.currency || DEFAULT_CURRENCY,
    billing_cycle: normalizeCycle(node.metadata.billing_cycle),
    traffic_mode: node.metadata.traffic_mode || 'both',
    expires_on: node.metadata.expires_on || null,
  }
  const parsedRegion = parseRegionValue(node.metadata.region || '')
  regionCountry.value = parsedRegion.country
  regionCity.value = parsedRegion.city
  providerVersion.value++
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
  if (!window.confirm(t('confirmRotateToken', { id: node.metadata.name || node.id }))) return
  try {
    const r = await request(`/api/v1/nodes/${encodeURIComponent(node.id)}/token/rotate`, {
      method: 'POST',
    })
    const result = (await r.json()) as { token: string }
    enrollmentId.value = node.id
    createdToken.value = result.token
    pushToast(t('auditNodeTokenRotate'), 'success')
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
  if (!window.confirm(t('confirmBackupImport'))) return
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

function onAppearanceUpdated(cfg: AppearanceConfig) {
  appearanceConfig.value = cfg
  theme.value = resolveBaseTheme(cfg)
  applyAppearance(cfg, false)
}

onMounted(() => {
  applyTheme(theme.value)
  void loadPublicAppearance(true).then((cfg) => {
    if (!localStorage.getItem('nodvanta_theme')) {
      theme.value = resolveBaseTheme(cfg)
    }
  })
  void loadThemes().then(active=>{
    const saved=localStorage.getItem('nodvanta_theme')??''
    const keys=[...builtins,...packs.value.map(p=>p.name)]
    theme.value=keys.includes(saved)?saved:keys.includes(active)?active:'dark'
    applyTheme(theme.value)
    applyAppearance(appearanceConfig.value, true)
  }).catch(()=>applyTheme(theme.value))
  if (isPublicStatusRoute.value) {
    loading.value = false
    return
  }
  void loadSession()
  window.setInterval(() => {
    if (!document.hidden) now.value = Date.now()
  }, 1000)
  window.setInterval(() => {
    if (!document.hidden && loggedIn.value) void refresh()
  }, 15_000)
  window.addEventListener('hashchange', () => {
    const h = window.location.hash.replace(/^#/, '') as Tab
    if (VALID_TABS.includes(h) && h !== tab.value) tab.value = h
  })
})
</script>

<template>
  <div v-if="toasts.length" class="toast-stack" aria-live="polite">
    <div v-for="item in toasts" :key="item.id" class="toast-item" :class="item.kind">
      <span>{{ item.text }}</span>
      <button type="button" class="mini" @click="dismissToast(item.id)">×</button>
    </div>
  </div>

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

  <main v-else class="shell-v2" :class="{ 'sidebar-collapsed': sidebarCollapsed }">
    <aside class="sidebar">
      <div class="sidebar-brand">
        <strong>{{ t('brandName') }}</strong>
        <button
          type="button"
          class="mini"
          :title="sidebarCollapsed ? t('sidebarExpand') : t('sidebarCollapse')"
          @click="toggleSidebar"
        >
          {{ sidebarCollapsed ? '»' : '«' }}
        </button>
      </div>

      <div class="sidebar-group">
        <div class="sidebar-group-title">{{ t('navGroupMonitor') }}</div>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'nodes' }" :title="t('nodes')" @click="switchTab('nodes')">
          <span class="sb-ico">▦</span><span class="sb-label">{{ t('nodes') }}</span>
        </button>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'checks' }" :title="t('checks')" @click="switchTab('checks')">
          <span class="sb-ico">◎</span><span class="sb-label">{{ t('checks') }}</span>
        </button>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'alerts' }" :title="t('alerts')" @click="switchTab('alerts')">
          <span class="sb-ico">⚠</span><span class="sb-label">{{ t('alerts') }}</span>
          <span v-if="alertSummary.active_count" class="sb-badge">{{ alertSummary.active_count }}</span>
        </button>
      </div>

      <div class="sidebar-group">
        <div class="sidebar-group-title">{{ t('navGroupAssets') }}</div>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'ledger' }" :title="t('ledger')" @click="switchTab('ledger')">
          <span class="sb-ico">¥</span><span class="sb-label">{{ t('ledger') }}</span>
        </button>
      </div>

      <div class="sidebar-group">
        <div class="sidebar-group-title">{{ t('navGroupTools') }}</div>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'route' }" :title="t('navRouteTrace')" @click="switchTab('route')">
          <span class="sb-ico">↝</span><span class="sb-label">{{ t('navRouteTrace') }}</span>
        </button>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'unlock' }" :title="t('navIpUnlock')" @click="switchTab('unlock')">
          <span class="sb-ico">▶</span><span class="sb-label">{{ t('navIpUnlock') }}</span>
        </button>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'tools' }" :title="t('navTasks')" @click="switchTab('tools')">
          <span class="sb-ico">⚙</span><span class="sb-label">{{ t('navTasks') }}</span>
        </button>
      </div>

      <div class="sidebar-group">
        <div class="sidebar-group-title">{{ t('navGroupSettings') }}</div>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'sanwang' }" :title="t('navSanwang')" @click="switchTab('sanwang')">
          <span class="sb-ico">⇄</span><span class="sb-label">{{ t('navSanwang') }}</span>
        </button>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'status_policy' }" :title="t('navStatusPolicy')" @click="switchTab('status_policy')">
          <span class="sb-ico">◉</span><span class="sb-label">{{ t('navStatusPolicy') }}</span>
        </button>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'appearance' }" :title="t('appearance')" @click="switchTab('appearance')">
          <span class="sb-ico">◐</span><span class="sb-label">{{ t('appearance') }}</span>
        </button>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'security' }" :title="t('security')" @click="switchTab('security')">
          <span class="sb-ico">⛨</span><span class="sb-label">{{ t('security') }}</span>
        </button>
        <button type="button" class="sidebar-item" :class="{ active: tab === 'backup' }" :title="t('backup')" @click="switchTab('backup')">
          <span class="sb-ico">⇪</span><span class="sb-label">{{ t('backup') }}</span>
        </button>
      </div>
    </aside>

    <nav class="mobile-bottom-nav">
      <button type="button" :class="{ active: tab === 'nodes' }" @click="switchTab('nodes')"><span>▦</span>{{ t('nodes') }}</button>
      <button type="button" :class="{ active: tab === 'checks' || tab === 'alerts' }" @click="switchTab('alerts')"><span>⚠</span>{{ t('alerts') }}</button>
      <button type="button" :class="{ active: tab === 'ledger' }" @click="switchTab('ledger')"><span>¥</span>{{ t('ledger') }}</button>
      <button type="button" :class="{ active: tab === 'route' || tab === 'unlock' }" @click="switchTab('route')"><span>↝</span>{{ t('navGroupTools') }}</button>
      <button type="button" :class="{ active: tab === 'appearance' || tab === 'sanwang' || tab === 'security' }" @click="switchTab('appearance')"><span>◐</span>{{ t('navGroupSettings') }}</button>
    </nav>

    <section class="content">
      <header class="topbar">
        <div class="wordmark">{{ t('brandName') }} <span>{{ t('brandInfra') }}</span></div>
        <div class="top-nav">
          <a class="nav-pill" href="/status" target="_blank" rel="noopener">{{ t('publicStatus') }} ↗</a>
          <button type="button" class="text-button" @click="toggleTheme">{{ themeButtonLabel }}</button>
          <button type="button" class="text-button" @click="toggleLang">{{ t('langSwitch') }}</button>
          <button type="button" class="text-button" @click="logout">{{ t('signOut') }}</button>
        </div>
      </header>

      <div v-if="upcomingRenewals.length" class="renewal-banner">
        {{ t('renewalBannerText', { items: upcomingRenewals.join(' · ') }) }}
      </div>

      <div v-if="channelsCount === 0 && !onboardDismissed" class="onboard-banner">
        <div class="onboard-content">
          <strong>⚠ {{ t('onboardTitle') }}</strong>
          <div class="onboard-steps">
            <span>{{ t('onboardStep1') }}</span>
            <span>{{ t('onboardStep2') }}</span>
            <span>{{ t('onboardStep3') }}</span>
          </div>
        </div>
        <div class="onboard-actions">
          <button type="button" class="add" @click="switchTab('alerts')">{{ t('onboardGoBtn') }}</button>
          <button type="button" class="mini" @click="dismissOnboard">{{ t('onboardDismissBtn') }}</button>
        </div>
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

          <!-- 6-card Glass KPI Row -->
          <section class="kpi-row">
            <article class="kpi-card">
              <div class="kpi-label">
                <span>{{ t('currentlyOnline') }}</span>
                <span class="kpi-rating" :class="adminHealthRating.cls">{{ adminHealthRating.text }}</span>
              </div>
              <div class="kpi-val">{{ `${onlineCount} / ${nodes.length}` }}</div>
            </article>
            <article class="kpi-card">
              <div class="kpi-label"><span>{{ t('avgCpu') }}</span></div>
              <div class="kpi-val">{{ `${cpuAverage}%` }}</div>
            </article>
            <article class="kpi-card">
              <div class="kpi-label"><span>{{ t('statusMonthly') }}</span></div>
              <div class="kpi-val">{{ bytes(totalMonthlyTrafficAdmin) }}</div>
            </article>
            <article class="kpi-card">
              <div class="kpi-label"><span>{{ t('kpiLiveTraffic') }}</span></div>
              <div class="kpi-val">{{ `↑ ${rate(totalLiveTxAdmin)}` }}</div>
              <div class="kpi-sub">{{ `↓ ${rate(totalLiveRxAdmin)}` }}</div>
            </article>
            <article class="kpi-card">
              <div class="kpi-label"><span>{{ t('remainingTotalLabel') }}</span></div>
              <div class="kpi-val">{{ remainingValueSummary }}</div>
              <div class="kpi-sub">{{ `${t('monthlyCost')}: ${monthlyCostSummary}` }}</div>
            </article>
            <article class="kpi-card">
              <div class="kpi-label"><span>{{ t('kpiActiveAlerts') }}</span></div>
              <div class="kpi-val" :class="alertSummary.firing_count ? 'red' : ''">{{ alertSummary.active_count }}</div>
            </article>
          </section>

          <!-- Filter Pills + Card/List View Switch -->
          <div class="filter-bar">
            <div class="filter-pills">
              <button type="button" class="filter-pill" :class="{ active: adminFilter === 'all' }" @click="adminFilter = 'all'">{{ t('filterAll') }} <b>{{ adminFilterCounts.all }}</b></button>
              <button type="button" class="filter-pill" :class="{ active: adminFilter === 'online' }" @click="adminFilter = 'online'">{{ t('filterOnline') }} <b>{{ adminFilterCounts.online }}</b></button>
              <button type="button" class="filter-pill" :class="{ active: adminFilter === 'offline' }" @click="adminFilter = 'offline'">{{ t('filterOffline') }} <b>{{ adminFilterCounts.offline }}</b></button>
              <button type="button" class="filter-pill" :class="{ active: adminFilter === 'highload' }" @click="adminFilter = 'highload'">{{ t('filterHighLoad') }} <b>{{ adminFilterCounts.highload }}</b></button>
              <button type="button" class="filter-pill" :class="{ active: adminFilter === 'expiring' }" @click="adminFilter = 'expiring'">{{ t('filterExpiring') }} <b>{{ adminFilterCounts.expiring }}</b></button>
            </div>
            <div class="filter-pills">
              <button type="button" class="filter-pill" :class="{ active: adminViewMode === 'card' }" @click="setAdminViewMode('card')">{{ t('viewCard') }}</button>
              <button type="button" class="filter-pill" :class="{ active: adminViewMode === 'list' }" @click="setAdminViewMode('list')">{{ t('viewList') }}</button>
            </div>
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
                <div v-for="node in list" :key="node.id" class="region-node" @click="regionView = false; toggleNodeDetail(node)">
                  <div>
                    <span class="status" :class="online(node) ? 'is-online' : 'is-offline'"><i></i></span>
                    <b>{{ node.metadata.name || node.id }}</b>
                  </div>
                  <small>{{ node.telemetry ? t('cpuShort', { val: node.telemetry.cpu_percent.toFixed(0) }) : '—' }}</small>
                </div>
              </article>
            </div>

            <!-- CARD GRID VIEW (default, edit/actions directly visible on every card) -->
            <div v-else-if="adminViewMode === 'card'" class="node-cards-grid" style="padding: 14px">
              <div
                v-for="(node, idx) in filteredNodes"
                :id="'admin-node-card-' + node.id"
                :key="'acard-' + node.id"
                class="node-card-wrap"
                :style="{ '--stagger': Math.min(idx, 7) }"
              >
                <article
                  class="node-glass-card"
                  :class="{ 'is-offline-card': !online(node) }"
                  role="button"
                  tabindex="0"
                  @click="openAdminDrawer(node)"
                  @keydown.enter.self="openAdminDrawer(node)"
                  @keydown.space.self.prevent="openAdminDrawer(node)"
                >
                  <div class="nc-head">
                    <div class="nc-title">
                      <strong>
                        <input
                          type="checkbox"
                          :checked="selectedBatchIds.includes(node.id)"
                          @click.stop
                          @change="toggleBatchSelect(node.id)"
                        />
                        <i class="status-dot" :class="node.status === 'suspected' ? 'is-suspected' : online(node) ? 'is-online' : 'is-offline'"></i>
                        {{ node.metadata.name || node.telemetry?.hostname || node.id }}
                      </strong>
                      <small>
                        {{ [fmtRegion(node.metadata.region) || node.telemetry?.os_name || t('noHeartbeatYet'), node.metadata.provider, nodeIpStackLabel(node), node.metadata.group_name ? `[${node.metadata.group_name}]` : ''].filter(Boolean).join(' · ') }}
                      </small>
                      <div v-if="node.telemetry?.agent_version" class="agent-ver-row" @click.stop>
                        <span class="agent-ver-pill" :class="{ outdated: isAgentOutdated(node) }">
                          {{ t('agentVerLabel', { ver: node.telemetry.agent_version }) }}
                          <template v-if="isAgentOutdated(node)"> · {{ t('agentVerUpgradeTag') }}</template>
                        </span>
                        <button
                          v-if="isAgentOutdated(node)"
                          type="button"
                          class="mini-link-btn"
                          @click.stop="copyAgentUpgradeCmd(node)"
                        >
                          {{ t('agentVerCopyUpgrade') }}
                        </button>
                      </div>
                    </div>
                    <div class="nc-actions" @click.stop>
                      <button type="button" class="mini" @click="editNode(node)">{{ t('edit') }}</button>
                      <button type="button" class="mini" @click="rotate(node)">{{ t('rotate') }}</button>
                      <button type="button" class="mini danger" @click="removeNode(node)">{{ t('delete') }}</button>
                    </div>
                  </div>

                  <div class="metric-2x2">
                    <div class="m-tile">
                      <div class="m-tile-head"><span>{{ t('colCpu') }}</span><b>{{ node.telemetry ? `${node.telemetry.cpu_percent.toFixed(1)}%` : '—' }}</b></div>
                      <div class="m-bar cpu" :class="node.telemetry ? barClass(node.telemetry.cpu_percent, true) : ''"><i :style="{ width: `${Math.min(100, node.telemetry?.cpu_percent ?? 0)}%` }"></i></div>
                      <div class="m-tile-sub">{{ node.telemetry?.load_avg ? `${t('colLoad')} ${node.telemetry.load_avg[0].toFixed(2)}` : '—' }}</div>
                    </div>
                    <div class="m-tile">
                      <div class="m-tile-head"><span>{{ t('colMemory') }}</span><b>{{ node.telemetry?.memory_total_bytes ? `${((node.telemetry.memory_used_bytes / node.telemetry.memory_total_bytes) * 100).toFixed(0)}%` : '—' }}</b></div>
                      <div class="m-bar mem"><i :style="{ width: `${Math.min(100, node.telemetry?.memory_total_bytes ? (node.telemetry.memory_used_bytes / node.telemetry.memory_total_bytes) * 100 : 0)}%` }"></i></div>
                      <div class="m-tile-sub">{{ node.telemetry?.memory_total_bytes ? `${bytes(node.telemetry.memory_used_bytes)}/${bytes(node.telemetry.memory_total_bytes)}` : '—' }}</div>
                    </div>
                    <div class="m-tile">
                      <div class="m-tile-head"><span>{{ t('colStorage') }}</span><b>{{ node.telemetry?.disk_total_bytes ? `${((node.telemetry.disk_used_bytes / node.telemetry.disk_total_bytes) * 100).toFixed(0)}%` : '—' }}</b></div>
                      <div class="m-bar disk" :class="node.disk_forecast?.days_until_full != null ? (node.disk_forecast.days_until_full < 7 ? 'danger' : node.disk_forecast.days_until_full < 14 ? 'warn' : '') : ''"><i :style="{ width: `${Math.min(100, node.telemetry?.disk_total_bytes ? (node.telemetry.disk_used_bytes / node.telemetry.disk_total_bytes) * 100 : 0)}%` }"></i></div>
                      <div class="m-tile-sub">
                        {{ node.telemetry?.disk_total_bytes ? `${bytes(node.telemetry.disk_used_bytes)}/${bytes(node.telemetry.disk_total_bytes)}` : '—' }}
                        <template v-if="node.disk_forecast?.days_until_full != null">
                          · <span
                            class="disk-fc-tag"
                            :class="{ warn: node.disk_forecast.days_until_full < 14 && node.disk_forecast.days_until_full >= 7, danger: node.disk_forecast.days_until_full < 7 }"
                            :title="node.disk_forecast.projected_full_date ? t('diskForecastTitle', { date: node.disk_forecast.projected_full_date }) : ''"
                          >{{ t('diskForecastDays', { n: node.disk_forecast.days_until_full }) }}</span>
                        </template>
                        <template v-else> · {{ t('diskForecastDash') }}</template>
                      </div>
                    </div>
                    <div class="m-tile">
                      <div class="m-tile-head"><span>{{ t('colTraffic') }}</span><b>{{ bytes(effectiveUsedBytes(node)) }}</b></div>
                      <div class="m-bar net"><i :style="{ width: `${Math.min(100, trafficPercent(node) ?? (effectiveUsedBytes(node) ? 35 : 0))}%` }"></i></div>
                      <div class="m-tile-sub">
                        {{ node.metadata.traffic_quota_bytes ? `/ ${bytes(node.metadata.traffic_quota_bytes)} (${trafficPercent(node)?.toFixed(0)}%)` : (node.telemetry ? `↑ ${rate(node.telemetry.network_tx_bps ?? 0)}` : '—') }}
                      </div>
                    </div>
                  </div>

                  <div class="nc-substrip">
                    <span>{{ node.telemetry ? `↑ ${rate(node.telemetry.network_tx_bps ?? 0)} ↓ ${rate(node.telemetry.network_rx_bps ?? 0)}` : '—' }}</span>
                    <span v-if="nodeValuation(node)?.remainingValue != null">
                      {{ t('remainingValuePair', { val: fmtMoney(nodeValuation(node)!.remainingValue!, nodeValuation(node)!.currency), days: formatExpiry(lang, nodeValuation(node)!.remainingDays) }) }}
                    </span>
                  </div>

                  <div v-if="node.telemetry?.sanwang" class="nc-carriers" @click.stop>
                    <div class="nc-carriers-head">
                      <small class="sw-city-tag">{{ t('statusDirection') }}</small>
                      <span class="sw-seg-inline" role="group">
                        <button type="button" :class="{ active: nodeSwVer(node) === 'v4' }" @click.stop="switchNodeSwVer(node, 'v4')">{{ t('swShortV4') }}</button>
                        <button type="button" :class="{ active: nodeSwVer(node) === 'v6' }" :disabled="!nodeHasSanwangV6(node)" @click.stop="switchNodeSwVer(node, 'v6')">{{ t('swShortV6') }}</button>
                      </span>
                    </div>
                    <div class="sw-rows">
                      <div
                        v-for="row in [
                          { k: 'ct', label: t('carrierCt'), stat: nodeSwVer(node) === 'v6' ? node.telemetry.sanwang.ct_v6 : node.telemetry.sanwang.ct, spKey: nodeSwVer(node) === 'v6' ? 'ct_v6' : 'ct' },
                          { k: 'cu', label: t('carrierCu'), stat: nodeSwVer(node) === 'v6' ? node.telemetry.sanwang.cu_v6 : node.telemetry.sanwang.cu, spKey: nodeSwVer(node) === 'v6' ? 'cu_v6' : 'cu' },
                          { k: 'cm', label: t('carrierCm'), stat: nodeSwVer(node) === 'v6' ? node.telemetry.sanwang.cm_v6 : node.telemetry.sanwang.cm, spKey: nodeSwVer(node) === 'v6' ? 'cm_v6' : 'cm' },
                        ]"
                        :key="'adm-sw-' + row.k + '-' + nodeSwVer(node)"
                        class="sw-row-item"
                      >
                        <span class="sw-row-label">
                          <b>{{ row.label }}</b>
                          <small class="sw-row-city">· {{ formatAdminCarrierCity(node, row.spKey) }}</small>
                        </span>
                        <svg class="sw-row-spark" viewBox="0 0 88 18" preserveAspectRatio="none" aria-hidden="true">
                          <line x1="0" y1="9" x2="88" y2="9" class="sw-spark-base" />
                          <path
                            v-if="buildCarrierSparkAreaPath(node.sanwang_sparklines?.[row.spKey], 88, 18)"
                            :d="buildCarrierSparkAreaPath(node.sanwang_sparklines?.[row.spKey], 88, 18)"
                            class="sw-spark-area"
                          />
                          <path
                            v-if="buildCarrierSparkPath(node.sanwang_sparklines?.[row.spKey], 88, 18)"
                            :d="buildCarrierSparkPath(node.sanwang_sparklines?.[row.spKey], 88, 18)"
                            class="sw-spark-line"
                          />
                        </svg>
                        <b class="sw-row-ms">{{ row.stat?.avg_ms != null ? `${Math.round(row.stat.avg_ms)}ms` : '—' }}</b>
                        <span
                          class="sw-row-loss"
                          :class="(node.sanwang_rolling_5m?.[row.spKey]?.loss_percent ?? row.stat?.loss_percent ?? 0) > 10 ? 'is-danger' : (node.sanwang_rolling_5m?.[row.spKey]?.loss_percent ?? row.stat?.loss_percent ?? 0) > 0 ? 'is-warn' : ''"
                          :title="node.sanwang_rolling_5m?.[row.spKey]?.samples ? t('rolling5mTitle', { pct: Math.round(node.sanwang_rolling_5m[row.spKey].loss_percent), n: node.sanwang_rolling_5m[row.spKey].samples }) : ''"
                        >
                          {{ row.stat ? `${Math.round(row.stat.loss_percent)}%` : '—' }}
                          <small v-if="node.sanwang_rolling_5m?.[row.spKey]?.samples" class="sw-roll-hint">{{ t('rolling5mLabel', { pct: Math.round(node.sanwang_rolling_5m[row.spKey].loss_percent) }) }}</small>
                        </span>
                      </div>
                    </div>
                  </div>
                </article>
              </div>
            </div>

            <!-- TABLE VIEW (zero-overflow, sticky right actions) -->
            <div v-else class="table-wrap">
              <table class="nodes-table">
                <thead>
                  <tr>
                    <th class="hide-sm">
                      <input
                        type="checkbox"
                        :title="t('kpiSelectAll')"
                        :checked="filteredNodes.length > 0 && filteredNodes.every(n => selectedBatchIds.includes(n.id))"
                        @change="toggleSelectAllFiltered"
                      />
                    </th>
                    <th class="col-node">{{ t('colNode') }}</th>
                    <th>{{ t('colStatus') }}</th>
                    <th class="hide-sm">{{ t('colCpu') }}</th>
                    <th class="hide-sm">{{ t('colMemory') }}</th>
                    <th class="col-disk hide-sm">{{ t('colStorage') }}</th>
                    <th class="col-net hide-sm">{{ t('colNetwork') }}</th>
                    <th class="col-traffic hide-sm">{{ t('colTraffic') }}</th>
                    <th class="hide-sm">{{ t('colExpiryCost') }}</th>
                    <th class="col-actions">{{ t('colActions') }}</th>
                  </tr>
                </thead>
                <tbody>
                  <template v-for="node in filteredNodes" :key="node.id">
                  <tr :id="'admin-node-row-' + node.id">
                    <td class="hide-sm">
                      <input
                        type="checkbox"
                        :checked="selectedBatchIds.includes(node.id)"
                        @change="toggleBatchSelect(node.id)"
                      />
                    </td>
                    <td class="clickable-cell col-node" @click="toggleNodeDetail(node)">
                      <span class="node-name">
                        {{ node.metadata.name || node.telemetry?.hostname || node.id }}
                        <small v-if="nodeIpStackLabel(node)"> · {{ nodeIpStackLabel(node) }}</small>
                        <small v-if="isNodeInMaintenance(node)" class="warn"> · {{ t('inMaintenance') }}</small>
                        <small>
                          {{ fmtRegion(node.metadata.region) || node.telemetry?.os_name || t('noHeartbeatYet') }} · {{ node.id }}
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
                    <td class="hide-sm">
                      <template v-if="node.telemetry">
                        <div>{{ node.telemetry.cpu_percent.toFixed(1) }}%</div>
                        <div class="inline-bar"><div class="bar-fill" :class="barClass(node.telemetry.cpu_percent, true)" :style="{ width: `${Math.min(100, node.telemetry.cpu_percent)}%` }"></div></div>
                        <small v-if="node.telemetry.load_avg">{{ `${t('colLoad')} ${node.telemetry.load_avg[0].toFixed(2)}` }}</small>
                      </template>
                      <template v-else>—</template>
                    </td>
                    <td class="hide-sm">
                      <template v-if="node.telemetry && node.telemetry.memory_total_bytes">
                        <div>{{ bytes(node.telemetry.memory_used_bytes) }} / {{ bytes(node.telemetry.memory_total_bytes) }}</div>
                        <div class="inline-bar"><div class="bar-fill" :class="barClass((node.telemetry.memory_used_bytes / node.telemetry.memory_total_bytes) * 100)" :style="{ width: `${Math.min(100, (node.telemetry.memory_used_bytes / node.telemetry.memory_total_bytes) * 100)}%` }"></div></div>
                      </template>
                      <template v-else>—</template>
                    </td>
                    <td class="col-disk hide-sm">
                      <template v-if="node.telemetry && node.telemetry.disk_total_bytes">
                        <div>{{ bytes(node.telemetry.disk_used_bytes) }} / {{ bytes(node.telemetry.disk_total_bytes) }}</div>
                        <div class="inline-bar"><div class="bar-fill" :class="barClass((node.telemetry.disk_used_bytes / node.telemetry.disk_total_bytes) * 100)" :style="{ width: `${Math.min(100, (node.telemetry.disk_used_bytes / node.telemetry.disk_total_bytes) * 100)}%` }"></div></div>
                      </template>
                      <template v-else>—</template>
                    </td>
                    <td class="col-net hide-sm">
                      <template v-if="node.telemetry">
                        ↓ {{ rate(node.telemetry.network_rx_bps ?? 0) }}<br />
                        <small>↑ {{ rate(node.telemetry.network_tx_bps ?? 0) }}</small>
                      </template>
                      <template v-else>—</template>
                    </td>
                    <td class="col-traffic hide-sm">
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
                    <td class="hide-sm">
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
                    <td class="col-actions">
                      <div class="actions-cell-wrap">
                        <button class="mini" @click="toggleNodeDetail(node)">{{ expandedAdminIds.has(node.id) ? '−' : '+' }} {{ t('details') }}</button>
                        <button class="mini" @click="editNode(node)">{{ t('edit') }}</button>
                        <button class="mini" @click="rotate(node)">{{ t('rotate') }}</button>
                        <button class="mini danger" @click="removeNode(node)">{{ t('delete') }}</button>
                      </div>
                    </td>
                  </tr>
                  <tr class="expand-row">
                    <td colspan="10">
                      <div class="admin-fold" :class="{ open: expandedAdminIds.has(node.id) }" :inert="!expandedAdminIds.has(node.id)">
                        <div>
                          <div v-if="expandedAdminIds.has(node.id)" class="admin-expand-inner">
                            <div class="admin-expand-bar">
                              <div class="range-bar">
                                <button
                                  v-for="r in (['1h', '6h', '24h', '7d', '30d'] as const)"
                                  :key="r"
                                  type="button"
                                  class="nav-pill"
                                  :class="{ active: nodeRange(node.id) === r }"
                                  @click="loadAdminNodeMetrics(node.id, r)"
                                >
                                  {{ r }}
                                </button>
                              </div>
                              <div class="sw-inline-row">
                                <span v-if="node.telemetry?.sanwang" class="sw-seg-inline" role="group">
                                  <button
                                    type="button"
                                    :class="{ active: nodeSwVer(node) === 'v4' }"
                                    @click="switchNodeSwVer(node, 'v4')"
                                  >
                                    {{ t('swShortV4') }}
                                  </button>
                                  <button
                                    type="button"
                                    :class="{ active: nodeSwVer(node) === 'v6' }"
                                    :disabled="!nodeHasSanwangV6(node)"
                                    :title="nodeHasSanwangV6(node) ? t('labelIpv6') : t('swNoIpv6Tip')"
                                    @click="switchNodeSwVer(node, 'v6')"
                                  >
                                    {{ t('swShortV6') }}
                                  </button>
                                </span>
                                <button type="button" class="mini" :title="t('refresh')" @click="loadAdminNodeMetrics(node.id)">↻</button>
                              </div>
                            </div>

                            <div class="detail-meta-grid">
                              <article class="stat-card">
                                <span>{{ t('cardStatusUptime') }}</span>
                                <strong :class="online(node) ? 'green' : ''">{{ nodeStatusLabel(node) }}</strong>
                                <small>
                                  {{ node.telemetry ? formatDuration(lang, node.telemetry.uptime_seconds) : '—' }}
                                  · {{ age(node.last_seen) }}
                                </small>
                              </article>
                              <article class="stat-card">
                                <span>{{ t('cardLoadProcesses') }}</span>
                                <strong>{{ node.telemetry?.load_avg ? node.telemetry.load_avg.map(v => v.toFixed(2)).join(' / ') : t('unknown') }}</strong>
                                <small>
                                  {{ t('processesCount', { n: node.telemetry?.process_count ?? '—' }) }} ·
                                  {{ t('tempLabel', { val: node.telemetry?.temperature_celsius != null ? `${node.telemetry.temperature_celsius.toFixed(1)} °C` : t('unknown') }) }}
                                </small>
                              </article>
                              <article class="stat-card">
                                <span>{{ t('cardNetworkIp') }}</span>
                                <strong>{{ node.telemetry ? `↓ ${rate(node.telemetry.network_rx_bps ?? 0)}` : '—' }}</strong>
                                <small>
                                  ↑ {{ node.telemetry ? rate(node.telemetry.network_tx_bps ?? 0) : '—' }} ·
                                  IPv4: {{ node.telemetry?.ipv4 || t('unknown') }}
                                  <template v-if="node.telemetry?.ipv6"> · IPv6: {{ node.telemetry.ipv6 }}</template>
                                </small>
                              </article>
                              <article class="stat-card">
                                <span>{{ t('cardTrafficSwap') }}</span>
                                <strong>
                                  {{ bytes(effectiveUsedBytes(node)) }}
                                  <small v-if="calibrationOffsetBytes(node) > 0" class="muted"> · {{ t('calibrationBadge') }}</small>
                                </strong>
                                <small>
                                  <template v-if="node.metadata.traffic_quota_bytes">
                                    {{ t('quotaLabel', { total: bytes(node.metadata.traffic_quota_bytes), pct: trafficPercent(node)?.toFixed(1) ?? '0' }) }}
                                  </template>
                                  <template v-else>{{ t('noQuotaConfigured') }}</template>
                                  · {{ t('swapLabel', { val: node.telemetry?.swap_total_bytes ? `${bytes(node.telemetry.swap_used_bytes ?? 0)} / ${bytes(node.telemetry.swap_total_bytes)}` : '0 B' }) }}
                                </small>
                              </article>
                            </div>

                            <div v-if="nodeValuation(node)" class="summary-strip">
                              <span class="summary-item">{{ t('cycleTotalLabel', { val: fmtMoney(nodeValuation(node)!.price, nodeValuation(node)!.currency) }) }}</span>
                              <template v-if="nodeValuation(node)!.dailyCost != null">
                                <span class="summary-sep">·</span>
                                <span class="summary-item">{{ t('dailyCostLabel', { val: fmtMoney(nodeValuation(node)!.dailyCost!, nodeValuation(node)!.currency) }) }}</span>
                              </template>
                              <template v-if="nodeValuation(node)!.remainingValue != null">
                                <span class="summary-sep">·</span>
                                <span class="summary-item">{{ t('remainingValueShort', { val: fmtMoney(nodeValuation(node)!.remainingValue!, nodeValuation(node)!.currency) }) }}</span>
                              </template>
                              <template v-if="node.telemetry?.cpu_cores?.length && nodeValuation(node)!.monthlyCost > 0">
                                <span class="summary-sep">·</span>
                                <span class="summary-item">{{ t('unitCostCpu', { val: fmtMoney(nodeValuation(node)!.monthlyCost / node.telemetry.cpu_cores.length, nodeValuation(node)!.currency) }) }}</span>
                              </template>
                              <template v-if="node.telemetry?.memory_total_bytes && nodeValuation(node)!.monthlyCost > 0">
                                <span class="summary-sep">·</span>
                                <span class="summary-item">{{ t('unitCostRam', { val: fmtMoney(nodeValuation(node)!.monthlyCost / (node.telemetry.memory_total_bytes / 1024 ** 3), nodeValuation(node)!.currency) }) }}</span>
                              </template>
                            </div>

                            <section v-if="adminChartsMap[node.id]" class="charts-grid">
                              <MetricChart :title="t('chartCpuTitle')" :timestamps="adminChartsMap[node.id].timestamps" :series="adminChartsMap[node.id].cpu" :max-cap="100" :format-value="pct" />
                              <MetricChart :title="t('chartMemTitle')" :timestamps="adminChartsMap[node.id].timestamps" :series="adminChartsMap[node.id].mem" :max-cap="100" :format-value="pct" />
                              <MetricChart :title="t('chartNetTitle')" :timestamps="adminChartsMap[node.id].timestamps" :series="adminChartsMap[node.id].net" :format-value="rate" />
                              <MetricChart :title="t('chartDiskIoTitle', { range: nodeRange(node.id) })" :timestamps="adminChartsMap[node.id].timestamps" :series="adminChartsMap[node.id].io" :format-value="rate" />
                              <MetricChart
                                v-if="adminChartsMap[node.id].swTimestamps.length"
                                :title="t('chartSanwangLatencyTitle')"
                                :timestamps="adminChartsMap[node.id].swTimestamps"
                                :series="adminChartsMap[node.id].swLatency"
                                :format-value="fmtMs"
                              />
                              <MetricChart
                                v-if="adminChartsMap[node.id].swTimestamps.length"
                                :title="t('chartSanwangLossTitle')"
                                :timestamps="adminChartsMap[node.id].swTimestamps"
                                :series="adminChartsMap[node.id].swLoss"
                                :fixed-max="100"
                                :format-value="fmtLossPct"
                              />
                            </section>

                            <section v-if="node.telemetry?.containers?.length" class="panel">
                              <div class="panel-head">
                                <div>
                                  <div class="eyebrow">{{ t('dockerEyebrow') }}</div>
                                  <h2>{{ t('containersHeading') }} <span>{{ node.telemetry.containers.length }}</span></h2>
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
                                    <tr v-for="c in node.telemetry.containers" :key="c.id">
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
                        </div>
                      </div>
                    </td>
                  </tr>
                  </template>
                </tbody>
              </table>
            </div>
          </section>
      </template>

      <!-- LEDGER TAB -->
      <template v-else-if="tab === 'ledger'">
        <LedgerPanel :nodes="nodes" />
      </template>

      <!-- CHECKS TAB (decomposed) -->
      <template v-else-if="tab === 'checks'">
        <ChecksPanel :request="request" section="checks" @changed="refresh" />
      </template>

      <!-- SANWANG & THRESHOLDS TAB -->
      <template v-else-if="tab === 'sanwang'">
        <ChecksPanel :request="request" section="sanwang" @changed="refresh" />
      </template>

      <!-- PUBLIC STATUS POLICY & ANNOUNCEMENTS TAB -->
      <template v-else-if="tab === 'status_policy'">
        <ChecksPanel :request="request" section="status_policy" @changed="refresh" />
      </template>

      <!-- ALERTS TAB -->
      <template v-else-if="tab === 'alerts'">
        <AlertsPanel :request="request" :node-ids="nodes.map(n => n.id)" @changed="refresh" />
      </template>

      <!-- PER-NODE ROUTE TRACE TAB -->
      <template v-else-if="tab === 'route'">
        <DiagPanel
          :request="request"
          mode="route"
          :nodes="nodes.map(n => ({ id: n.id, name: n.metadata.name || n.id, online: online(n) }))"
        />
      </template>

      <!-- PER-NODE IP UNLOCK TAB -->
      <template v-else-if="tab === 'unlock'">
        <DiagPanel
          :request="request"
          mode="unlock"
          :nodes="nodes.map(n => ({ id: n.id, name: n.metadata.name || n.id, online: online(n) }))"
        />
      </template>

      <!-- PRESET TASKS & YAML/TOKENS TAB -->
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

      <!-- APPEARANCE TAB (merged with Theme Packs) -->
      <template v-else-if="tab === 'appearance'">
        <AppearancePanel
          :request="request"
          :csrf="csrf"
          @updated="onAppearanceUpdated"
        />
        <Themes :request="request" :current="theme" @select="setTheme" />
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
            <label>
              {{ t('fieldRegionCountry') }}
              <SearchCombobox
                v-model="regionCountry"
                :options="countryOptions"
                :placeholder="t('fieldRegionCountryPh')"
                :custom-label="t('comboUseCustom')"
                :empty-label="t('comboEmpty')"
                :aria-label="t('fieldRegionCountry')"
                @select="onCountrySelect"
              />
            </label>
            <label>
              {{ t('fieldRegionCity') }}
              <SearchCombobox
                v-model="regionCity"
                :options="cityOptions"
                :placeholder="t('fieldRegionCityPh')"
                :custom-label="t('comboUseCustom')"
                :empty-label="t('comboEmpty')"
                :aria-label="t('fieldRegionCity')"
              />
            </label>
            <label>
              {{ t('fieldProvider') }}
              <SearchCombobox
                v-model="metadata.provider"
                :options="providerOptions"
                :placeholder="t('fieldProviderPh')"
                :custom-label="t('comboUseCustom')"
                :empty-label="t('comboEmpty')"
                :aria-label="t('fieldProvider')"
              />
            </label>
            <label>{{ t('fieldPrice') }}<input v-model.number="metadata.price_amount" type="number" min="0" step="0.01" /></label>
            <label>
              {{ t('fieldCurrency') }}
              <select v-model="metadata.currency">
                <option v-for="cur in currencyOptions" :key="cur" :value="cur">{{ cur }}</option>
              </select>
            </label>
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

    <NodeDrawer
      :open="!!adminDrawerNode"
      :has-prev="adminDrawerHasPrev"
      :has-next="adminDrawerHasNext"
      :aria-label="adminDrawerNode?.metadata.name || adminDrawerNode?.id"
      @close="closeAdminDrawer"
      @prev="prevAdminDrawerNode"
      @next="nextAdminDrawerNode"
    >
      <template #header>
        <template v-if="adminDrawerNode">
          <strong>
            <i class="status-dot" :class="adminDrawerNode.status === 'suspected' ? 'is-suspected' : online(adminDrawerNode) ? 'is-online' : 'is-offline'"></i>
            {{ adminDrawerNode.metadata.name || adminDrawerNode.telemetry?.hostname || adminDrawerNode.id }}
          </strong>
          <small>
            {{
              [
                nodeStatusLabel(adminDrawerNode),
                fmtRegion(adminDrawerNode.metadata.region, false) || adminDrawerNode.telemetry?.os_name || '',
                adminDrawerNode.metadata.provider || '',
                adminDrawerNode.telemetry?.agent_version ? t('agentVerLabel', { ver: adminDrawerNode.telemetry.agent_version }) : '',
              ]
                .filter(Boolean)
                .join(' · ')
            }}
          </small>
        </template>
      </template>

      <template v-if="adminDrawerNode">
        <div class="metric-2x2">
          <div class="m-tile">
            <div class="m-tile-head"><span>{{ t('colCpu') }}</span><b>{{ adminDrawerNode.telemetry ? `${adminDrawerNode.telemetry.cpu_percent.toFixed(1)}%` : '—' }}</b></div>
            <div class="m-bar cpu"><i :style="{ width: `${Math.min(100, adminDrawerNode.telemetry?.cpu_percent ?? 0)}%` }"></i></div>
            <div class="m-tile-sub">{{ adminDrawerNode.telemetry?.load_avg ? `${t('colLoad')} ${adminDrawerNode.telemetry.load_avg[0].toFixed(2)}` : '—' }}</div>
          </div>
          <div class="m-tile">
            <div class="m-tile-head"><span>{{ t('colMemory') }}</span><b>{{ adminDrawerNode.telemetry?.memory_total_bytes ? `${((adminDrawerNode.telemetry.memory_used_bytes / adminDrawerNode.telemetry.memory_total_bytes) * 100).toFixed(0)}%` : '—' }}</b></div>
            <div class="m-bar mem"><i :style="{ width: `${Math.min(100, adminDrawerNode.telemetry?.memory_total_bytes ? (adminDrawerNode.telemetry.memory_used_bytes / adminDrawerNode.telemetry.memory_total_bytes) * 100 : 0)}%` }"></i></div>
            <div class="m-tile-sub">{{ adminDrawerNode.telemetry?.memory_total_bytes ? `${bytes(adminDrawerNode.telemetry.memory_used_bytes)}/${bytes(adminDrawerNode.telemetry.memory_total_bytes)}` : '—' }}</div>
          </div>
          <div class="m-tile">
            <div class="m-tile-head"><span>{{ t('colStorage') }}</span><b>{{ adminDrawerNode.telemetry?.disk_total_bytes ? `${((adminDrawerNode.telemetry.disk_used_bytes / adminDrawerNode.telemetry.disk_total_bytes) * 100).toFixed(0)}%` : '—' }}</b></div>
            <div class="m-bar disk"><i :style="{ width: `${Math.min(100, adminDrawerNode.telemetry?.disk_total_bytes ? (adminDrawerNode.telemetry.disk_used_bytes / adminDrawerNode.telemetry.disk_total_bytes) * 100 : 0)}%` }"></i></div>
            <div class="m-tile-sub">{{ adminDrawerNode.telemetry?.disk_total_bytes ? `${bytes(adminDrawerNode.telemetry.disk_used_bytes)}/${bytes(adminDrawerNode.telemetry.disk_total_bytes)}` : '—' }}</div>
          </div>
          <div class="m-tile">
            <div class="m-tile-head"><span>{{ t('colTraffic') }}</span><b>{{ bytes(effectiveUsedBytes(adminDrawerNode)) }}</b></div>
            <div class="m-bar net"><i :style="{ width: `${Math.min(100, trafficPercent(adminDrawerNode) ?? (effectiveUsedBytes(adminDrawerNode) ? 35 : 0))}%` }"></i></div>
            <div class="m-tile-sub">{{ adminDrawerNode.telemetry ? `↑ ${rate(adminDrawerNode.telemetry.network_tx_bps ?? 0)} ↓ ${rate(adminDrawerNode.telemetry.network_rx_bps ?? 0)}` : '—' }}</div>
          </div>
        </div>

        <div v-if="adminDrawerNode.telemetry?.sanwang" class="nc-carriers" style="border-top: 0; padding-top: 0; margin-top: 0">
          <div class="nc-carriers-head">
            <small class="sw-city-tag">{{ t('statusDirection') }}</small>
            <span class="sw-seg-inline" role="group">
              <button type="button" :class="{ active: nodeSwVer(adminDrawerNode) === 'v4' }" @click.stop="switchNodeSwVer(adminDrawerNode, 'v4')">{{ t('swShortV4') }}</button>
              <button type="button" :class="{ active: nodeSwVer(adminDrawerNode) === 'v6' }" :disabled="!nodeHasSanwangV6(adminDrawerNode)" @click.stop="switchNodeSwVer(adminDrawerNode, 'v6')">{{ t('swShortV6') }}</button>
            </span>
          </div>
          <div class="sw-rows">
            <div
              v-for="row in [
                { k: 'ct', label: t('carrierCt'), stat: nodeSwVer(adminDrawerNode) === 'v6' ? adminDrawerNode.telemetry.sanwang.ct_v6 : adminDrawerNode.telemetry.sanwang.ct, spKey: nodeSwVer(adminDrawerNode) === 'v6' ? 'ct_v6' : 'ct' },
                { k: 'cu', label: t('carrierCu'), stat: nodeSwVer(adminDrawerNode) === 'v6' ? adminDrawerNode.telemetry.sanwang.cu_v6 : adminDrawerNode.telemetry.sanwang.cu, spKey: nodeSwVer(adminDrawerNode) === 'v6' ? 'cu_v6' : 'cu' },
                { k: 'cm', label: t('carrierCm'), stat: nodeSwVer(adminDrawerNode) === 'v6' ? adminDrawerNode.telemetry.sanwang.cm_v6 : adminDrawerNode.telemetry.sanwang.cm, spKey: nodeSwVer(adminDrawerNode) === 'v6' ? 'cm_v6' : 'cm' },
              ]"
              :key="'adrw-sw-' + row.k + '-' + nodeSwVer(adminDrawerNode)"
              class="sw-row-item"
            >
              <span class="sw-row-label">
                <b>{{ row.label }}</b>
                <small class="sw-row-city">· {{ formatAdminCarrierCity(adminDrawerNode, row.spKey) }}</small>
              </span>
              <svg class="sw-row-spark" viewBox="0 0 88 18" preserveAspectRatio="none" aria-hidden="true">
                <line x1="0" y1="9" x2="88" y2="9" class="sw-spark-base" />
                <path
                  v-if="buildCarrierSparkAreaPath(adminDrawerNode.sanwang_sparklines?.[row.spKey], 88, 18)"
                  :d="buildCarrierSparkAreaPath(adminDrawerNode.sanwang_sparklines?.[row.spKey], 88, 18)"
                  class="sw-spark-area"
                />
                <path
                  v-if="buildCarrierSparkPath(adminDrawerNode.sanwang_sparklines?.[row.spKey], 88, 18)"
                  :d="buildCarrierSparkPath(adminDrawerNode.sanwang_sparklines?.[row.spKey], 88, 18)"
                  class="sw-spark-line"
                />
              </svg>
              <b class="sw-row-ms">{{ row.stat?.avg_ms != null ? `${Math.round(row.stat.avg_ms)}ms` : '—' }}</b>
              <span class="sw-row-loss">{{ row.stat ? `${Math.round(row.stat.loss_percent)}%` : '—' }}</span>
            </div>
          </div>
        </div>

        <div class="range-bar">
          <button v-for="r in (['1h', '6h', '24h', '7d', '30d'] as const)" :key="r" type="button" class="nav-pill" :class="{ active: nodeRange(adminDrawerNode.id) === r }" @click="loadAdminNodeMetrics(adminDrawerNode.id, r)">{{ r }}</button>
        </div>

        <div v-if="adminChartsMap[adminDrawerNode.id]" class="drawer-charts-grid">
          <MetricChart :title="t('chartCpuTitle')" :timestamps="adminChartsMap[adminDrawerNode.id].timestamps" :series="adminChartsMap[adminDrawerNode.id].cpu" :max-cap="100" :format-value="pct" />
          <MetricChart :title="t('chartMemTitle')" :timestamps="adminChartsMap[adminDrawerNode.id].timestamps" :series="adminChartsMap[adminDrawerNode.id].mem" :max-cap="100" :format-value="pct" />
          <MetricChart :title="t('chartNetTitle')" :timestamps="adminChartsMap[adminDrawerNode.id].timestamps" :series="adminChartsMap[adminDrawerNode.id].net" :format-value="rate" />
          <MetricChart :title="t('chartDiskIoTitle', { range: nodeRange(adminDrawerNode.id) })" :timestamps="adminChartsMap[adminDrawerNode.id].timestamps" :series="adminChartsMap[adminDrawerNode.id].io" :format-value="rate" />
          <template v-if="adminChartsMap[adminDrawerNode.id].swTimestamps.length">
            <MetricChart :title="t('chartSanwangLatencyTitle')" :timestamps="adminChartsMap[adminDrawerNode.id].swTimestamps" :series="adminChartsMap[adminDrawerNode.id].swLatency" :format-value="fmtMs" />
            <MetricChart :title="t('chartSanwangLossTitle')" :timestamps="adminChartsMap[adminDrawerNode.id].swTimestamps" :series="adminChartsMap[adminDrawerNode.id].swLoss" :fixed-max="100" :format-value="fmtLossPct" />
          </template>
        </div>
      </template>
    </NodeDrawer>
  </main>
</template>
