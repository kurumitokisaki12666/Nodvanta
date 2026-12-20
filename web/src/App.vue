<script setup lang="ts">
import {applyTheme,builtins,packs,loadThemes} from "./themes"
import { computed, onMounted, ref } from 'vue'
import MetricChart from './components/MetricChart.vue'
import AlertsPanel from './components/AlertsPanel.vue'
import ChecksPanel from './components/ChecksPanel.vue'
import PublicStatusView from './components/PublicStatusView.vue'
import OtpPanel from "./components/OtpPanel.vue"
import ToolsPanel from './components/ToolsPanel.vue'
import { translate, type Lang } from './i18n'

type Tab = 'nodes' | 'checks' | 'alerts' | 'tools' | 'security' | 'backup'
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
    mode?: string
    available?: boolean
    error?: string | null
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
  notes: '',
  public: false,
})

const tab = ref<Tab>('nodes')
const isPublicStatusRoute = ref(window.location.pathname === '/status')
const lang = ref<Lang>((localStorage.getItem('nodvanta_lang') as Lang) === 'en' ? 'en' : 'zh')
const theme = ref<string>(
  builtins.includes(localStorage.getItem('nodvanta_theme') || '')
    ? (localStorage.getItem('nodvanta_theme') as string)
    : 'dark',
)
const t = (key: string) => translate(lang.value, key)

function toggleLang() {
  lang.value = lang.value === 'zh' ? 'en' : 'zh'
  localStorage.setItem('nodvanta_lang', lang.value)
}

function setTheme(next: string) {
  theme.value = next
  localStorage.setItem('nodvanta_theme', next)
  applyTheme(next)
}

function toggleTheme() {
  const keys=[...builtins,...packs.value.map(p=>p.name)]
  setTheme(keys[(keys.indexOf(theme.value)+1)%keys.length])
}

const themeButtonLabel = computed(() => {
  if(theme.value==='frost')return lang.value==='zh'?'磨砂':'Frost'
  if(!builtins.includes(theme.value))return theme.value
  if (theme.value === 'kurumi') return lang.value === 'zh' ? '狂三' : 'Kurumi'
  if (theme.value === 'light') return lang.value === 'zh' ? '浅色' : 'Light'
  return lang.value === 'zh' ? '深色' : 'Dark'
})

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
  { label: 'CPU', color: '#83e5c0', values: metricsSeries.value?.points.map(p => p.cpu_percent) ?? [] },
])
const memChartSeries = computed(() => [
  {
    label: 'RAM',
    color: '#6bb8ff',
    values:
      metricsSeries.value?.points.map(p =>
        p.mem_total_bytes > 0 ? (p.mem_used_bytes / p.mem_total_bytes) * 100 : 0,
      ) ?? [],
  },
])
const ioSeries = computed(()=>[
 { label:'Read',color:'var(--accent)',values:metricsSeries.value?.points.map(p=>p.io_read)??[] },
 { label:'Write',color:'var(--text-secondary)',values:metricsSeries.value?.points.map(p=>p.io_write)??[] },
])
const diskChartSeries = computed(() => [
  {
    label: 'Disk',
    color: '#f2b880',
    values:
      metricsSeries.value?.points.map(p =>
        p.disk_total_bytes > 0 ? (p.disk_used_bytes / p.disk_total_bytes) * 100 : 0,
      ) ?? [],
  },
])
const netChartSeries = computed(() => [
  { label: 'RX', color: '#83e5c0', values: metricsSeries.value?.points.map(p => p.net_rx_bps) ?? [] },
  { label: 'TX', color: '#c49bff', values: metricsSeries.value?.points.map(p => p.net_tx_bps) ?? [] },
])

const rate = (bps: number) => `${bytes(bps)}/s`
const pct = (v: number) => `${v.toFixed(1)}%`
const trafficPercent = (node: Node) => {
  const quota = node.metadata.traffic_quota_bytes
  const used = node.monthly_traffic?.total_bytes ?? 0
  if (!quota || quota <= 0) return null
  return Math.min(100, (used / quota) * 100)
}

async function openNodeDetail(node: Node) {
  selectedNodeId.value = node.id
  await loadNodeMetrics()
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
    error.value = e instanceof Error ? e.message : 'Failed to load metrics history'
  } finally {
    metricsLoading.value = false
  }
}

const sanwangChart = computed(() => {
  const s = sanwangSeries.value
  if (!s) return { timestamps: [] as number[], latency: [], loss: [] }
  const tsSet = new Set<number>()
  for (const p of [...s.ct, ...s.cu, ...s.cm]) tsSet.add(p.ts)
  const timestamps = Array.from(tsSet).sort((a, b) => a - b)
  const pick = (arr: SanwangPoint[], key: 'avg_ms' | 'loss_percent') => {
    const m = new Map<number, number>()
    for (const p of arr) m.set(p.ts, key === 'avg_ms' ? (p.avg_ms ?? 0) : p.loss_percent)
    return timestamps.map(t => m.get(t) ?? 0)
  }
  return {
    timestamps,
    latency: [
      { label: '电信 (ms)', color: '#22c55e', values: pick(s.ct, 'avg_ms') },
      { label: '联通 (ms)', color: '#60a5fa', values: pick(s.cu, 'avg_ms') },
      { label: '移动 (ms)', color: '#f59e0b', values: pick(s.cm, 'avg_ms') },
    ],
    loss: [
      { label: '电信丢包 (%)', color: '#22c55e', values: pick(s.ct, 'loss_percent') },
      { label: '联通丢包 (%)', color: '#60a5fa', values: pick(s.cu, 'loss_percent') },
      { label: '移动丢包 (%)', color: '#f59e0b', values: pick(s.cm, 'loss_percent') },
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
  return t(s)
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
  const totals = new Map<string, number>()
  for (const n of nodes.value) {
    const mc = monthlyCost(n.metadata)
    if (mc > 0) {
      const cur = (n.metadata.currency || 'USD').toUpperCase()
      totals.set(cur, (totals.get(cur) ?? 0) + mc)
    }
  }
  if (!totals.size) return '—'
  return Array.from(totals.entries())
    .map(([cur, sum]) => `${cur} ${sum.toFixed(2)}`)
    .join(' · ')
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
  if (!iso) return 'Never'
  const s = Math.max(0, Math.floor((now.value - Date.parse(iso)) / 1000))
  return s < 60 ? `${s}s ago` : s < 3600 ? `${Math.floor(s / 60)}m ago` : `${Math.floor(s / 3600)}h ago`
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
      throw new Error(
        r.status === 429 ? 'Too many attempts. Wait before trying again.' : 'Invalid credentials or TOTP.',
      )
    }
    const result = (await r.json()) as { csrf_token: string }
    csrf.value = result.csrf_token
    loggedIn.value = true
    loginForm.value.password = '';loginForm.value.otp=''
    await refresh()
  } catch (e) {
    error.value = e instanceof Error ? e.message : 'Login failed'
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
    }
    error.value = ''
  } catch (e) {
    error.value = e instanceof Error ? e.message : 'API unavailable'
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
    selectedNodeId.value = null
  }
  error.value = ''
  statusMsg.value = ''
  if (next === 'security') {
    void loadSecurityData()
  }
}

async function createNode() {
  error.value = ''
  const payload = {
    ...metadata.value,
    tags: tagsText.value
      .split(',')
      .map(tag => tag.trim())
      .filter(Boolean),
    expires_on: metadata.value.expires_on || null,
  }
  try {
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
    creating.value = false
    nodeId.value = ''
    editingId.value = null
    metadata.value = emptyMeta()
    tagsText.value = ''
    await refresh()
  } catch (e) {
    error.value = e instanceof Error ? e.message : 'Could not save node'
  }
}

function editNode(node: Node) {
  editingId.value = node.id
  nodeId.value = node.id
  metadata.value = { ...node.metadata, expires_on: node.metadata.expires_on || null }
  tagsText.value = node.metadata.tags.join(', ')
  creating.value = true
}

async function removeNode(node: Node) {
  if (!window.confirm(`Delete node ${node.id}? This revokes its token.`)) return
  try {
    await request(`/api/v1/nodes/${encodeURIComponent(node.id)}`, { method: 'DELETE' })
    await refresh()
  } catch (e) {
    error.value = e instanceof Error ? e.message : 'Delete failed'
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
    error.value = e instanceof Error ? e.message : 'Token rotation failed'
  }
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    statusMsg.value = 'Copied to clipboard.'
  } catch {
    error.value = 'Clipboard access is unavailable; select and copy manually.'
  }
}

const installScriptCommand = computed(
  () =>
    `curl -fsSL https://raw.githubusercontent.com/kurumitokisaki12666/Nodvanta/main/scripts/install-agent.sh | sudo env NODVANTA_SERVER='${window.location.origin}' NODVANTA_NODE_ID='${enrollmentId.value || 'your-node-id'}' NODVANTA_NODE_TOKEN='${createdToken.value}' sh`,
)

const binaryRunCommand = computed(
  () =>
    `NODVANTA_SERVER='${window.location.origin}' NODVANTA_NODE_ID='${enrollmentId.value || 'your-node-id'}' NODVANTA_NODE_TOKEN='${createdToken.value}' /usr/local/bin/nodvanta-agent`,
)

async function submitPasswordChange() {
  error.value = ''
  statusMsg.value = ''
  if (pwForm.value.new_password !== pwForm.value.confirm_password) {
    error.value = 'New password and confirmation do not match.'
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
    statusMsg.value = 'Password updated successfully.'
    await loadSecurityData()
  } catch (e) {
    error.value = e instanceof Error ? e.message : 'Password change failed'
  } finally {
    pwBusy.value = false
  }
}

async function revokeSession(s: SessionInfo) {
  if (!window.confirm(s.current ? 'Revoke your current session and sign out?' : `Revoke session ${s.id}?`)) return
  try {
    await request(`/api/v1/auth/sessions/${encodeURIComponent(s.id)}`, { method: 'DELETE' })
    if (s.current) {
      loggedIn.value = false
      csrf.value = ''
    } else {
      await loadSecurityData()
    }
  } catch (e) {
    error.value = e instanceof Error ? e.message : 'Session revocation failed'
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
    statusMsg.value = 'Backup exported (node tokens are excluded by design).'
  } catch (e) {
    error.value = e instanceof Error ? e.message : 'Export failed'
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
    error.value = 'Select a backup JSON file or paste backup JSON first.'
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
    statusMsg.value = `Import complete: ${importResult.value.created_nodes} created, ${importResult.value.updated_nodes} updated.`
    await refresh()
  } catch (e) {
    error.value = e instanceof Error ? e.message : 'Import failed'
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
  window.setInterval(() => {
    now.value = Date.now()
  }, 1000)
  window.setInterval(() => {
    void refresh()
  }, 15_000)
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
      <p class="eyebrow">NODVANTA · {{ lang === 'zh' ? '管理员登录' : 'ADMIN' }}</p>
      <h1>{{ t('signIn') }}</h1>
      <p class="hint">{{ lang === 'zh' ? '登录以管理服务器探针、检测任务与告警规则。' : 'Sign in to manage your server probes.' }}</p>
      <label>{{ lang === 'zh' ? '用户名' : 'Username' }}<input v-model="loginForm.username" autocomplete="username" required /></label>
      <label>{{ lang === 'zh' ? '密码' : 'Password' }}<input v-model="loginForm.password" type="password" autocomplete="current-password" required minlength="12" /></label>
<label>TOTP · 仅绑定后填写<input v-model="loginForm.otp" inputmode="numeric" autocomplete="one-time-code" maxlength="6"/></label>
      <p v-if="error" class="error">{{ error }}</p>
      <button class="primary" :disabled="loading">{{ loading ? (lang === 'zh' ? '加载中…' : 'Loading…') : t('signIn') }}</button>
      <p class="hint recovery-note">
        {{ lang === 'zh'
          ? '密码找回仅支持服务端宿主机 CLI 重置：设置 NODVANTA_ADMIN_PASSWORD 后运行 nodvanta-server --reset-admin-password。'
          : 'Password recovery is CLI-only on the server host: set NODVANTA_ADMIN_PASSWORD and run nodvanta-server --reset-admin-password.' }}
      </p>
    </form>
  </main>

  <main v-else class="shell">
    <aside class="rail">
      <div class="rail-icons">
        <button type="button" :class="{ active: tab === 'nodes' }" :title="t('nodes')" @click="switchTab('nodes')">▦</button>
        <button type="button" :class="{ active: tab === 'checks' }" :title="t('checks')" @click="switchTab('checks')">◎</button>
        <button type="button" :class="{ active: tab === 'alerts' }" :title="t('alerts')" @click="switchTab('alerts')">⚠</button>
        <button type="button" :class="{ active: tab === 'tools' }" :title="t('tools')" @click="switchTab('tools')">⚙</button>
        <button type="button" :class="{ active: tab === 'security' }" :title="t('security')" @click="switchTab('security')">⛨</button>
        <button type="button" :class="{ active: tab === 'backup' }" :title="t('backup')" @click="switchTab('backup')">⇪</button>
      </div>
    </aside>

    <section class="content">
      <header class="topbar">
        <div class="wordmark">NODVANTA <span>INFRASTRUCTURE</span></div>
        <div class="top-nav">
          <button type="button" class="nav-pill" :class="{ active: tab === 'nodes' }" @click="switchTab('nodes')">{{ t('nodes') }}</button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'checks' }" @click="switchTab('checks')">{{ t('checks') }}</button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'alerts' }" @click="switchTab('alerts')">
            {{ t('alerts') }}<template v-if="alertSummary.active_count"> ({{ alertSummary.active_count }})</template>
          </button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'tools' }" @click="switchTab('tools')">{{ t('tools') }}</button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'security' }" @click="switchTab('security')">{{ t('security') }}</button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'backup' }" @click="switchTab('backup')">{{ t('backup') }}</button>
          <a class="nav-pill" href="/status" target="_blank" rel="noopener">{{ t('publicStatus') }} ↗</a>
          <button type="button" class="text-button" @click="toggleTheme">{{ themeButtonLabel }}</button>
          <button type="button" class="text-button" @click="toggleLang">{{ lang === 'zh' ? 'EN' : '中文' }}</button>
          <button type="button" class="text-button" @click="logout">{{ t('signOut') }}</button>
        </div>
      </header>

      <p v-if="error" class="notice">{{ error }}</p>
      <p v-if="statusMsg" class="notice ok">{{ statusMsg }}</p>

      <!-- NODES TAB -->
      <template v-if="tab === 'nodes'">
        <!-- NODE DETAIL VIEW -->
        <template v-if="selectedNode">
          <div class="page-head">
            <div>
              <button type="button" class="text-button back-btn" @click="selectedNodeId = null">← Back to Fleet</button>
              <div class="eyebrow">NODE TELEMETRY <span>·</span> {{ selectedNode.id }}</div>
              <h1>{{ selectedNode.metadata.name || selectedNode.telemetry?.hostname || selectedNode.id }}</h1>
              <p>
                {{ selectedNode.telemetry?.os_name || 'No telemetry yet' }}
                <template v-if="selectedNode.telemetry?.kernel_version"> · Kernel {{ selectedNode.telemetry.kernel_version }}</template>
                <template v-if="selectedNode.telemetry?.arch"> ({{ selectedNode.telemetry.arch }})</template>
                <template v-if="selectedNode.telemetry?.agent_version"> · Agent v{{ selectedNode.telemetry.agent_version }}</template>
              </p>
            </div>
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
              <button type="button" class="refresh" @click="refresh">↻</button>
            </div>
          </div>

          <div class="detail-meta-grid">
            <article class="stat-card">
              <span>STATUS &amp; UPTIME</span>
              <strong :class="online(selectedNode) ? 'green' : ''">{{ online(selectedNode) ? 'Online' : selectedNode.last_seen ? 'Offline' : 'Pending' }}</strong>
              <small>
                {{ selectedNode.telemetry ? `${Math.floor(selectedNode.telemetry.uptime_seconds / 86400)}d ${Math.floor((selectedNode.telemetry.uptime_seconds % 86400) / 3600)}h` : '—' }}
                · {{ age(selectedNode.last_seen) }}
              </small>
            </article>
            <article class="stat-card">
              <span>LOAD &amp; PROCESSES</span>
              <strong>{{ selectedNode.telemetry?.load_avg ? selectedNode.telemetry.load_avg.map(v => v.toFixed(2)).join(' / ') : 'Unknown' }}</strong>
              <small>
                Processes: {{ selectedNode.telemetry?.process_count ?? '—' }} ·
                Temp: {{ selectedNode.telemetry?.temperature_celsius != null ? `${selectedNode.telemetry.temperature_celsius.toFixed(1)} °C` : 'Unknown' }}
              </small>
            </article>
            <article class="stat-card">
              <span>NETWORK &amp; IP</span>
              <strong>{{ selectedNode.telemetry ? `↓ ${rate(selectedNode.telemetry.network_rx_bps ?? 0)}` : '—' }}</strong>
              <small>
                ↑ {{ selectedNode.telemetry ? rate(selectedNode.telemetry.network_tx_bps ?? 0) : '—' }} ·
                IPv4: {{ selectedNode.telemetry?.ipv4 || 'Unknown' }}
                <template v-if="selectedNode.telemetry?.ipv6"> · IPv6: {{ selectedNode.telemetry.ipv6 }}</template>
              </small>
            </article>
            <article class="stat-card">
              <span>MONTHLY TRAFFIC &amp; SWAP</span>
              <strong>{{ selectedNode.monthly_traffic ? bytes(selectedNode.monthly_traffic.total_bytes) : '0 B' }}</strong>
              <small>
                <template v-if="selectedNode.metadata.traffic_quota_bytes">
                  Quota: {{ bytes(selectedNode.metadata.traffic_quota_bytes) }} ({{ trafficPercent(selectedNode)?.toFixed(1) }}%)
                </template>
                <template v-else>No quota configured</template>
                · Swap: {{ selectedNode.telemetry?.swap_total_bytes ? `${bytes(selectedNode.telemetry.swap_used_bytes ?? 0)} / ${bytes(selectedNode.telemetry.swap_total_bytes)}` : '0 B' }}
              </small>
            </article>
          </div>

          <p v-if="selectedNode.telemetry?.sanwang?.available === false" class="notice">
            三网探测不可用（{{ (selectedNode.telemetry.sanwang.mode || 'icmp').toUpperCase() }}）：{{ selectedNode.telemetry.sanwang.error || '权限不足，请检查 CAP_NET_RAW' }}
          </p>

          <section class="charts-grid">
            <MetricChart title="CPU Utilization (%)" :timestamps="chartTimestamps" :series="cpuChartSeries" :fixed-max="100" :format-value="pct" />
            <MetricChart title="Memory Utilization (%)" :timestamps="chartTimestamps" :series="memChartSeries" :fixed-max="100" :format-value="pct" />
            <MetricChart title="Network Throughput (B/s)" :timestamps="chartTimestamps" :series="netChartSeries" :format-value="rate" />
            <MetricChart title="Disk I/O" :timestamps="chartTimestamps" :series="ioSeries" :format-value="rate" />
            <MetricChart title="Disk Utilization (%)" :timestamps="chartTimestamps" :series="diskChartSeries" :fixed-max="100" :format-value="pct" />
            <MetricChart
              v-if="sanwangChart.timestamps.length"
              title="三网延迟（机器 → 国内）"
              :timestamps="sanwangChart.timestamps"
              :series="sanwangChart.latency"
              :format-value="fmtMs"
            />
            <MetricChart
              v-if="sanwangChart.timestamps.length"
              title="三网丢包率（机器 → 国内）"
              :timestamps="sanwangChart.timestamps"
              :series="sanwangChart.loss"
              :fixed-max="100"
              :format-value="fmtLossPct"
            />
          </section>

          <section v-if="selectedNode.telemetry?.cpu_cores?.length" class="panel panel-body">
            <div class="eyebrow">PER-CORE CPU</div>
            <h2>CPU Cores <span>{{ selectedNode.telemetry.cpu_cores.length }}</span></h2>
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
                <div class="eyebrow">STORAGE MOUNTS (DEDUPLICATED)</div>
                <h2>Mountpoints <span>{{ selectedNode.telemetry.disks.length }}</span></h2>
              </div>
              <small class="hint">
                Disk I/O: R {{ rate(selectedNode.telemetry.disk_read_bps ?? 0) }} · W {{ rate(selectedNode.telemetry.disk_write_bps ?? 0) }}
              </small>
            </div>
            <div class="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>MOUNT</th>
                    <th>DEVICE</th>
                    <th>FS</th>
                    <th>USED / TOTAL</th>
                    <th>USAGE</th>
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
                <div class="eyebrow">DOCKER CONTAINERS (READ-ONLY)</div>
                <h2>Containers <span>{{ selectedNode.telemetry.containers.length }}</span></h2>
              </div>
            </div>
            <div class="table-wrap">
              <table class="containers">
                <thead>
                  <tr><th>NAME</th><th>STATUS</th><th>CPU</th><th>MEMORY</th><th>ID</th></tr>
                </thead>
                <tbody>
                  <tr v-for="c in selectedNode.telemetry.containers" :key="c.id">
                    <td>{{ c.name }}</td>
                    <td>{{ c.status }}</td>
                    <td>{{ c.cpu_percent.toFixed(1) }}%</td>
                    <td>{{ c.mem_usage }}</td><td><code>{{ c.id }}</code></td>
                  </tr>
                </tbody>
              </table>
            </div>
          </section>
        </template>

        <!-- FLEET LIST VIEW -->
        <template v-else>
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
            <span class="summary-item">平均 CPU <strong>{{ cpuAverage }}%</strong></span>
            <span class="summary-sep">·</span>
            <span class="summary-item">{{ t('activeAlerts') }} <strong :class="alertSummary.firing_count ? 'red' : ''">{{ alertSummary.active_count }}</strong></span>
            <span class="summary-sep">·</span>
            <span class="summary-item">{{ t('monthlyCost') }} <strong>{{ monthlyCostSummary }}</strong></span>
          </div>

          <section class="panel">
            <div class="panel-head">
              <div>
                <div class="eyebrow">YOUR FLEET</div>
                <h2>{{ t('nodes') }} <span>{{ filteredNodes.length }} / {{ nodes.length }}</span></h2>
              </div>
              <div class="panel-actions">
                <button type="button" class="nav-pill" @click="regionView = !regionView">
                  {{ regionView ? t('tableView') : t('regionView') }}
                </button>
                <button class="add" @click="creating = true">＋ {{ t('addNode') }}</button>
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

            <div v-if="loading" class="empty">Loading…</div>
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
                  <span>{{ list.filter(online).length }} / {{ list.length }} online</span>
                </div>
                <div v-for="node in list" :key="node.id" class="region-node" @click="openNodeDetail(node)">
                  <div>
                    <span class="status" :class="online(node) ? 'is-online' : 'is-offline'"><i></i></span>
                    <b>{{ node.metadata.name || node.id }}</b>
                  </div>
                  <small>{{ node.telemetry ? `CPU ${node.telemetry.cpu_percent.toFixed(0)}%` : '—' }}</small>
                </div>
              </article>
            </div>

            <!-- TABLE VIEW -->
            <div v-else class="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>{{ lang === 'zh' ? '节点' : 'NODE' }}</th>
                    <th>{{ lang === 'zh' ? '状态' : 'STATUS' }}</th>
                    <th>CPU</th>
                    <th>{{ lang === 'zh' ? '内存' : 'MEMORY' }}</th>
                    <th>{{ lang === 'zh' ? '磁盘' : 'STORAGE' }}</th>
                    <th>{{ lang === 'zh' ? '负载' : 'LOAD' }}</th>
                    <th>{{ lang === 'zh' ? '实时速率' : 'NETWORK' }}</th>
                    <th>{{ lang === 'zh' ? '月流量' : 'TRAFFIC' }}</th>
                    <th>{{ lang === 'zh' ? '到期 / 成本' : 'EXPIRY / COST' }}</th>
                    <th>{{ lang === 'zh' ? '操作' : 'ACTIONS' }}</th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="node in filteredNodes" :key="node.id">
                    <td class="clickable-cell" @click="openNodeDetail(node)">
                      <span class="node-name">
                        {{ node.metadata.name || node.telemetry?.hostname || node.id }}
                        <small>
                          {{ node.metadata.region || node.telemetry?.os_name || (lang === 'zh' ? '尚未上报' : 'No heartbeat yet') }} · {{ node.id }}
                          <template v-if="node.metadata.group_name"> · [{{ node.metadata.group_name }}]</template>
                        </small>
                        <small v-if="node.telemetry?.sanwang?.available === false" class="red">
                          三网不可用：{{ node.telemetry.sanwang.error || '缺 CAP_NET_RAW' }}
                        </small>
                        <small v-else-if="node.telemetry?.sanwang && (node.telemetry.sanwang.ct || node.telemetry.sanwang.cu || node.telemetry.sanwang.cm)">
                          电信 {{ fmtCarrierCell(node.telemetry.sanwang.ct) }} · 联通 {{ fmtCarrierCell(node.telemetry.sanwang.cu) }} · 移动 {{ fmtCarrierCell(node.telemetry.sanwang.cm) }}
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
                      <div>{{ node.monthly_traffic ? bytes(node.monthly_traffic.total_bytes) : '0 B' }}</div>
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
                      <div v-if="daysUntilExpiry(node.metadata.expires_on) !== null">
                        <span :class="(daysUntilExpiry(node.metadata.expires_on) ?? 99) < 7 ? 'red' : ''">
                          {{
                            (daysUntilExpiry(node.metadata.expires_on) ?? 0) < 0
                              ? t('expired')
                              : `${daysUntilExpiry(node.metadata.expires_on)} ${t('daysLeft')}`
                          }}
                        </span>
                      </div>
                      <small v-if="monthlyCost(node.metadata) > 0">
                        {{ node.metadata.currency || 'USD' }} {{ monthlyCost(node.metadata).toFixed(2) }}/mo
                      </small>
                      <template v-if="daysUntilExpiry(node.metadata.expires_on) === null && monthlyCost(node.metadata) <= 0">—</template>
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
        </template>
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
<OtpPanel :request="request"/>
        <div class="page-head">
          <div>
            <div class="eyebrow">ACCOUNT SECURITY <span>·</span> AUDIT</div>
            <h1>Access &amp; <em>sessions.</em></h1>
            <p>Rotate your administrator password, revoke active sessions, and inspect audit events.</p>
          </div>
          <button class="refresh" @click="loadSecurityData">↻ &nbsp; Refresh</button>
        </div>

        <section class="panel panel-body">
          <div class="eyebrow">ADMINISTRATOR PASSWORD</div>
          <h2>Change password</h2>
          <form class="sec-form" @submit.prevent="submitPasswordChange">
            <div class="form-grid">
              <label>Current password<input v-model="pwForm.current_password" type="password" autocomplete="current-password" required /></label>
              <label>New password (12+ chars)<input v-model="pwForm.new_password" type="password" autocomplete="new-password" minlength="12" required /></label>
              <label>Confirm new password<input v-model="pwForm.confirm_password" type="password" autocomplete="new-password" minlength="12" required /></label>
            </div>
            <label class="check">
              <input v-model="pwForm.revoke_other_sessions" type="checkbox" />
              Revoke all other active sessions after changing password
            </label>
            <button class="add" :disabled="pwBusy">{{ pwBusy ? 'Updating…' : 'Update password' }}</button>
          </form>
        </section>

        <section class="panel">
          <div class="panel-head">
            <div>
              <div class="eyebrow">ACTIVE SESSIONS</div>
              <h2>Sessions <span>{{ sessions.length }}</span></h2>
            </div>
          </div>
          <div class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>SESSION ID</th>
                  <th>IP ADDRESS</th>
                  <th>USER AGENT</th>
                  <th>CREATED</th>
                  <th>EXPIRES</th>
                  <th>ACTION</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="s in sessions" :key="s.id">
                  <td>{{ s.id }} <span v-if="s.current" class="status is-online">Current</span></td>
                  <td>{{ s.ip_address || '—' }}</td>
                  <td class="ua-cell">{{ s.user_agent || '—' }}</td>
                  <td>{{ formatTime(s.created_at) }}</td>
                  <td>{{ formatTime(s.expires_at) }}</td>
                  <td><button class="mini danger" @click="revokeSession(s)">Revoke</button></td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>

        <section class="panel">
          <div class="panel-head">
            <div>
              <div class="eyebrow">AUDIT TRAIL</div>
              <h2>Recent events <span>{{ auditLogs.length }}</span></h2>
            </div>
          </div>
          <div v-if="!auditLogs.length" class="empty"><strong>No audit events recorded yet.</strong></div>
          <div v-else class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>TIME</th>
                  <th>ACTOR</th>
                  <th>ACTION</th>
                  <th>TARGET</th>
                  <th>IP</th>
                  <th>DETAIL</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="a in auditLogs" :key="a.id">
                  <td>{{ formatTime(a.created_at) }}</td>
                  <td>{{ a.actor }}</td>
                  <td><code>{{ a.action }}</code></td>
                  <td>{{ a.target || '—' }}</td>
                  <td>{{ a.ip_address || '—' }}</td>
                  <td>{{ a.detail || '—' }}</td>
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
            <div class="eyebrow">PORTABILITY <span>·</span> RECOVERY</div>
            <h1>Export &amp; <em>import.</em></h1>
            <p>Back up nodes, metadata, and panel settings as JSON. Node bearer tokens are never exported in plaintext.</p>
          </div>
        </div>

        <section class="panel panel-body">
          <div class="eyebrow">EXPORT CONFIGURATION</div>
          <h2>Download backup bundle</h2>
          <p class="hint">Includes all registered nodes, metadata fields, and settings. Excludes password hashes, sessions, and node tokens.</p>
          <button class="add" @click="exportBackup">Download JSON backup</button>
        </section>

        <section class="panel panel-body">
          <div class="eyebrow">IMPORT CONFIGURATION</div>
          <h2>Restore from JSON backup</h2>
          <p class="hint">Newly imported nodes are created without active tokens. Rotate each newly imported node's token after import to re-enroll its agent.</p>
          <div class="sec-form">
            <label>Choose backup JSON file<input type="file" accept=".json,application/json" @change="handleFileUpload" /></label>
            <label>Or paste backup JSON<textarea v-model="importJson" rows="8" placeholder='{"format_version": 1, ...}'></textarea></label>
            <button class="add" :disabled="importBusy" @click="submitImport">{{ importBusy ? 'Importing…' : 'Import backup' }}</button>
          </div>
          <div v-if="importResult" class="import-summary">
            <p>
              Imported <strong>{{ importResult.created_nodes }}</strong> new nodes, updated
              <strong>{{ importResult.updated_nodes }}</strong> existing nodes, imported
              <strong>{{ importResult.settings_imported }}</strong> settings.
            </p>
            <p v-if="importResult.nodes_needing_token_rotation.length" class="notice">
              Rotate tokens for these nodes before starting their agents:
              <code>{{ importResult.nodes_needing_token_rotation.join(', ') }}</code>
            </p>
          </div>
        </section>
      </template>

      <footer class="footer">
        <span>© 2026 NODVANTA v0.7.0</span>
        <span>SECURE SESSION · API <b class="green">CONNECTED</b></span>
      </footer>
    </section>

    <!-- CREATE / EDIT NODE MODAL -->
    <div v-if="creating" class="modal-backdrop" @click.self="creating = false">
      <form class="modal" @submit.prevent="createNode">
        <button type="button" class="close" @click="creating = false">×</button>
        <div class="eyebrow">SECURE ENROLLMENT</div>
        <h2>{{ editingId ? 'Edit node' : 'Add node' }}</h2>
        <label>Node ID<input v-model="nodeId" :readonly="!!editingId" pattern="[a-z0-9][a-z0-9_-]{0,62}" maxlength="63" required placeholder="my-vps-01" /></label>
        <label>Display name<input v-model="metadata.name" maxlength="120" required placeholder="Tokyo VPS" /></label>
        <div class="form-grid">
          <label>Group<input v-model="metadata.group_name" maxlength="120" /></label>
          <label>Tags (comma-separated)<input v-model="tagsText" maxlength="512" /></label>
          <label>Region<input v-model="metadata.region" maxlength="120" /></label>
          <label>Provider<input v-model="metadata.provider" maxlength="120" /></label>
          <label>Price<input v-model.number="metadata.price_amount" type="number" min="0" step="0.01" /></label>
          <label>Currency<input v-model="metadata.currency" maxlength="8" /></label>
          <label>Billing cycle<input v-model="metadata.billing_cycle" maxlength="32" /></label>
          <label>Expiry date<input v-model="metadata.expires_on" type="date" /></label>
          <label>Traffic quota (bytes)<input v-model.number="metadata.traffic_quota_bytes" type="number" min="0" /></label>
          <label>Traffic reset day<input v-model.number="metadata.traffic_reset_day" type="number" min="1" max="31" /></label>
        </div>
        <label>Notes<textarea v-model="metadata.notes" maxlength="2000"></textarea></label>
        <label class="check"><input v-model="metadata.public" type="checkbox" /> Publicly display this node on /status</label>
        <button class="primary">{{ editingId ? 'Save changes' : 'Create and show token once' }}</button>
      </form>
    </div>

    <!-- ONE-TIME TOKEN & PRODUCTION INSTALL COMMAND MODAL -->
    <div v-if="createdToken" class="modal-backdrop" @click.self="createdToken = ''">
      <section class="modal token-modal">
        <button class="close" @click="createdToken = ''">×</button>
        <div class="eyebrow">COPY NOW · SHOWN ONCE</div>
        <h2>Node token &amp; agent install</h2>
        <p>This bearer credential authenticates heartbeats. The server only stores a hash. If lost, rotate it.</p>
        <pre>{{ createdToken }}</pre>
        <button class="primary" @click="copyText(createdToken)">Copy token</button>
        <p>Linux systemd one-line installer (downloads Release binary &amp; verifies SHA256):</p>
        <pre>{{ installScriptCommand }}</pre>
        <button class="primary" @click="copyText(installScriptCommand)">Copy install command</button>
        <p>Or run an already-installed binary directly:</p>
        <pre>{{ binaryRunCommand }}</pre>
        <button class="primary" @click="copyText(binaryRunCommand)">Copy binary command</button>
      </section>
    </div>
  </main>
</template>
