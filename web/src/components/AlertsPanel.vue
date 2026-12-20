<script setup lang="ts">
import { onMounted, ref } from 'vue'

type AlertRule = {
  id: number
  name: string
  metric: string
  node_id: string | null
  threshold: number
  duration_sec: number
  cooldown_sec: number
  enabled: boolean
}

type AlertEvent = {
  id: number
  rule_name: string
  metric: string
  target_key: string
  status: string
  message: string
  triggered_at: string
  resolved_at: string | null
  acknowledged_at: string | null
  silenced_until: string | null
}

type Channel = {
 failed:boolean
  id: number
  name: string
  kind: string
  config: Record<string, unknown>
  enabled: boolean
}

const props = defineProps<{
  request: (path: string, init?: RequestInit) => Promise<Response>
  nodeIds: string[]
}>()

const emit = defineEmits<{ (e: 'changed'): void }>()

const events = ref<AlertEvent[]>([])
const rules = ref<AlertRule[]>([])
const channels = ref<Channel[]>([])
const msg = ref('')
const err = ref('')

const ruleForm = ref({
  name: '',
  metric: 'offline',
  node_id: '',
  threshold: 85,
  duration_sec: 60,
  cooldown_sec: 300,
  enabled: true,
})

const providers={wecom:'企业微信',dingtalk:'钉钉',feishu:'飞书',discord:'Discord',slack:'Slack',bark:'Bark',serverchan:'Server酱',gotify:'Gotify',ntfy:'ntfy'}
const channelForm = ref({
  token:'',
  name: '',
  kind: 'webhook',
  url: '',
  secret_header: '',
  secret_value: '',
  bot_token: '',
  chat_id: '',
  smtp_host: '',
  smtp_port: 587,
  username: '',
  password: '',
  from: '',
  to: '',
  enabled: true,
})

const formatTime = (iso: string | null) => {
  if (!iso) return '—'
  const d = new Date(iso)
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString()
}

async function loadAll() {
  err.value = ''
  try {
    const [er, rr, cr] = await Promise.all([
      props.request('/api/v1/alerts/events'),
      props.request('/api/v1/alerts/rules'),
      props.request('/api/v1/notification-channels'),
    ])
    events.value = (await er.json()) as AlertEvent[]
    rules.value = (await rr.json()) as AlertRule[]
    channels.value = (await cr.json()) as Channel[]
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to load alerts'
  }
}

async function createRule() {
  err.value = ''
  msg.value = ''
  try {
    await props.request('/api/v1/alerts/rules', {
      method: 'POST',
      body: JSON.stringify({
        name: ruleForm.value.name,
        metric: ruleForm.value.metric,
        node_id: ruleForm.value.node_id || null,
        threshold: ruleForm.value.metric === 'offline' ? 0 : Number(ruleForm.value.threshold),
        duration_sec: Number(ruleForm.value.duration_sec),
        cooldown_sec: Number(ruleForm.value.cooldown_sec),
        enabled: ruleForm.value.enabled,
      }),
    })
    ruleForm.value.name = ''
    msg.value = 'Alert rule created.'
    await loadAll()
    emit('changed')
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to create rule'
  }
}

async function deleteRule(id: number) {
  if (!window.confirm('Delete this alert rule?')) return
  try {
    await props.request(`/api/v1/alerts/rules/${id}`, { method: 'DELETE' })
    await loadAll()
    emit('changed')
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Delete failed'
  }
}

async function ackEvent(id: number) {
  try {
    await props.request(`/api/v1/alerts/events/${id}/ack`, { method: 'POST' })
    await loadAll()
    emit('changed')
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Acknowledge failed'
  }
}

async function silenceEvent(id: number) {
  try {
    await props.request(`/api/v1/alerts/events/${id}/silence`, {
      method: 'POST',
      body: JSON.stringify({ hours: 24 }),
    })
    msg.value = 'Alert silenced for 24 hours.'
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Silence failed'
  }
}

async function createChannel() {
  err.value = ''
  msg.value = ''
  let config: Record<string, unknown> = {}
  if(channelForm.value.kind in providers){
     config={url:channelForm.value.url,token:channelForm.value.token}
  }else if (channelForm.value.kind === 'webhook') {
    config = {
      url: channelForm.value.url,
      secret_header: channelForm.value.secret_header,
      secret_value: channelForm.value.secret_value,
    }
  } else if (channelForm.value.kind === 'telegram') {
    config = {
      bot_token: channelForm.value.bot_token,
      chat_id: channelForm.value.chat_id,
    }
  } else {
    config = {
      smtp_host: channelForm.value.smtp_host,
      smtp_port: Number(channelForm.value.smtp_port),
      username: channelForm.value.username,
      password: channelForm.value.password,
      from: channelForm.value.from,
      to: channelForm.value.to,
    }
  }
  try {
    await props.request('/api/v1/notification-channels', {
      method: 'POST',
      body: JSON.stringify({
        name: channelForm.value.name,
        kind: channelForm.value.kind,
        config,
        enabled: channelForm.value.enabled,
      }),
    })
    channelForm.value.name = ''
    channelForm.value.url=''
    channelForm.value.token=''
    channelForm.value.bot_token = ''
    channelForm.value.password = ''
    channelForm.value.secret_value = ''
    msg.value = 'Notification channel added.'
    await loadAll()
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Failed to create channel'
  }
}

async function testChannel(id: number) {
  err.value = ''
  msg.value = ''
  try {
    const r = await props.request(`/api/v1/notification-channels/${id}/test`, { method: 'POST' })
    const res = (await r.json()) as { ok: boolean; error?: string }
    const channel=channels.value.find(c=>c.id===id)
    if(channel)channel.failed=!res.ok
    if (res.ok) msg.value = 'Test notification sent successfully.'
    else err.value = `Test failed: ${res.error || 'unknown error'}`
  } catch (e) {
    err.value = e instanceof Error ? e.message : 'Test request failed'
  }
}

async function deleteChannel(id: number) {
  if (!window.confirm('Delete this notification channel?')) return
  try {
    await props.request(`/api/v1/notification-channels/${id}`, { method: 'DELETE' })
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
      <div class="eyebrow">ALERTING <span>·</span> NOTIFICATIONS</div>
      <h1>Alerts &amp; <em>channels.</em></h1>
      <p>Configure threshold/offline/expiry rules, manage active incidents, and test Telegram, Email, or Webhook notifications.</p>
    </div>
    <button class="refresh" @click="loadAll">↻ &nbsp; Refresh</button>
  </div>

  <p v-if="err" class="notice">{{ err }}</p>
  <p v-if="msg" class="notice ok">{{ msg }}</p>

  <!-- ALERT EVENTS -->
  <section class="panel">
    <div class="panel-head">
      <div>
        <div class="eyebrow">INCIDENT FEED</div>
        <h2>Alert events <span>{{ events.length }}</span></h2>
      </div>
    </div>
    <div v-if="!events.length" class="empty"><strong>No alert events recorded.</strong></div>
    <div v-else class="table-wrap">
      <table>
        <thead>
          <tr>
            <th>STATUS</th>
            <th>RULE</th>
            <th>TARGET</th>
            <th>MESSAGE</th>
            <th>TRIGGERED</th>
            <th>RESOLVED</th>
            <th>ACTIONS</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="ev in events" :key="ev.id">
            <td>
              <span class="status" :class="ev.status === 'resolved' ? 'is-online' : 'is-offline'">
                <i></i>{{ ev.status }}
              </span>
            </td>
            <td>{{ ev.rule_name }}</td>
            <td><code>{{ ev.target_key }}</code></td>
            <td>{{ ev.message }}</td>
            <td>{{ formatTime(ev.triggered_at) }}</td>
            <td>{{ formatTime(ev.resolved_at) }}</td>
            <td>
              <button v-if="ev.status === 'firing'" class="mini" @click="ackEvent(ev.id)">Ack</button>
              <button v-if="ev.status !== 'resolved'" class="mini" @click="silenceEvent(ev.id)">Silence 24h</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>

  <!-- ALERT RULES -->
  <section class="panel panel-body">
    <div class="eyebrow">ALERT RULES</div>
    <h2>Add rule</h2>
    <form class="sec-form" @submit.prevent="createRule">
      <div class="form-grid">
        <label>Rule name<input v-model="ruleForm.name" required placeholder="Node Offline / High CPU" /></label>
        <label>
          Metric
          <select v-model="ruleForm.metric">
            <option value="offline">Node Offline</option>
            <option value="cpu_high">CPU Usage (%)</option>
            <option value="memory_high">Memory Usage (%)</option>
            <option value="disk_high">Disk Usage (%)</option>
            <option value="traffic_quota">Monthly Traffic Quota (%)</option>
            <option value="expiry_soon">Expiry Remaining (days)</option>
            <option value="sanwang_any_loss">三网任意丢包率 (%)</option>
            <option value="sanwang_any_latency">三网任意平均延迟 (ms)</option>
            <option value="sanwang_ct_loss">电信丢包率 (%)</option>
            <option value="sanwang_ct_latency">电信平均延迟 (ms)</option>
            <option value="sanwang_cu_loss">联通丢包率 (%)</option>
            <option value="sanwang_cu_latency">联通平均延迟 (ms)</option>
            <option value="sanwang_cm_loss">移动丢包率 (%)</option>
            <option value="sanwang_cm_latency">移动平均延迟 (ms)</option>
          </select>
        </label>
        <label>
          Target node (blank = all)
          <select v-model="ruleForm.node_id">
            <option value="">All nodes</option>
            <option v-for="nid in nodeIds" :key="nid" :value="nid">{{ nid }}</option>
          </select>
        </label>
        <label v-if="ruleForm.metric !== 'offline'">Threshold<input v-model.number="ruleForm.threshold" type="number" step="0.1" min="-1" /></label>
        <label>Sustained duration (sec)<input v-model.number="ruleForm.duration_sec" type="number" min="0" /></label>
        <label>Cooldown (sec)<input v-model.number="ruleForm.cooldown_sec" type="number" min="0" /></label>
      </div>
      <button class="add">Create rule</button>
    </form>

    <div v-if="rules.length" class="table-wrap" style="margin-top: 16px">
      <table>
        <thead>
          <tr>
            <th>NAME</th>
            <th>METRIC</th>
            <th>SCOPE</th>
            <th>THRESHOLD</th>
            <th>DURATION</th>
            <th>COOLDOWN</th>
            <th>ACTION</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="r in rules" :key="r.id">
            <td>{{ r.name }}</td>
            <td><code>{{ r.metric }}</code></td>
            <td>{{ r.node_id || 'All' }}</td>
            <td>{{ r.metric === 'offline' ? '—' : r.threshold }}</td>
            <td>{{ r.duration_sec }}s</td>
            <td>{{ r.cooldown_sec }}s</td>
            <td><button class="mini danger" @click="deleteRule(r.id)">Delete</button></td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>

  <!-- NOTIFICATION CHANNELS -->
  <section class="panel panel-body">
    <div class="eyebrow">NOTIFICATION CHANNELS</div>
    <h2>Add channel</h2>
    <form class="sec-form" @submit.prevent="createChannel">
      <div class="form-grid">
        <label>Channel name<input v-model="channelForm.name" required placeholder="Ops Telegram / Webhook" /></label>
        <label>
          Channel type
          <select v-model="channelForm.kind" @change="channelForm.token='';channelForm.url=''">
            <option value="webhook">Webhook (HTTP POST)</option>
            <option value="telegram">Telegram Bot</option>
            <option v-for="(label,key) in providers" :key="key" :value="key">{{label}}</option>
            <option value="email">Email (SMTP)</option>
          </select>
        </label>
        <template v-if="channelForm.kind in providers">
          <label>HTTPS endpoint<input type="password" v-model="channelForm.url" required autocomplete="off"/></label>
          <label v-if="['gotify','ntfy'].includes(channelForm.kind)">Token<input type="password" v-model="channelForm.token" autocomplete="off"/></label>
        </template>
        <template v-else-if="channelForm.kind === 'webhook'">
          <label>Webhook URL<input v-model="channelForm.url" type="url" required placeholder="https://hooks.example.org/nodvanta" /></label>
          <label>Secret header (optional)<input v-model="channelForm.secret_header" placeholder="X-Nodvanta-Secret" /></label>
          <label>Secret value (optional)<input v-model="channelForm.secret_value" type="password" /></label>
        </template>
        <template v-else-if="channelForm.kind === 'telegram'">
          <label>Bot Token<input v-model="channelForm.bot_token" type="password" required /></label>
          <label>Chat ID<input v-model="channelForm.chat_id" required placeholder="-1001234567890" /></label>
        </template>
        <template v-else>
          <label>SMTP Host<input v-model="channelForm.smtp_host" required placeholder="smtp.example.org" /></label>
          <label>SMTP Port<input v-model.number="channelForm.smtp_port" type="number" required /></label>
          <label>Username<input v-model="channelForm.username" /></label>
          <label>Password<input v-model="channelForm.password" type="password" /></label>
          <label>From<input v-model="channelForm.from" required placeholder="alerts@example.org" /></label>
          <label>To<input v-model="channelForm.to" required placeholder="admin@example.org" /></label>
        </template>
      </div>
      <button class="add">Add channel</button>
    </form>

    <div v-if="channels.length" class="table-wrap" style="margin-top: 16px">
      <table>
        <thead>
          <tr>
            <th>NAME</th>
            <th>TYPE</th>
            <th>STATUS</th>
            <th>ACTIONS</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="c in channels" :key="c.id">
            <td>{{ c.name }}</td>
            <td><code>{{ c.kind }}</code></td>
            <td :class="{red:c.failed}">{{ c.failed ? '发送失败' : c.enabled ? 'Enabled' : 'Disabled' }}</td>
            <td>
              <button class="mini" @click="testChannel(c.id)">Test send</button>
              <button class="mini danger" @click="deleteChannel(c.id)">Delete</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>
