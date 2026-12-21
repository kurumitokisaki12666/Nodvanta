<script setup lang="ts">
import PushPanel from './PushPanel.vue'
import Themes from './Themes.vue'
import { onMounted, ref } from 'vue'
import { formatError, translateStatus, useI18n } from '../i18n'

type ApiToken = { id: number; name: string; scope: string; created_at: string; last_used_at: string | null }
type RouteTrace = { id: number; target: string; tool: string; available: boolean; output: string; created_at: string }
type IpQuality = {
  checked_at: string
  ip: string
  ipv6?: string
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
}>()

const { lang, t } = useI18n()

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
const msg = ref('')
const err = ref('')

function presetLabel(preset: string) {
  if (preset === 'health_self_check') return t('presetHealthCheck')
  if (preset === 'route_trace') return t('presetRouteTrace')
  return preset
}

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
    err.value = formatError(lang.value, e)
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
    err.value = formatError(lang.value, e)
  }
}

async function deleteToken(id: number) {
  if (!window.confirm(t('confirmRevokeApiToken'))) return
  try {
    await props.request(`/api/v1/api-tokens/${id}`, { method: 'DELETE' })
    await loadAll()
  } catch (e) {
    err.value = formatError(lang.value, e)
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
    err.value = formatError(lang.value, e)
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
    err.value = formatError(lang.value, e)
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
    msg.value = t('taskCreatedMsg')
    await loadAll()
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function runTask(id: number) {
  err.value = ''
  try {
    const r = await props.request(`/api/v1/tasks/${id}/run`, { method: 'POST' })
    const res = (await r.json()) as { status: string; output: string }
    msg.value = t('taskFinishedMsg', { id, status: translateStatus(lang.value, res.status) })
    await loadAll()
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function deleteTask(id: number) {
  if (!window.confirm(t('confirmDeleteTask'))) return
  try {
    await props.request(`/api/v1/tasks/${id}`, { method: 'DELETE' })
    await loadAll()
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function exportYaml() {
  try {
    const r = await props.request('/api/v1/config/export.yaml')
    yamlText.value = await r.text()
    msg.value = t('yamlExportedMsg')
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function importYaml() {
  if (!window.confirm(t('confirmYamlImport'))) return
  try {
    const r = await props.request('/api/v1/config/import.yaml', {
      method: 'POST',
      headers: { 'Content-Type': 'text/plain' },
      body: yamlText.value,
    })
    const res = (await r.json()) as { nodes: number; checks: number; alert_rules: number }
    msg.value = t('yamlImportedMsg', {
      nodes: res.nodes,
      checks: res.checks,
      rules: res.alert_rules,
    })
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

onMounted(() => {
  void loadAll()
})
</script>

<template>
  <div class="page-head">
    <div>
      <div class="eyebrow">{{ t('toolsEyebrow') }}</div>
      <h1>{{ t('toolsTitle1') }}<em>{{ t('toolsTitle2') }}</em></h1>
      <p>{{ t('toolsDesc') }}</p>
    </div>
    <button class="refresh" @click="loadAll">↻ {{ t('refresh') }}</button>
  </div>

  <p v-if="err" class="notice">{{ err }}</p>
  <p v-if="msg" class="notice ok">{{ msg }}</p>

  <PushPanel :request="request" />
  <Themes :request="request" :current="currentTheme" @select="emit('setTheme', $event)" />

  <!-- ROUTE TRACE -->
  <section class="panel panel-body">
    <div class="eyebrow">{{ t('routeTraceEyebrow') }}</div>
    <h2>{{ t('routeTraceHeading') }}</h2>
    <p class="hint">{{ t('routeTraceHint') }}</p>
    <div class="sec-form">
      <label>{{ t('routeTargetLabel') }}<input v-model="traceTarget" placeholder="1.1.1.1" /></label>
      <button class="add" :disabled="traceBusy" @click="runTrace">
        {{ traceBusy ? t('routeTracing') : t('routeRunBtn') }}
      </button>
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
    <div class="eyebrow">{{ t('ipQualityEyebrow') }}</div>
    <h2>{{ t('ipQualityHeading') }}</h2>
    <div class="sec-form">
      <label>{{ t('ipEndpointLabel') }}<input v-model="ipEndpoint" /></label>
      <button class="add" :disabled="ipBusy" @click="runIpCheck">
        {{ ipBusy ? t('ipChecking') : t('ipRunBtn') }}
      </button>
    </div>
    <div v-if="ipResult" class="incident-card">
      <p>
        <strong>IP:</strong> {{ ipResult.ip }} · <strong>{{ t('labelIpv6') }}:</strong> {{ ipResult.ipv6 && ipResult.ipv6 !== 'unavailable' ? ipResult.ipv6 : t('ipUnavailable') }} · <strong>ASN:</strong> {{ ipResult.asn }} ({{ ipResult.org }}) ·
        <strong>{{ t('ipGeoLabel') }}:</strong> {{ ipResult.country }} / {{ ipResult.city }}
      </p>
      <p>
        <small class="hint">{{ t('ipCheckedAt', { time: new Date(ipResult.checked_at).toLocaleString() }) }}</small>
      </p>
      <ul>
        <li v-for="p in ipResult.probes" :key="p.service">
          {{ p.service }}: <code>{{ translateStatus(lang, p.status) }}</code>
        </li>
      </ul>
    </div>
  </section>

  <!-- WHITELISTED TASKS -->
  <section class="panel panel-body">
    <div class="eyebrow">{{ t('tasksEyebrow') }}</div>
    <h2>{{ t('tasksHeading') }}</h2>
    <form class="sec-form" @submit.prevent="createTask">
      <div class="form-grid">
        <label>{{ t('taskNameLabel') }}<input v-model="taskForm.name" required :placeholder="t('taskNamePh')" /></label>
        <label>
          {{ t('taskPresetLabel') }}
          <select v-model="taskForm.preset">
            <option value="health_self_check">{{ t('presetHealthCheck') }}</option>
            <option value="route_trace">{{ t('presetRouteTrace') }}</option>
          </select>
        </label>
        <label v-if="taskForm.preset === 'route_trace'">{{ t('colTarget') }}<input v-model="taskForm.target" required placeholder="1.1.1.1" /></label>
        <label>{{ t('taskTimeoutLabel') }}<input v-model.number="taskForm.timeout_sec" type="number" min="1" max="60" /></label>
      </div>
      <button class="add">{{ t('createTaskBtn') }}</button>
    </form>
    <div v-if="tasks.length" class="table-wrap" style="margin-top: 12px">
      <table>
        <thead>
          <tr>
            <th>{{ t('colName') }}</th>
            <th>{{ t('colPreset') }}</th>
            <th>{{ t('colLastStatus') }}</th>
            <th>{{ t('colLastOutput') }}</th>
            <th>{{ t('colActions') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="tk in tasks" :key="tk.id">
            <td>{{ tk.name }}</td>
            <td>{{ presetLabel(tk.preset) }}</td>
            <td>{{ translateStatus(lang, tk.last_status) }}</td>
            <td class="ua-cell">{{ tk.last_output || '—' }}</td>
            <td>
              <button class="mini" @click="runTask(tk.id)">{{ t('run') }}</button>
              <button class="mini danger" @click="deleteTask(tk.id)">{{ t('delete') }}</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>

  <!-- CONFIG AS CODE YAML -->
  <section class="panel panel-body">
    <div class="eyebrow">{{ t('yamlEyebrow') }}</div>
    <h2>{{ t('yamlHeading') }}</h2>
    <div class="policy-row">
      <button class="add" @click="exportYaml">{{ t('yamlLoadBtn') }}</button>
      <button class="add" @click="importYaml">{{ t('yamlApplyBtn') }}</button>
    </div>
    <div class="sec-form">
      <textarea v-model="yamlText" rows="10" placeholder="version: 1&#10;nodes: []&#10;checks: []&#10;alert_rules: []"></textarea>
    </div>
  </section>

  <!-- READ-ONLY API TOKENS -->
  <section class="panel panel-body">
    <div class="eyebrow">{{ t('apiTokensEyebrow') }}</div>
    <h2>{{ t('apiTokensHeading') }}</h2>
    <form class="sec-form" @submit.prevent="createToken">
      <label>{{ t('apiTokenLabel') }}<input v-model="newTokenName" required :placeholder="t('apiTokenPh')" /></label>
      <button class="add">{{ t('generateTokenBtn') }}</button>
    </form>
    <pre v-if="createdToken" class="trace-pre" style="margin-top: 12px">{{ t('copyOncePrefix', { token: createdToken }) }}</pre>
    <div v-if="tokens.length" class="table-wrap" style="margin-top: 12px">
      <table>
        <thead>
          <tr>
            <th>{{ t('colName') }}</th>
            <th>{{ t('colScope') }}</th>
            <th>{{ t('colCreated') }}</th>
            <th>{{ t('colLastUsed') }}</th>
            <th>{{ t('colActions') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="tk in tokens" :key="tk.id">
            <td>{{ tk.name }}</td>
            <td>{{ tk.scope === 'read' ? t('scopeReadOnly') : tk.scope }}</td>
            <td>{{ new Date(tk.created_at).toLocaleString() }}</td>
            <td>{{ tk.last_used_at ? new Date(tk.last_used_at).toLocaleString() : t('never') }}</td>
            <td><button class="mini danger" @click="deleteToken(tk.id)">{{ t('revoke') }}</button></td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>
