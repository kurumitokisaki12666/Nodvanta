<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'

type Tab = 'nodes' | 'security' | 'backup'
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
}
type Node = { id: string; metadata: Meta; telemetry: null | Telemetry; last_seen: string | null }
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
const nodes = ref<Node[]>([])
const sessions = ref<SessionInfo[]>([])
const auditLogs = ref<AuditEntry[]>([])
const csrf = ref('')
const loggedIn = ref(false)
const loginForm = ref({ username: 'admin', password: '' })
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

const online = (node: Node) => !!node.last_seen && now.value - Date.parse(node.last_seen) < 90_000
const onlineCount = computed(() => nodes.value.filter(online).length)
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
        r.status === 429 ? 'Too many attempts. Wait before trying again.' : 'Invalid username or password.',
      )
    }
    const result = (await r.json()) as { csrf_token: string }
    csrf.value = result.csrf_token
    loggedIn.value = true
    loginForm.value.password = ''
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
    const r = await request('/api/v1/nodes')
    nodes.value = (await r.json()) as Node[]
    if (tab.value === 'security') {
      await loadSecurityData()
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
  <main v-if="!loggedIn" class="auth-page">
    <form class="auth-card" @submit.prevent="login">
      <div class="brand-mark">N</div>
      <p class="eyebrow">NODVANTA · ADMIN</p>
      <h1>Sign in</h1>
      <p class="hint">Sign in to manage your server probes.</p>
      <label>Username<input v-model="loginForm.username" autocomplete="username" required /></label>
      <label>Password<input v-model="loginForm.password" type="password" autocomplete="current-password" required minlength="12" /></label>
      <p v-if="error" class="error">{{ error }}</p>
      <button class="primary" :disabled="loading">{{ loading ? 'Loading…' : 'Sign in' }}</button>
      <p class="hint recovery-note">
        Password recovery is CLI-only on the server host: set <code>NODVANTA_ADMIN_PASSWORD</code> and run
        <code>nodvanta-server --reset-admin-password</code>.
      </p>
    </form>
  </main>

  <main v-else class="shell">
    <aside class="rail">
      <div class="brand-mark">N</div>
      <div class="rail-icons">
        <button type="button" :class="{ active: tab === 'nodes' }" title="Nodes" @click="switchTab('nodes')">▦</button>
        <button type="button" :class="{ active: tab === 'security' }" title="Security & Audit" @click="switchTab('security')">⛨</button>
        <button type="button" :class="{ active: tab === 'backup' }" title="Backup & Restore" @click="switchTab('backup')">⇪</button>
      </div>
    </aside>

    <section class="content">
      <header class="topbar">
        <div class="wordmark">NODVANTA <span>INFRASTRUCTURE</span></div>
        <div class="top-nav">
          <button type="button" class="nav-pill" :class="{ active: tab === 'nodes' }" @click="switchTab('nodes')">Nodes</button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'security' }" @click="switchTab('security')">Security</button>
          <button type="button" class="nav-pill" :class="{ active: tab === 'backup' }" @click="switchTab('backup')">Backup</button>
          <button type="button" class="text-button" @click="logout">Sign out</button>
        </div>
      </header>

      <p v-if="error" class="notice">{{ error }}</p>
      <p v-if="statusMsg" class="notice ok">{{ statusMsg }}</p>

      <!-- NODES TAB -->
      <template v-if="tab === 'nodes'">
        <div class="page-head">
          <div>
            <div class="eyebrow">SYSTEM OVERVIEW <span>·</span> LIVE</div>
            <h1>Your infrastructure, <em>in focus.</em></h1>
            <p>Securely manage registered probes and current health.</p>
          </div>
          <button class="refresh" @click="refresh">↻ &nbsp; Refresh</button>
        </div>

        <div class="stats">
          <article class="stat-card">
            <span>REGISTERED NODES</span>
            <strong>{{ nodes.length.toString().padStart(2, '0') }}</strong>
            <small>Registered with this panel</small>
          </article>
          <article class="stat-card">
            <span>CURRENTLY ONLINE</span>
            <strong class="green">{{ onlineCount.toString().padStart(2, '0') }}</strong>
            <small>Heartbeat in last 90 seconds</small>
          </article>
          <article class="stat-card">
            <span>ACTIVE ALERTS</span>
            <strong>—</strong>
            <small>Alert rules are not implemented</small>
          </article>
          <article class="stat-card">
            <span>AVG. CPU LOAD</span>
            <strong>{{ cpuAverage }}<small class="unit">%</small></strong>
            <small>Online nodes only</small>
          </article>
        </div>

        <section class="panel">
          <div class="panel-head">
            <div>
              <div class="eyebrow">YOUR FLEET</div>
              <h2>Nodes <span>{{ nodes.length }}</span></h2>
            </div>
            <button class="add" @click="creating = true">＋ Add node</button>
          </div>
          <div v-if="loading" class="empty">Loading…</div>
          <div v-else-if="!nodes.length" class="empty">
            <div class="empty-orbit">◉</div>
            <strong>No probes registered.</strong>
            <span>Add a node to generate its one-time authentication token.</span>
          </div>
          <div v-else class="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>NODE</th>
                  <th>STATUS</th>
                  <th>CPU</th>
                  <th>MEMORY</th>
                  <th>STORAGE</th>
                  <th>UPTIME</th>
                  <th>LAST SEEN</th>
                  <th>ACTIONS</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="node in nodes" :key="node.id">
                  <td>
                    <b class="node-avatar">{{ (node.telemetry?.hostname || node.id).slice(0, 1).toUpperCase() }}</b>
                    <span class="node-name">
                      {{ node.metadata.name || node.telemetry?.hostname || node.id }}
                      <small>{{ node.metadata.region || node.telemetry?.os_name || 'No heartbeat yet' }} · {{ node.id }}</small>
                    </span>
                  </td>
                  <td>
                    <span class="status" :class="online(node) ? 'is-online' : 'is-offline'">
                      <i></i>{{ online(node) ? 'Online' : node.last_seen ? 'Offline' : 'Pending' }}
                    </span>
                  </td>
                  <td>{{ node.telemetry ? `${node.telemetry.cpu_percent.toFixed(1)}%` : '—' }}</td>
                  <td>{{ node.telemetry ? `${bytes(node.telemetry.memory_used_bytes)} / ${bytes(node.telemetry.memory_total_bytes)}` : '—' }}</td>
                  <td>{{ node.telemetry ? `${bytes(node.telemetry.disk_used_bytes)} / ${bytes(node.telemetry.disk_total_bytes)}` : '—' }}</td>
                  <td>{{ node.telemetry ? `${Math.floor(node.telemetry.uptime_seconds / 86400)}d ${Math.floor((node.telemetry.uptime_seconds % 86400) / 3600)}h` : '—' }}</td>
                  <td>{{ age(node.last_seen) }}</td>
                  <td>
                    <button class="mini" @click="editNode(node)">Edit</button>
                    <button class="mini" @click="rotate(node)">Rotate token</button>
                    <button class="mini danger" @click="removeNode(node)">Delete</button>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>
      </template>

      <!-- SECURITY TAB -->
      <template v-else-if="tab === 'security'">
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
        <span>© 2026 NODVANTA</span>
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
        <label class="check"><input v-model="metadata.public" type="checkbox" /> Publicly display this node (status page not implemented)</label>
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
