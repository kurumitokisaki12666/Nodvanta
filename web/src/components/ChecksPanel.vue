<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import Locations from './Locations.vue'
import MetricChart from './MetricChart.vue'

type ServiceCheck = {
  id: number
  name: string
  kind: string
  target: string
  interval_sec: number
  timeout_sec: number
  expected_status: number | null
  keyword: string
  ssl_warn_days: number
  public: boolean
  enabled: boolean
  last_status: string
  last_latency_ms: number | null
  last_ssl_days: number | null
  last_message: string
  last_checked_at: number | null
}

type CheckPoint = {
  ts: number
  ok: boolean
  latency_ms: number
  status_code: number | null
  ssl_days_left: number | null
  message: string
}

type Incident = {
  id: number
  title: string
  body: string
  severity: string
  status: string
  created_at: string
  resolved_at: string | null
}

const props = defineProps<{
  request: (path: string, init?: RequestInit) => Promise<Response>
}>()

const emit = defineEmits<{ (e: 'changed'): void }>()

const checks = ref<ServiceCheck[]>([])
const incidents = ref<Incident[]>([])
const settings = ref<Record<string, string>>({})
const selectedCheck = ref<ServiceCheck | null>(null)
const history = ref<CheckPoint[]>([])
const msg = ref('')
const err = ref('')

const checkForm = ref({
  name: '',
  kind: 'http',
  target: '',
  interval_sec: 60,
  timeout_sec: 10,
  expected_status: 200,
  keyword: '',
  ssl_warn_days: 14,
  public: false,
  enabled: true,
})

const incForm = ref({
  title: '',
  body: '',
  severity: 'info',
  status: 'investigating',
})

const probeSettings = ref({
  sanwang_mode: 'icmp',
  sanwang_ct_target: '202.96.209.5',
  sanwang_cu_target: '221.5.203.98',
  sanwang_cm_target: '211.136.112.50',
  sanwang_interval_sec: '60',
  disk_warn_percent: '80',
  disk_danger_percent: '90',
  latency_warn_ms: '100',
  latency_danger_ms: '200',
  loss_warn_percent: '0',
  loss_danger_percent: '10',
})

const historyTimestamps = computed(() => history.value.map(p => p.ts))
const latencySeries = computed(() => [
  { label: 'Latency (ms)', color: '#83e5c0', values: history.value.map(p => p.latency_ms) },
])
const lossPercent = computed(() => {
  if (!history.value.length) return 0
  const failed = history.value.filter(p => !p.ok).length
  return (failed / history.value.length) * 100
})

const fmtMs = (v: number) => `${Math.round(v)} ms`

async function loadAll() {
  err.value = ''
  try {
    const [cr, ir, sr] = await Promise.all([
      props.request('/api/v1/checks'),
      props.request('/api/v1/incidents'),
      props.request('/api/v1/settings'),
    ])
    checks.value = (await cr.json()) as ServiceCheck[]
    incidents.value = (await ir.json()) as Incident[]
    settings.value = (await sr.json()) as Record<string, string>
    probeSettings.value = {
      sanwang_mode: settings.value.sanwang_mode || 'icmp',
      sanwang_ct_target: settings.value.sanwang_ct_target || '202.96.209.5',
      sanwang_cu_target: settings.value.sanwang_cu_target || '221.5.203.98',
      sanwang_cm_target: settings.value.sanwang_cm_target || '211.136.112.50',
      sanwang_interval_sec: settings.value.sanwang_interval_sec || '60',
      disk_warn_percent: settings.value.disk_warn_percent || '80',
      disk_danger_percent: settings.value.disk_danger_percent || '90',
      latency_warn_ms: settings.value.latency_warn_ms || '100',
      latency_danger_ms: settings.value.latency_danger_ms || '200',
      loss_warn_percent: settings.value.loss_warn_percent || '0',
      loss_danger_percent: settings.value.loss_danger_percent || '10',
    }
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to load service checks'
  }
}

async function createCheck() {
  err.value = ''
  msg.value = ''
  try {
    await props.request('/api/v1/checks', {
      method: 'POST',
      body: JSON.stringify({
        ...checkForm.value,
        expected_status: checkForm.value.kind === 'http' ? Number(checkForm.value.expected_status) || null : null,
      }),
    })
    checkForm.value.name = ''
    checkForm.value.target = ''
    checkForm.value.keyword = ''
    msg.value = 'Service check created.'
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to create check'
  }
}

async function runCheck(c: ServiceCheck) {
  err.value = ''
  msg.value = ''
  try {
    const r = await props.request(`/api/v1/checks/${c.id}/run`, { method: 'POST' })
    const res = (await r.json()) as CheckPoint
    msg.value = `${c.name}: ${res.ok ? 'UP' : 'DOWN'} — ${res.message}`
    await loadAll()
    if (selectedCheck.value?.id === c.id) {
      await loadHistory(c)
    }
    emit('changed')
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Run failed'
  }
}

async function loadHistory(c: ServiceCheck) {
  selectedCheck.value = c
  try {
    const r = await props.request(`/api/v1/checks/${c.id}/history`)
    history.value = (await r.json()) as CheckPoint[]
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to load check history'
  }
}

async function deleteCheck(id: number) {
  if (!window.confirm('Delete this service check?')) return
  try {
    await props.request(`/api/v1/checks/${id}`, { method: 'DELETE' })
    if (selectedCheck.value?.id === id) selectedCheck.value = null
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Delete failed'
  }
}

async function toggleSetting(key: string, currentDefault: boolean) {
  const cur = settings.value[key] !== undefined ? settings.value[key] === 'true' : currentDefault
  const next = cur ? 'false' : 'true'
  try {
    await props.request('/api/v1/settings', {
      method: 'PUT',
      body: JSON.stringify({ [key]: next }),
    })
    settings.value[key] = next
    msg.value = `Updated ${key} = ${next}`
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to update setting'
  }
}

async function saveProbeSettings() {
  err.value = ''
  msg.value = ''
  try {
    await props.request('/api/v1/settings', {
      method: 'PUT',
      body: JSON.stringify(probeSettings.value),
    })
    Object.assign(settings.value, probeSettings.value)
    msg.value = '已保存三网目标与告警/展示阈值（Agent 下次心跳自动同步）。'
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to save probe settings'
  }
}

async function clearSanwangHistory() {
  if (!window.confirm('确认清空所有节点的三网历史记录？此操作不可撤销。')) return
  err.value = ''
  msg.value = ''
  try {
    const r = await props.request('/api/v1/sanwang/history', { method: 'DELETE' })
    const res = (await r.json()) as { raw_deleted: number; hourly_deleted: number }
    msg.value = `已清空三网历史：原始 ${res.raw_deleted} 条，小时聚合 ${res.hourly_deleted} 条。`
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to clear sanwang history'
  }
}

async function createIncident() {
  err.value = ''
  msg.value = ''
  try {
    await props.request('/api/v1/incidents', {
      method: 'POST',
      body: JSON.stringify(incForm.value),
    })
    incForm.value.title = ''
    incForm.value.body = ''
    msg.value = 'Status incident published.'
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to publish incident'
  }
}

async function resolveIncident(inc: Incident) {
  try {
    await props.request(`/api/v1/incidents/${inc.id}`, {
      method: 'PUT',
      body: JSON.stringify({
        title: inc.title,
        body: inc.body,
        severity: inc.severity,
        status: 'resolved',
      }),
    })
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to resolve incident'
  }
}

async function deleteIncident(id: number) {
  if (!window.confirm('Delete this announcement?')) return
  try {
    await props.request(`/api/v1/incidents/${id}`, { method: 'DELETE' })
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Delete failed'
  }
}

onMounted(() => {
  void loadAll()
})
</script>

<template>
  <div class="page-head">
    <div>
      <div class="eyebrow">SERVICE MONITORING <span>·</span> STATUS PAGE</div>
      <h1>Checks &amp; <em>incidents.</em></h1>
      <p>HTTP, TCP, Ping (TCP fallback), DNS, and SSL certificate expiry checks with SSRF protection, plus public status page controls.</p>
    </div>
    <button class="refresh" @click="loadAll">↻ &nbsp; Refresh</button>
  </div>

  <p v-if="err" class="notice">{{ err }}</p>
  <p v-if="msg" class="notice ok">{{ msg }}</p>

  <!-- STATUS PAGE, PRIVACY & SSRF SETTINGS -->
  <section class="panel panel-body">
    <div class="eyebrow">GLOBAL POLICIES · PRIVACY</div>
    <h2>公开状态页、隐私边界与 SSRF 策略</h2>
    <p class="hint">公开接口始终严格屏蔽 IP、hostname、备注与令牌，下方仅控制公开节点的附加元数据展示。</p>
    <div class="policy-row">
      <button class="nav-pill" :class="{ active: settings.public_status_enabled !== 'false' }" @click="toggleSetting('public_status_enabled', true)">
        公开状态页 (/status): {{ settings.public_status_enabled !== 'false' ? '已开启' : '已关闭' }}
      </button>
      <button class="nav-pill" :class="{ active: settings.public_show_os !== 'false' }" @click="toggleSetting('public_show_os', true)">
        公开系统/架构/内核: {{ settings.public_show_os !== 'false' ? '显示' : '隐藏' }}
      </button>
      <button class="nav-pill" :class="{ active: settings.public_show_mounts === 'true' }" @click="toggleSetting('public_show_mounts', false)">
        公开挂载路径与用量: {{ settings.public_show_mounts === 'true' ? '显示' : '隐藏' }}
      </button>
      <button class="nav-pill" :class="{ active: settings.public_show_provider !== 'false' }" @click="toggleSetting('public_show_provider', true)">
        公开服务商: {{ settings.public_show_provider !== 'false' ? '显示' : '隐藏' }}
      </button>
      <button class="nav-pill" :class="{ active: settings.public_show_expiry !== 'false' }" @click="toggleSetting('public_show_expiry', true)">
        公开到期日: {{ settings.public_show_expiry !== 'false' ? '显示' : '隐藏' }}
      </button>
      <button class="nav-pill" :class="{ active: settings.public_show_sanwang !== 'false' }" @click="toggleSetting('public_show_sanwang', true)">
        公开三网延迟: {{ settings.public_show_sanwang !== 'false' ? '显示' : '隐藏' }}
      </button>
      <button class="nav-pill" :class="{ active: settings.allow_private_checks === 'true' }" @click="toggleSetting('allow_private_checks', false)">
        允许内网检测 (SSRF 放行): {{ settings.allow_private_checks === 'true' ? '已放行' : '默认拦截' }}
      </button>
      <a class="nav-pill" href="/status" target="_blank" rel="noopener">打开 /status ↗</a>
    </div>
  </section>

  <!-- SANWANG TARGETS & VISUAL THRESHOLDS -->
  <section class="panel panel-body">
    <div class="eyebrow">SANWANG ICMP/TCP · THRESHOLDS</div>
    <h2>三网探测目标（机器 → 国内）与预警阈值</h2>
    <p class="hint">默认采用原生 ICMP Echo（需 Agent 具备 CAP_NET_RAW 能力）；切换为 TCP 模式时支持指定 IP:端口。注意默认三目标归属地不同（上海/重庆/上海），横向对比存在地理差。</p>
    <form class="sec-form" @submit.prevent="saveProbeSettings">
      <div class="form-grid">
        <label>
          探测模式
          <select v-model="probeSettings.sanwang_mode">
            <option value="icmp">ICMP Echo（默认）</option>
            <option value="tcp">TCP（TCPing）</option>
          </select>
        </label>
        <label>电信目标（上海 AS4812）<input v-model="probeSettings.sanwang_ct_target" required placeholder="202.96.209.5" /></label>
        <label>联通目标（重庆 AS4837）<input v-model="probeSettings.sanwang_cu_target" required placeholder="221.5.203.98" /></label>
        <label>移动目标（上海 AS24400）<input v-model="probeSettings.sanwang_cm_target" required placeholder="211.136.112.50" /></label>
        <label>探测周期 (秒)<input v-model="probeSettings.sanwang_interval_sec" type="number" min="10" max="3600" /></label>
        <label>磁盘标黄阈值 (%)<input v-model="probeSettings.disk_warn_percent" type="number" min="1" max="99" /></label>
        <label>磁盘标红阈值 (%)<input v-model="probeSettings.disk_danger_percent" type="number" min="1" max="100" /></label>
        <label>延迟标黄阈值 (ms)<input v-model="probeSettings.latency_warn_ms" type="number" min="1" max="5000" /></label>
        <label>延迟标红阈值 (ms)<input v-model="probeSettings.latency_danger_ms" type="number" min="1" max="10000" /></label>
      </div>
      <div class="policy-row" style="margin-top: 10px">
        <button class="add">保存配置</button>
        <button type="button" class="mini danger" @click="clearSanwangHistory">清空三网历史</button>
      </div>
    </form>
  </section>

  <!-- ADD CHECK -->
  <section class="panel panel-body">
    <div class="eyebrow">SYNTHETIC CHECKS</div>
    <h2>Add service check</h2>
    <form class="sec-form" @submit.prevent="createCheck">
      <div class="form-grid">
        <label>Name<input v-model="checkForm.name" required placeholder="Homepage HTTPS / TLS Cert" /></label>
        <label>
          Type
          <select v-model="checkForm.kind">
            <option value="http">HTTP / HTTPS</option>
            <option value="tcp">TCP Port</option>
            <option value="ping">Ping / Latency (TCP fallback)</option>
            <option value="dns">DNS Resolution</option>
            <option value="ssl">SSL Certificate Expiry</option>
          </select>
        </label>
        <label>Target<input v-model="checkForm.target" required placeholder="https://example.com or example.com:443" /></label>
        <label>Interval (sec)<input v-model.number="checkForm.interval_sec" type="number" min="10" /></label>
        <label v-if="checkForm.kind === 'http'">Expected HTTP status<input v-model.number="checkForm.expected_status" type="number" /></label>
        <label v-if="checkForm.kind === 'http'">Keyword (optional)<input v-model="checkForm.keyword" placeholder="OK" /></label>
        <label v-if="checkForm.kind === 'ssl'">SSL warn days<input v-model.number="checkForm.ssl_warn_days" type="number" min="1" /></label>
      </div>
      <label class="check"><input v-model="checkForm.public" type="checkbox" /> Display on public status page</label>
      <button class="add">Create check</button>
    </form>

    <div v-if="checks.length" class="table-wrap" style="margin-top: 16px">
      <table>
        <thead>
          <tr>
            <th>NAME</th>
            <th>TYPE</th>
            <th>TARGET</th>
            <th>STATUS</th>
            <th>LATENCY</th>
            <th>SSL DAYS</th>
            <th>MESSAGE</th>
            <th>ACTIONS</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="c in checks" :key="c.id">
            <td>{{ c.name }} <small v-if="c.public" class="green">[public]</small></td>
            <td><code>{{ c.kind }}</code></td>
            <td>{{ c.target }}<Locations v-if="c.kind!=='ssl'" :id="c.id" :request="request"/></td>
            <td>
              <span class="status" :class="c.last_status === 'up' ? 'is-online' : 'is-offline'">
                <i></i>{{ c.last_status }}
              </span>
            </td>
            <td>{{ c.last_latency_ms != null ? `${c.last_latency_ms} ms` : '—' }}</td>
            <td>{{ c.last_ssl_days != null ? `${c.last_ssl_days} d` : '—' }}</td>
            <td>{{ c.last_message || '—' }}</td>
            <td>
              <button class="mini" @click="runCheck(c)">Run</button>
              <button class="mini" @click="loadHistory(c)">Chart</button>
              <button class="mini danger" @click="deleteCheck(c.id)">Delete</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>

  <!-- CHECK LATENCY & LOSS CHART -->
  <section v-if="selectedCheck" class="panel panel-body">
    <div class="eyebrow">LATENCY &amp; AVAILABILITY HISTORY</div>
    <h2>{{ selectedCheck.name }} — Packet/Check Loss: {{ lossPercent.toFixed(1) }}%</h2>
    <MetricChart
      :title="`${selectedCheck.name} Latency`"
      :timestamps="historyTimestamps"
      :series="latencySeries"
      :format-value="fmtMs"
    />
  </section>

  <!-- STATUS INCIDENTS -->
  <section class="panel panel-body">
    <div class="eyebrow">PUBLIC ANNOUNCEMENTS</div>
    <h2>Maintenance &amp; incident notices</h2>
    <form class="sec-form" @submit.prevent="createIncident">
      <div class="form-grid">
        <label>Title<input v-model="incForm.title" required placeholder="Scheduled network maintenance" /></label>
        <label>
          Severity
          <select v-model="incForm.severity">
            <option value="info">Maintenance / Info</option>
            <option value="warning">Degraded</option>
            <option value="critical">Outage</option>
          </select>
        </label>
      </div>
      <label>Details<textarea v-model="incForm.body" rows="3" required></textarea></label>
      <button class="add">Publish notice</button>
    </form>

    <div v-if="incidents.length" class="table-wrap" style="margin-top: 16px">
      <table>
        <thead>
          <tr>
            <th>TITLE</th>
            <th>SEVERITY</th>
            <th>STATUS</th>
            <th>CREATED</th>
            <th>ACTIONS</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="inc in incidents" :key="inc.id">
            <td>{{ inc.title }}</td>
            <td><code>{{ inc.severity }}</code></td>
            <td>{{ inc.status }}</td>
            <td>{{ new Date(inc.created_at).toLocaleString() }}</td>
            <td>
              <button v-if="inc.status !== 'resolved'" class="mini" @click="resolveIncident(inc)">Resolve</button>
              <button class="mini danger" @click="deleteIncident(inc.id)">Delete</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>
