<script setup lang="ts">
import { onMounted, ref } from 'vue'

type ApiToken = { id: number; name: string; scope: string; created_at: string; last_used_at: string | null }
type RouteTrace = { id: number; target: string; tool: string; available: boolean; output: string; created_at: string }
type IpQuality = {
  checked_at: string
  ip: string
  asn: string
  org: string
  country: string
  city: string
  probes: { service: string; status: string }[]
}
type Task = {
  id: number
  name: string
  preset: string
  target: string
  timeout_sec: number
  last_status: string
  last_output: string
  last_run_at: string | null
}

const props = defineProps<{
  request: (path: string, init?: RequestInit) => Promise<Response>
  currentTheme: string
}>()

const emit = defineEmits<{
  (e: 'setTheme', theme: string): void
  (e: 'applyCustomTheme', vars: Record<string, string>): void
}>()

const tokens = ref<ApiToken[]>([])
const newTokenName = ref('')
const createdToken = ref('')

const traceTarget = ref('1.1.1.1')
const traces = ref<RouteTrace[]>([])
const traceBusy = ref(false)

const ipEndpoint = ref('https://ipwho.is/')
const ipResult = ref<IpQuality | null>(null)
const ipBusy = ref(false)

const tasks = ref<Task[]>([])
const taskForm = ref({ name: '', preset: 'health_self_check', target: '', timeout_sec: 15 })

const yamlText = ref('')
const customThemeJson = ref('{"--mint":"#7cf5d4"}')
const msg = ref('')
const err = ref('')

async function loadAll() {
  err.value = ''
  try {
    const [tr, rtr, tkr] = await Promise.all([
      props.request('/api/v1/api-tokens'),
      props.request('/api/v1/tools/route-traces'),
      props.request('/api/v1/tasks'),
    ])
    tokens.value = (await tr.json()) as ApiToken[]
    traces.value = (await rtr.json()) as RouteTrace[]
    tasks.value = (await tkr.json()) as Task[]
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to load P2 tools'
  }
}

async function createToken() {
  err.value = ''
  try {
    const r = await props.request('/api/v1/api-tokens', {
      method: 'POST',
      body: JSON.stringify({ name: newTokenName.value }),
    })
    const res = (await r.json()) as { token: string }
    createdToken.value = res.token
    newTokenName.value = ''
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to create token'
  }
}

async function deleteToken(id: number) {
  try {
    await props.request(`/api/v1/api-tokens/${id}`, { method: 'DELETE' })
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Delete failed'
  }
}

async function runTrace() {
  traceBusy.value = true
  err.value = ''
  try {
    await props.request('/api/v1/tools/route-trace', {
      method: 'POST',
      body: JSON.stringify({ target: traceTarget.value }),
    })
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Route trace failed'
  } finally {
    traceBusy.value = false
  }
}

async function runIpCheck() {
  ipBusy.value = true
  err.value = ''
  try {
    const r = await props.request('/api/v1/tools/ip-quality', {
      method: 'POST',
      body: JSON.stringify({ ip_info_endpoint: ipEndpoint.value || null }),
    })
    ipResult.value = (await r.json()) as IpQuality
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'IP quality check failed'
  } finally {
    ipBusy.value = false
  }
}

async function createTask() {
  err.value = ''
  try {
    await props.request('/api/v1/tasks', {
      method: 'POST',
      body: JSON.stringify(taskForm.value),
    })
    taskForm.value.name = ''
    taskForm.value.target = ''
    msg.value = 'Whitelisted task created.'
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Task creation failed'
  }
}

async function runTask(id: number) {
  err.value = ''
  try {
    const r = await props.request(`/api/v1/tasks/${id}/run`, { method: 'POST' })
    const res = (await r.json()) as { status: string; output: string }
    msg.value = `Task #${id} finished: ${res.status}`
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Task run failed'
  }
}

async function deleteTask(id: number) {
  try {
    await props.request(`/api/v1/tasks/${id}`, { method: 'DELETE' })
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Delete failed'
  }
}

async function exportYaml() {
  try {
    const r = await props.request('/api/v1/config/export.yaml')
    yamlText.value = await r.text()
    msg.value = 'Exported Config-as-Code YAML.'
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'YAML export failed'
  }
}

async function importYaml() {
  try {
    const r = await props.request('/api/v1/config/import.yaml', {
      method: 'POST',
      headers: { 'Content-Type': 'text/plain' },
      body: yamlText.value,
    })
    const res = (await r.json()) as { nodes: number; checks: number; alert_rules: number }
    msg.value = `Imported YAML: ${res.nodes} nodes, ${res.checks} checks, ${res.alert_rules} rules.`
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'YAML import failed'
  }
}

function applyCustomTheme() {
  err.value = ''
  try {
    const parsed = JSON.parse(customThemeJson.value) as Record<string, string>
    emit('applyCustomTheme', parsed)
    msg.value = 'Custom CSS variables applied.'
  } catch {
    err.value = 'Invalid JSON for custom theme variables.'
  }
}

onMounted(() => {
  void loadAll()
})
</script>

<template>
  <div class="page-head">
    <div>
      <div class="eyebrow">P2 EXTENSIONS <span>·</span> TOOLS &amp; AUTOMATION</div>
      <h1>Diagnostics, <em>YAML &amp; themes.</em></h1>
      <p>Route tracing, IP quality probes, whitelisted preset tasks, Config-as-Code YAML, read-only API tokens, and themes.</p>
    </div>
    <button class="refresh" @click="loadAll">↻ &nbsp; Refresh</button>
  </div>

  <p v-if="err" class="notice">{{ err }}</p>
  <p v-if="msg" class="notice ok">{{ msg }}</p>

  <!-- THEME SYSTEM -->
  <section class="panel panel-body">
    <div class="eyebrow">APPEARANCE &amp; PWA</div>
    <h2>Theme presets &amp; custom CSS variables</h2>
    <div class="policy-row">
      <button class="nav-pill" :class="{ active: currentTheme === 'dark' }" @click="emit('setTheme', 'dark')">Dark</button>
      <button class="nav-pill" :class="{ active: currentTheme === 'light' }" @click="emit('setTheme', 'light')">Light</button>
      <button class="nav-pill" :class="{ active: currentTheme === 'glass' }" @click="emit('setTheme', 'glass')">Glassmorphism</button>
    </div>
    <div class="sec-form" style="margin-top: 12px">
      <label>Custom theme variables JSON<input v-model="customThemeJson" /></label>
      <button class="add" @click="applyCustomTheme">Apply custom theme</button>
    </div>
  </section>

  <!-- ROUTE TRACE -->
  <section class="panel panel-body">
    <div class="eyebrow">NETWORK DIAGNOSTICS</div>
    <h2>Route trace (mtr / traceroute)</h2>
    <p class="hint">Executes host mtr/traceroute directly (no shell). If unavailable, reports clearly without fabricating hops.</p>
    <div class="sec-form">
      <label>Target IP or Hostname<input v-model="traceTarget" placeholder="1.1.1.1" /></label>
      <button class="add" :disabled="traceBusy" @click="runTrace">{{ traceBusy ? 'Tracing…' : 'Run route trace' }}</button>
    </div>
    <div v-for="tr in traces.slice(0, 4)" :key="tr.id" class="incident-card">
      <div class="incident-head">
        <strong>{{ tr.target }} ({{ tr.tool }})</strong>
        <small class="hint">{{ new Date(tr.created_at).toLocaleString() }}</small>
      </div>
      <pre class="trace-pre">{{ tr.output }}</pre>
    </div>
  </section>

  <!-- IP QUALITY / UNLOCK -->
  <section class="panel panel-body">
    <div class="eyebrow">IP QUALITY &amp; UNLOCK</div>
    <h2>Egress IP, ASN &amp; service reachability</h2>
    <div class="sec-form">
      <label>Configurable IP info endpoint<input v-model="ipEndpoint" /></label>
      <button class="add" :disabled="ipBusy" @click="runIpCheck">{{ ipBusy ? 'Checking…' : 'Run IP quality check' }}</button>
    </div>
    <div v-if="ipResult" class="incident-card">
      <p><strong>IP:</strong> {{ ipResult.ip }} · <strong>ASN:</strong> {{ ipResult.asn }} ({{ ipResult.org }}) · <strong>Geo:</strong> {{ ipResult.country }} / {{ ipResult.city }}</p>
      <p><small class="hint">Checked at: {{ new Date(ipResult.checked_at).toLocaleString() }}</small></p>
      <ul>
        <li v-for="p in ipResult.probes" :key="p.service">{{ p.service }}: <code>{{ p.status }}</code></li>
      </ul>
    </div>
  </section>

  <!-- WHITELISTED TASKS -->
  <section class="panel panel-body">
    <div class="eyebrow">WHITELISTED TASKS</div>
    <h2>Preset tasks &amp; execution audit</h2>
    <form class="sec-form" @submit.prevent="createTask">
      <div class="form-grid">
        <label>Task name<input v-model="taskForm.name" required placeholder="Daily DB Self Check" /></label>
        <label>
          Whitelisted preset
          <select v-model="taskForm.preset">
            <option value="health_self_check">health_self_check</option>
            <option value="route_trace">route_trace</option>
          </select>
        </label>
        <label v-if="taskForm.preset === 'route_trace'">Target<input v-model="taskForm.target" required placeholder="1.1.1.1" /></label>
        <label>Timeout (sec)<input v-model.number="taskForm.timeout_sec" type="number" min="1" max="60" /></label>
      </div>
      <button class="add">Create task</button>
    </form>
    <div v-if="tasks.length" class="table-wrap" style="margin-top: 12px">
      <table>
        <thead>
          <tr><th>NAME</th><th>PRESET</th><th>LAST STATUS</th><th>LAST OUTPUT</th><th>ACTIONS</th></tr>
        </thead>
        <tbody>
          <tr v-for="tk in tasks" :key="tk.id">
            <td>{{ tk.name }}</td>
            <td><code>{{ tk.preset }}</code></td>
            <td>{{ tk.last_status }}</td>
            <td class="ua-cell">{{ tk.last_output || '—' }}</td>
            <td>
              <button class="mini" @click="runTask(tk.id)">Run</button>
              <button class="mini danger" @click="deleteTask(tk.id)">Delete</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>

  <!-- CONFIG AS CODE YAML -->
  <section class="panel panel-body">
    <div class="eyebrow">CONFIG AS CODE</div>
    <h2>YAML export / import</h2>
    <div class="policy-row">
      <button class="add" @click="exportYaml">Load current YAML</button>
      <button class="add" @click="importYaml">Apply YAML</button>
    </div>
    <div class="sec-form">
      <textarea v-model="yamlText" rows="10" placeholder="version: 1&#10;nodes: []&#10;checks: []&#10;alert_rules: []"></textarea>
    </div>
  </section>

  <!-- READ-ONLY API TOKENS -->
  <section class="panel panel-body">
    <div class="eyebrow">READ-ONLY API TOKENS</div>
    <h2>Programmatic read access</h2>
    <form class="sec-form" @submit.prevent="createToken">
      <label>Token label<input v-model="newTokenName" required placeholder="External dashboard / script" /></label>
      <button class="add">Generate read-only token</button>
    </form>
    <pre v-if="createdToken" class="trace-pre" style="margin-top: 12px">Copy once: {{ createdToken }}</pre>
    <div v-if="tokens.length" class="table-wrap" style="margin-top: 12px">
      <table>
        <thead>
          <tr><th>NAME</th><th>SCOPE</th><th>CREATED</th><th>LAST USED</th><th>ACTION</th></tr>
        </thead>
        <tbody>
          <tr v-for="tk in tokens" :key="tk.id">
            <td>{{ tk.name }}</td>
            <td><code>{{ tk.scope }}</code></td>
            <td>{{ new Date(tk.created_at).toLocaleString() }}</td>
            <td>{{ tk.last_used_at ? new Date(tk.last_used_at).toLocaleString() : 'Never' }}</td>
            <td><button class="mini danger" @click="deleteToken(tk.id)">Revoke</button></td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>
