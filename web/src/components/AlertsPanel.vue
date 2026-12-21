<script setup lang="ts">
import { onMounted, ref } from 'vue'
import {
  formatError,
  translateChannelKind,
  translateMetric,
  translateStatus,
  useI18n,
} from '../i18n'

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
  failed: boolean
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
const { lang, t } = useI18n()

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

const providerKeys = [
  'wecom',
  'dingtalk',
  'feishu',
  'discord',
  'slack',
  'bark',
  'serverchan',
  'gotify',
  'ntfy',
] as const

const channelForm = ref({
  token: '',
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
    err.value = formatError(lang.value, e)
  }
}

const showDefaultsPreview = ref(false)
const defaultRuleOptions = ref([
  { key: 'offline', selected: true, labelKey: 'defaultRuleOffline' as const, name: '节点离线告警', metric: 'offline', threshold: 0, duration_sec: 180, cooldown_sec: 300 },
  { key: 'expiry', selected: true, labelKey: 'defaultRuleExpiry' as const, name: '到期 7 天提醒', metric: 'expiry_soon', threshold: 7, duration_sec: 0, cooldown_sec: 86400 },
  { key: 'sanwang_loss', selected: true, labelKey: 'defaultRuleSanwangLoss' as const, name: '三网滚动丢包 > 10%', metric: 'sanwang_any_loss', threshold: 10, duration_sec: 180, cooldown_sec: 600 },
  { key: 'disk_90', selected: true, labelKey: 'defaultRuleDisk90' as const, name: '磁盘占用 ≥ 90%', metric: 'disk_high', threshold: 90, duration_sec: 60, cooldown_sec: 600 },
  { key: 'disk_fc', selected: true, labelKey: 'defaultRuleDiskForecast' as const, name: '磁盘预计 ≤ 14 天写满', metric: 'disk_forecast_days', threshold: 14, duration_sec: 0, cooldown_sec: 86400 },
])

async function createSelectedDefaultRules() {
  const picked = defaultRuleOptions.value.filter((o) => o.selected)
  if (!picked.length) return
  err.value = ''
  msg.value = ''
  try {
    let created = 0
    for (const item of picked) {
      await props.request('/api/v1/alerts/rules', {
        method: 'POST',
        body: JSON.stringify({
          name: item.name,
          metric: item.metric,
          node_id: null,
          threshold: item.threshold,
          duration_sec: item.duration_sec,
          cooldown_sec: item.cooldown_sec,
          enabled: true,
        }),
      })
      created += 1
    }
    showDefaultsPreview.value = false
    msg.value = t('defaultRulesCreatedMsg', { n: created })
    await loadAll()
    emit('changed')
  } catch (e) {
    err.value = formatError(lang.value, e)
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
    msg.value = t('ruleCreatedMsg')
    await loadAll()
    emit('changed')
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function deleteRule(id: number) {
  if (!window.confirm(t('confirmDeleteRule'))) return
  try {
    await props.request(`/api/v1/alerts/rules/${id}`, { method: 'DELETE' })
    await loadAll()
    emit('changed')
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function ackEvent(id: number) {
  try {
    await props.request(`/api/v1/alerts/events/${id}/ack`, { method: 'POST' })
    await loadAll()
    emit('changed')
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function silenceEvent(id: number) {
  try {
    await props.request(`/api/v1/alerts/events/${id}/silence`, {
      method: 'POST',
      body: JSON.stringify({ hours: 24 }),
    })
    msg.value = t('alertSilencedMsg')
    await loadAll()
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function createChannel() {
  err.value = ''
  msg.value = ''
  let config: Record<string, unknown> = {}
  if ((providerKeys as readonly string[]).includes(channelForm.value.kind)) {
    config = {
      url: channelForm.value.url,
      ...(channelForm.value.token ? { token: channelForm.value.token } : {}),
    }
  } else if (channelForm.value.kind === 'webhook') {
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
    channelForm.value.bot_token = ''
    channelForm.value.password = ''
    channelForm.value.secret_value = ''
    channelForm.value.token = ''
    msg.value = t('channelAddedMsg')
    await loadAll()
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function testChannel(id: number) {
  err.value = ''
  msg.value = ''
  try {
    const r = await props.request(`/api/v1/notification-channels/${id}/test`, { method: 'POST' })
    const res = (await r.json()) as { ok: boolean; error?: string }
    if (res.ok) msg.value = t('testSuccessMsg')
    else err.value = t('testFailedMsg', { reason: res.error || t('unknown') })
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function deleteChannel(id: number) {
  if (!window.confirm(t('confirmDeleteChannel'))) return
  try {
    await props.request(`/api/v1/notification-channels/${id}`, { method: 'DELETE' })
    await loadAll()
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
      <div class="eyebrow">{{ t('alertsEyebrow') }}</div>
      <h1>{{ t('alertsTitle1') }}<em>{{ t('alertsTitle2') }}</em></h1>
      <p>{{ t('alertsDesc') }}</p>
    </div>
    <button class="refresh" @click="loadAll">↻ {{ t('refresh') }}</button>
  </div>

  <p v-if="err" class="notice">{{ err }}</p>
  <p v-if="msg" class="notice ok">{{ msg }}</p>

  <!-- ALERT EVENTS -->
  <section class="panel">
    <div class="panel-head">
      <div>
        <div class="eyebrow">{{ t('incidentFeedEyebrow') }}</div>
        <h2>{{ t('alertEventsHeading') }} <span>{{ events.length }}</span></h2>
      </div>
    </div>
    <div v-if="!events.length" class="empty"><strong>{{ t('noAlertEvents') }}</strong></div>
    <div v-else class="table-wrap">
      <table>
        <thead>
          <tr>
            <th>{{ t('colStatus') }}</th>
            <th>{{ t('colRule') }}</th>
            <th>{{ t('colTarget') }}</th>
            <th>{{ t('colMessage') }}</th>
            <th>{{ t('colTriggered') }}</th>
            <th>{{ t('colResolved') }}</th>
            <th>{{ t('colActions') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="ev in events" :key="ev.id">
            <td>
              <span class="status" :class="ev.status === 'resolved' ? 'is-online' : 'is-offline'">
                <i></i>{{ translateStatus(lang, ev.status) }}
              </span>
            </td>
            <td>{{ ev.rule_name }}</td>
            <td><code>{{ ev.target_key }}</code></td>
            <td>{{ ev.message }}</td>
            <td>{{ formatTime(ev.triggered_at) }}</td>
            <td>{{ formatTime(ev.resolved_at) }}</td>
            <td>
              <button v-if="ev.status === 'firing'" class="mini" @click="ackEvent(ev.id)">{{ t('ack') }}</button>
              <button v-if="ev.status !== 'resolved'" class="mini" @click="silenceEvent(ev.id)">{{ t('silence24h') }}</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>

  <!-- ALERT RULES -->
  <section class="panel panel-body">
    <div class="eyebrow">{{ t('alertRulesEyebrow') }}</div>
    <h2>{{ t('addRuleHeading') }}</h2>
    <form class="sec-form" @submit.prevent="createRule">
      <div class="form-grid">
        <label>{{ t('ruleNameLabel') }}<input v-model="ruleForm.name" required :placeholder="t('ruleNamePh')" /></label>
        <label>
          {{ t('ruleMetricLabel') }}
          <select v-model="ruleForm.metric">
            <option value="offline">{{ t('metricOffline') }}</option>
            <option value="cpu_high">{{ t('metricCpuHigh') }}</option>
            <option value="memory_high">{{ t('metricMemHigh') }}</option>
            <option value="disk_high">{{ t('metricDiskHigh') }}</option>
            <option value="disk_forecast_days">{{ t('metricDiskForecast') }}</option>
            <option value="traffic_quota">{{ t('metricTrafficQuota') }}</option>
            <option value="expiry_soon">{{ t('metricExpirySoon') }}</option>
            <option value="ip_change">{{ t('metricIpChange') }}</option>
            <option value="sanwang_any_loss">{{ t('metricSanwangAnyLoss') }}</option>
            <option value="sanwang_any_latency">{{ t('metricSanwangAnyLatency') }}</option>
            <option value="sanwang_ct_loss">{{ t('metricSanwangCtLoss') }}</option>
            <option value="sanwang_ct_latency">{{ t('metricSanwangCtLatency') }}</option>
            <option value="sanwang_cu_loss">{{ t('metricSanwangCuLoss') }}</option>
            <option value="sanwang_cu_latency">{{ t('metricSanwangCuLatency') }}</option>
            <option value="sanwang_cm_loss">{{ t('metricSanwangCmLoss') }}</option>
            <option value="sanwang_cm_latency">{{ t('metricSanwangCmLatency') }}</option>
          </select>
        </label>
        <label>
          {{ t('ruleTargetNodeLabel') }}
          <select v-model="ruleForm.node_id">
            <option value="">{{ t('allNodes') }}</option>
            <option v-for="nid in nodeIds" :key="nid" :value="nid">{{ nid }}</option>
          </select>
        </label>
        <label v-if="ruleForm.metric !== 'offline'">{{ t('ruleThresholdLabel') }}<input v-model.number="ruleForm.threshold" type="number" step="0.1" min="-1" /></label>
        <label>{{ t('ruleDurationLabel') }}<input v-model.number="ruleForm.duration_sec" type="number" min="0" /></label>
        <label>{{ t('ruleCooldownLabel') }}<input v-model.number="ruleForm.cooldown_sec" type="number" min="0" /></label>
      </div>
      <div class="policy-row" style="margin-top: 8px">
        <button class="add">{{ t('createRuleBtn') }}</button>
        <button type="button" class="nav-pill" @click="showDefaultsPreview = !showDefaultsPreview">{{ t('defaultRulesBtn') }}</button>
      </div>
    </form>

    <div v-if="showDefaultsPreview" class="panel panel-body" style="margin-top: 12px; border-color: var(--accent-border)">
      <strong>{{ t('defaultRulesPreviewTitle') }}</strong>
      <div class="stack-sm" style="margin: 10px 0">
        <label v-for="item in defaultRuleOptions" :key="item.key" class="check">
          <input v-model="item.selected" type="checkbox" />
          {{ t(item.labelKey) }}
        </label>
      </div>
      <div class="policy-row">
        <button type="button" class="add" :disabled="!defaultRuleOptions.some(o => o.selected)" @click="createSelectedDefaultRules">
          {{ t('defaultRulesConfirmBtn', { n: defaultRuleOptions.filter(o => o.selected).length }) }}
        </button>
        <button type="button" class="mini" @click="showDefaultsPreview = false">{{ t('defaultRulesCancelBtn') }}</button>
      </div>
    </div>

    <div v-if="rules.length" class="table-wrap" style="margin-top: 16px">
      <table>
        <thead>
          <tr>
            <th>{{ t('colName') }}</th>
            <th>{{ t('colMetric') }}</th>
            <th>{{ t('colScope') }}</th>
            <th>{{ t('colThreshold') }}</th>
            <th>{{ t('colDuration') }}</th>
            <th>{{ t('colCooldown') }}</th>
            <th>{{ t('colActions') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="r in rules" :key="r.id">
            <td>{{ r.name }}</td>
            <td>{{ translateMetric(lang, r.metric) }}</td>
            <td>{{ r.node_id || t('allNodes') }}</td>
            <td>{{ r.metric === 'offline' ? '—' : r.threshold }}</td>
            <td>{{ t('secondsUnit', { n: r.duration_sec }) }}</td>
            <td>{{ t('secondsUnit', { n: r.cooldown_sec }) }}</td>
            <td><button class="mini danger" @click="deleteRule(r.id)">{{ t('delete') }}</button></td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>

  <!-- NOTIFICATION CHANNELS -->
  <section class="panel panel-body">
    <div class="eyebrow">{{ t('channelsEyebrow') }}</div>
    <h2>{{ t('addChannelHeading') }}</h2>
    <form class="sec-form" @submit.prevent="createChannel">
      <div class="form-grid">
        <label>{{ t('channelNameLabel') }}<input v-model="channelForm.name" required :placeholder="t('channelNamePh')" /></label>
        <label>
          {{ t('channelTypeLabel') }}
          <select v-model="channelForm.kind" @change="channelForm.token = ''; channelForm.url = ''">
            <option value="webhook">{{ t('channelKindWebhook') }}</option>
            <option value="telegram">{{ t('channelKindTelegram') }}</option>
            <option v-for="key in providerKeys" :key="key" :value="key">{{ translateChannelKind(lang, key) }}</option>
            <option value="email">{{ t('channelKindEmail') }}</option>
          </select>
        </label>
        <template v-if="(providerKeys as readonly string[]).includes(channelForm.kind)">
          <label>{{ t('channelHttpsEndpoint') }}<input type="password" v-model="channelForm.url" required autocomplete="off" /></label>
          <label v-if="['gotify', 'ntfy'].includes(channelForm.kind)">{{ t('channelToken') }}<input type="password" v-model="channelForm.token" autocomplete="off" /></label>
        </template>
        <template v-else-if="channelForm.kind === 'webhook'">
          <label>{{ t('channelWebhookUrl') }}<input v-model="channelForm.url" type="url" required :placeholder="t('channelWebhookUrlPh')" /></label>
          <label>{{ t('channelSecretHeader') }}<input v-model="channelForm.secret_header" :placeholder="t('channelSecretHeaderPh')" /></label>
          <label>{{ t('channelSecretValue') }}<input v-model="channelForm.secret_value" type="password" /></label>
        </template>
        <template v-else-if="channelForm.kind === 'telegram'">
          <label>{{ t('channelBotToken') }}<input v-model="channelForm.bot_token" type="password" required /></label>
          <label>{{ t('channelChatId') }}<input v-model="channelForm.chat_id" required :placeholder="t('channelChatIdPh')" /></label>
        </template>
        <template v-else>
          <label>{{ t('channelSmtpHost') }}<input v-model="channelForm.smtp_host" required :placeholder="t('channelSmtpHostPh')" /></label>
          <label>{{ t('channelSmtpPort') }}<input v-model.number="channelForm.smtp_port" type="number" required /></label>
          <label>{{ t('username') }}<input v-model="channelForm.username" /></label>
          <label>{{ t('password') }}<input v-model="channelForm.password" type="password" /></label>
          <label>{{ t('channelFrom') }}<input v-model="channelForm.from" required :placeholder="t('channelFromPh')" /></label>
          <label>{{ t('channelTo') }}<input v-model="channelForm.to" required :placeholder="t('channelToPh')" /></label>
        </template>
      </div>
      <button class="add">{{ t('addChannelBtn') }}</button>
    </form>

    <div v-if="channels.length" class="table-wrap" style="margin-top: 16px">
      <table>
        <thead>
          <tr>
            <th>{{ t('colName') }}</th>
            <th>{{ t('colType') }}</th>
            <th>{{ t('colStatus') }}</th>
            <th>{{ t('colActions') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="c in channels" :key="c.id">
            <td>{{ c.name }}</td>
            <td>{{ translateChannelKind(lang, c.kind) }}</td>
            <td :class="{ red: c.failed }">{{ c.failed ? t('channelSendFailed') : c.enabled ? t('enabled') : t('disabled') }}</td>
            <td>
              <button class="mini" @click="testChannel(c.id)">{{ t('testSend') }}</button>
              <button class="mini danger" @click="deleteChannel(c.id)">{{ t('delete') }}</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>
