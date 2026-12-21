<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import Locations from './Locations.vue'
import MetricChart from './MetricChart.vue'
import { formatError, translateCityName, translateSeverity, translateStatus, useI18n } from '../i18n'
import { pushToast } from '../toast'
import {
  ALL_VERIFIED_V4_PRESETS,
  ALL_VERIFIED_V6_PRESETS,
  SANWANG_CITY_BUNDLES,
  findCityBundle,
  type SanwangCityBundle,
  type SanwangRegionId,
} from '../sanwangPresets'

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
  section?: 'all' | 'checks' | 'sanwang' | 'status_policy'
}>()
const showChecks = computed(() => !props.section || props.section === 'all' || props.section === 'checks')
const showSanwang = computed(() => !props.section || props.section === 'all' || props.section === 'sanwang')
const showStatusPolicy = computed(() => !props.section || props.section === 'all' || props.section === 'status_policy')

const cityRegionFilter = ref<'all' | SanwangRegionId>('all')
const citySearch = ref('')

const filteredCityBundles = computed(() => {
  const q = citySearch.value.trim().toLowerCase()
  return SANWANG_CITY_BUNDLES.filter((b) => {
    if (cityRegionFilter.value !== 'all' && b.region !== cityRegionFilter.value) return false
    if (!q) return true
    const hay = [
      b.id,
      translateCityName(lang.value, b.id),
      b.v4.ct,
      b.v4.cu,
      b.v4.cm,
      b.v6.ct,
      b.v6.cu,
      b.v6.cm,
    ]
      .join(' ')
      .toLowerCase()
    return hay.includes(q)
  })
})

const hasUnsavedProbeChanges = computed(() => {
  const s = settings.value
  const p = probeSettings.value
  return (
    (s.sanwang_city || 'guangzhou') !== p.sanwang_city ||
    (s.sanwang_mode || 'icmp') !== p.sanwang_mode ||
    (s.sanwang_ct_target ?? '202.96.128.86') !== p.sanwang_ct_target ||
    (s.sanwang_cu_target ?? '210.21.4.130') !== p.sanwang_cu_target ||
    (s.sanwang_cm_target ?? '211.136.192.6') !== p.sanwang_cm_target ||
    (s.sanwang_ct_v6_target ?? '240e:1f:1::1') !== p.sanwang_ct_v6_target ||
    (s.sanwang_cu_v6_target ?? '') !== p.sanwang_cu_v6_target ||
    (s.sanwang_cm_v6_target ?? '2409:8057:5c00:30::6') !== p.sanwang_cm_v6_target
  )
})

const emit = defineEmits<{ (e: 'changed'): void }>()
const { lang, t } = useI18n()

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
  sanwang_city: 'guangzhou',
  sanwang_mode: 'icmp',
  sanwang_ct_target: '202.96.128.86',
  sanwang_cu_target: '210.21.4.130',
  sanwang_cm_target: '211.136.192.6',
  sanwang_ct_v6_target: '240e:1f:1::1',
  sanwang_cu_v6_target: '',
  sanwang_cm_v6_target: '2409:8057:5c00:30::6',
  sanwang_ct_city: '广州',
  sanwang_cu_city: '广州',
  sanwang_cm_city: '广州',
  sanwang_ct_v6_city: '广州',
  sanwang_cu_v6_city: '',
  sanwang_cm_v6_city: '广州',
  sanwang_ct_dist_km: '0',
  sanwang_cu_dist_km: '0',
  sanwang_cm_dist_km: '0',
  sanwang_ct_v6_dist_km: '0',
  sanwang_cu_v6_dist_km: '0',
  sanwang_cm_v6_dist_km: '0',
  sanwang_interval_sec: '60',
  disk_warn_percent: '80',
  disk_danger_percent: '90',
  latency_warn_ms: '100',
  latency_danger_ms: '200',
  loss_warn_percent: '0',
  loss_danger_percent: '10',
})

function cityLabel(id: string): string {
  return translateCityName(lang.value, id)
}

function selectCityBundle(bundle: SanwangCityBundle) {
  probeSettings.value.sanwang_city = bundle.id
  probeSettings.value.sanwang_ct_target = bundle.v4.ct
  probeSettings.value.sanwang_cu_target = bundle.v4.cu
  probeSettings.value.sanwang_cm_target = bundle.v4.cm
  probeSettings.value.sanwang_ct_v6_target = bundle.v6.ct
  probeSettings.value.sanwang_cu_v6_target = bundle.v6.cu
  probeSettings.value.sanwang_cm_v6_target = bundle.v6.cm
  probeSettings.value.sanwang_ct_city = bundle.metaV4.ct.cityZh
  probeSettings.value.sanwang_cu_city = bundle.metaV4.cu.cityZh
  probeSettings.value.sanwang_cm_city = bundle.metaV4.cm.cityZh
  probeSettings.value.sanwang_ct_v6_city = bundle.metaV6.ct.cityZh
  probeSettings.value.sanwang_cu_v6_city = bundle.metaV6.cu.cityZh
  probeSettings.value.sanwang_cm_v6_city = bundle.metaV6.cm.cityZh
  probeSettings.value.sanwang_ct_dist_km = String(bundle.metaV4.ct.distanceKm || 0)
  probeSettings.value.sanwang_cu_dist_km = String(bundle.metaV4.cu.distanceKm || 0)
  probeSettings.value.sanwang_cm_dist_km = String(bundle.metaV4.cm.distanceKm || 0)
  probeSettings.value.sanwang_ct_v6_dist_km = String(bundle.metaV6.ct.distanceKm || 0)
  probeSettings.value.sanwang_cu_v6_dist_km = String(bundle.metaV6.cu.distanceKm || 0)
  probeSettings.value.sanwang_cm_v6_dist_km = String(bundle.metaV6.cm.distanceKm || 0)
}

function formatTargetCityTag(meta: { ip: string; cityZh: string; cityEn: string; distanceKm: number }): string {
  if (!meta.ip) return t('sanwangMissingV6Note')
  const city = lang.value === 'zh' ? meta.cityZh : meta.cityEn
  const dist = meta.distanceKm > 0 ? `+${meta.distanceKm}km` : t('sanwangSameCityTag')
  return `${city}(${dist})`
}

function markCustomIfDiverged() {
  const b = findCityBundle(probeSettings.value.sanwang_city)
  if (!b) {
    probeSettings.value.sanwang_city = 'custom'
    return
  }
  const check = (
    val: string,
    expected: string,
    cityKey: 'sanwang_ct_city' | 'sanwang_cu_city' | 'sanwang_cm_city' | 'sanwang_ct_v6_city' | 'sanwang_cu_v6_city' | 'sanwang_cm_v6_city',
    distKey: 'sanwang_ct_dist_km' | 'sanwang_cu_dist_km' | 'sanwang_cm_dist_km' | 'sanwang_ct_v6_dist_km' | 'sanwang_cu_v6_dist_km' | 'sanwang_cm_v6_dist_km',
  ) => {
    if (val !== expected) {
      probeSettings.value[cityKey] = t('carrierCustomCity')
      probeSettings.value[distKey] = '0'
      return false
    }
    return true
  }
  const ok =
    check(probeSettings.value.sanwang_ct_target, b.v4.ct, 'sanwang_ct_city', 'sanwang_ct_dist_km') &&
    check(probeSettings.value.sanwang_cu_target, b.v4.cu, 'sanwang_cu_city', 'sanwang_cu_dist_km') &&
    check(probeSettings.value.sanwang_cm_target, b.v4.cm, 'sanwang_cm_city', 'sanwang_cm_dist_km') &&
    check(probeSettings.value.sanwang_ct_v6_target, b.v6.ct, 'sanwang_ct_v6_city', 'sanwang_ct_v6_dist_km') &&
    check(probeSettings.value.sanwang_cu_v6_target, b.v6.cu, 'sanwang_cu_v6_city', 'sanwang_cu_v6_dist_km') &&
    check(probeSettings.value.sanwang_cm_v6_target, b.v6.cm, 'sanwang_cm_v6_city', 'sanwang_cm_v6_dist_km')
  if (!ok) {
    probeSettings.value.sanwang_city = 'custom'
  }
}

function pickCarrierPreset(
  field:
    | 'sanwang_ct_target'
    | 'sanwang_cu_target'
    | 'sanwang_cm_target'
    | 'sanwang_ct_v6_target'
    | 'sanwang_cu_v6_target'
    | 'sanwang_cm_v6_target',
  e: Event,
) {
  const val = (e.target as HTMLSelectElement).value
  if (val) {
    probeSettings.value[field] = val
    markCustomIfDiverged()
  }
}

const historyTimestamps = computed(() => history.value.map((p) => p.ts))
const latencySeries = computed(() => [
  { label: t('checkLatencySeries'), color: '#83e5c0', values: history.value.map((p) => p.latency_ms) },
])
const lossPercent = computed(() => {
  if (!history.value.length) return 0
  const failed = history.value.filter((p) => !p.ok).length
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
      sanwang_city: settings.value.sanwang_city || 'guangzhou',
      sanwang_mode: settings.value.sanwang_mode || 'icmp',
      sanwang_ct_target: settings.value.sanwang_ct_target ?? '202.96.128.86',
      sanwang_cu_target: settings.value.sanwang_cu_target ?? '210.21.4.130',
      sanwang_cm_target: settings.value.sanwang_cm_target ?? '211.136.192.6',
      sanwang_ct_v6_target: settings.value.sanwang_ct_v6_target ?? '240e:1f:1::1',
      sanwang_cu_v6_target: settings.value.sanwang_cu_v6_target ?? '',
      sanwang_cm_v6_target: settings.value.sanwang_cm_v6_target ?? '2409:8057:5c00:30::6',
      sanwang_ct_city: settings.value.sanwang_ct_city ?? '广州',
      sanwang_cu_city: settings.value.sanwang_cu_city ?? '广州',
      sanwang_cm_city: settings.value.sanwang_cm_city ?? '广州',
      sanwang_ct_v6_city: settings.value.sanwang_ct_v6_city ?? '广州',
      sanwang_cu_v6_city: settings.value.sanwang_cu_v6_city ?? '',
      sanwang_cm_v6_city: settings.value.sanwang_cm_v6_city ?? '广州',
      sanwang_ct_dist_km: settings.value.sanwang_ct_dist_km ?? '0',
      sanwang_cu_dist_km: settings.value.sanwang_cu_dist_km ?? '0',
      sanwang_cm_dist_km: settings.value.sanwang_cm_dist_km ?? '0',
      sanwang_ct_v6_dist_km: settings.value.sanwang_ct_v6_dist_km ?? '0',
      sanwang_cu_v6_dist_km: settings.value.sanwang_cu_v6_dist_km ?? '0',
      sanwang_cm_v6_dist_km: settings.value.sanwang_cm_v6_dist_km ?? '0',
      sanwang_interval_sec: settings.value.sanwang_interval_sec || '60',
      disk_warn_percent: settings.value.disk_warn_percent || '80',
      disk_danger_percent: settings.value.disk_danger_percent || '90',
      latency_warn_ms: settings.value.latency_warn_ms || '100',
      latency_danger_ms: settings.value.latency_danger_ms || '200',
      loss_warn_percent: settings.value.loss_warn_percent || '0',
      loss_danger_percent: settings.value.loss_danger_percent || '10',
    }
  } catch (e) {
    err.value = formatError(lang.value, e)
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
    msg.value = t('checkCreatedMsg')
    await loadAll()
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function addExampleCheck() {
  err.value = ''
  msg.value = ''
  try {
    const r = await props.request('/api/v1/checks', {
      method: 'POST',
      body: JSON.stringify({
        name: '面板健康检查',
        kind: 'http',
        target: `${window.location.origin}/api/health`,
        interval_sec: 60,
        timeout_sec: 10,
        expected_status: 200,
        keyword: 'ok',
        ssl_warn_days: 14,
        public: false,
        enabled: true,
      }),
    })
    if (!r.ok) throw new Error(await r.text())
    msg.value = t('checksExampleCreatedMsg')
    pushToast(t('checksExampleCreatedMsg'), 'success')
    await loadAll()
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function runCheck(c: ServiceCheck) {
  err.value = ''
  msg.value = ''
  try {
    const r = await props.request(`/api/v1/checks/${c.id}/run`, { method: 'POST' })
    const res = (await r.json()) as CheckPoint
    msg.value = t('checkRunResultMsg', {
      name: c.name,
      state: res.ok ? t('up') : t('down'),
      detail: res.message,
    })
    await loadAll()
    if (selectedCheck.value?.id === c.id) {
      await loadHistory(c)
    }
    emit('changed')
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function loadHistory(c: ServiceCheck) {
  selectedCheck.value = c
  try {
    const r = await props.request(`/api/v1/checks/${c.id}/history`)
    history.value = (await r.json()) as CheckPoint[]
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

function exportCheckCsv() {
  if (!selectedCheck.value || !history.value.length) return
  const rows = [
    ['timestamp', 'ok', 'latency_ms', 'status_code', 'ssl_days_left', 'message'],
    ...history.value.map((p) => [
      new Date(p.ts * 1000).toISOString(),
      p.ok ? '1' : '0',
      String(p.latency_ms),
      p.status_code == null ? '' : String(p.status_code),
      p.ssl_days_left == null ? '' : String(p.ssl_days_left),
      `"${(p.message || '').replace(/"/g, '""')}"`,
    ]),
  ]
  const blob = new Blob([rows.map((r) => r.join(',')).join('\n')], { type: 'text/csv;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = `nodvanta-check-${selectedCheck.value.id}.csv`
  a.click()
  URL.revokeObjectURL(url)
}

async function deleteCheck(id: number) {
  if (!window.confirm(t('confirmDeleteCheck'))) return
  try {
    await props.request(`/api/v1/checks/${id}`, { method: 'DELETE' })
    if (selectedCheck.value?.id === id) selectedCheck.value = null
    await loadAll()
  } catch (e) {
    err.value = formatError(lang.value, e)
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
    msg.value = t('settingUpdatedMsg', { key })
  } catch (e) {
    err.value = formatError(lang.value, e)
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
    msg.value = t('sanwangCitySwitchedSaved')
    pushToast(t('sanwangCitySwitchedSaved'), 'success')
  } catch (e) {
    err.value = formatError(lang.value, e)
  }
}

async function clearSanwangHistory() {
  if (!window.confirm(t('confirmClearSanwang'))) return
  err.value = ''
  msg.value = ''
  try {
    const r = await props.request('/api/v1/sanwang/history', { method: 'DELETE' })
    const res = (await r.json()) as { raw_deleted: number; hourly_deleted: number }
    msg.value = t('sanwangClearedMsg', { raw: res.raw_deleted, hourly: res.hourly_deleted })
  } catch (e) {
    err.value = formatError(lang.value, e)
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
    msg.value = t('incidentPublishedMsg')
    await loadAll()
  } catch (e) {
    err.value = formatError(lang.value, e)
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
    err.value = formatError(lang.value, e)
  }
}

async function deleteIncident(id: number) {
  if (!window.confirm(t('confirmDeleteIncident'))) return
  try {
    await props.request(`/api/v1/incidents/${id}`, { method: 'DELETE' })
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
      <div class="eyebrow">{{ t('checksEyebrow') }}</div>
      <h1>{{ t('checksTitle1') }}<em>{{ t('checksTitle2') }}</em></h1>
      <p>{{ t('checksDesc') }}</p>
    </div>
    <button class="refresh" @click="loadAll">↻ {{ t('refresh') }}</button>
  </div>

  <p v-if="err" class="notice">{{ err }}</p>
  <p v-if="msg" class="notice ok">{{ msg }}</p>

  <!-- STATUS PAGE, PRIVACY & SSRF SETTINGS -->
  <section v-if="showStatusPolicy" class="panel panel-body">
    <div class="eyebrow">{{ t('policiesEyebrow') }}</div>
    <h2>{{ t('policiesHeading') }}</h2>
    <p class="hint">{{ t('policiesHint') }}</p>
    <div class="policy-row">
      <button class="nav-pill" :class="{ active: settings.public_status_enabled !== 'false' }" @click="toggleSetting('public_status_enabled', true)">
        {{ t('policyPublicStatus', { state: settings.public_status_enabled !== 'false' ? t('stateOn') : t('stateOff') }) }}
      </button>
      <button class="nav-pill" :class="{ active: settings.public_show_os !== 'false' }" @click="toggleSetting('public_show_os', true)">
        {{ t('policyShowOs', { state: settings.public_show_os !== 'false' ? t('stateShow') : t('stateHide') }) }}
      </button>
      <button class="nav-pill" :class="{ active: settings.public_show_mounts === 'true' }" @click="toggleSetting('public_show_mounts', false)">
        {{ t('policyShowMounts', { state: settings.public_show_mounts === 'true' ? t('stateShow') : t('stateHide') }) }}
      </button>
      <button class="nav-pill" :class="{ active: settings.public_show_provider !== 'false' }" @click="toggleSetting('public_show_provider', true)">
        {{ t('policyShowProvider', { state: settings.public_show_provider !== 'false' ? t('stateShow') : t('stateHide') }) }}
      </button>
      <button class="nav-pill" :class="{ active: settings.public_show_expiry !== 'false' }" @click="toggleSetting('public_show_expiry', true)">
        {{ t('policyShowExpiry', { state: settings.public_show_expiry !== 'false' ? t('stateShow') : t('stateHide') }) }}
      </button>
      <button class="nav-pill" :class="{ active: settings.public_show_sanwang !== 'false' }" @click="toggleSetting('public_show_sanwang', true)">
        {{ t('policyShowSanwang', { state: settings.public_show_sanwang !== 'false' ? t('stateShow') : t('stateHide') }) }}
      </button>
      <button class="nav-pill" :class="{ active: settings.public_show_unlock === 'true' }" @click="toggleSetting('public_show_unlock', false)">
        {{ t('diagPublicShowUnlock', { state: settings.public_show_unlock === 'true' ? t('stateShow') : t('stateHide') }) }}
      </button>
      <button class="nav-pill" :class="{ active: settings.allow_private_checks === 'true' }" @click="toggleSetting('allow_private_checks', false)">
        {{ t('policyAllowPrivate', { state: settings.allow_private_checks === 'true' ? t('stateAllowed') : t('stateBlocked') }) }}
      </button>
      <a class="nav-pill" href="/status" target="_blank" rel="noopener">{{ t('openStatusLink') }}</a>
    </div>
  </section>

  <!-- SANWANG TARGETS & VISUAL THRESHOLDS -->
  <section v-if="showSanwang" class="panel panel-body">
    <div class="appearance-toolbar">
      <div>
        <div class="eyebrow">{{ t('sanwangConfigEyebrow') }}</div>
        <h2>{{ t('sanwangConfigHeading') }}</h2>
      </div>
      <span v-if="hasUnsavedProbeChanges" class="unsaved-badge">{{ t('unsavedChangesTag') }}</span>
    </div>
    <p class="hint">{{ t('sanwangCityBundleHint') }}</p>
    <form class="sec-form" @submit.prevent="saveProbeSettings">
      <div class="city-bundle-section">
        <div class="filter-bar" style="margin-top: 8px">
          <div class="filter-pills">
            <button type="button" class="filter-pill" :class="{ active: cityRegionFilter === 'all' }" @click="cityRegionFilter = 'all'">{{ t('cityRegionAll') }} <b>{{ SANWANG_CITY_BUNDLES.length }}</b></button>
            <button type="button" class="filter-pill" :class="{ active: cityRegionFilter === 'south' }" @click="cityRegionFilter = 'south'">{{ t('cityRegionSouth') }}</button>
            <button type="button" class="filter-pill" :class="{ active: cityRegionFilter === 'east' }" @click="cityRegionFilter = 'east'">{{ t('cityRegionEast') }}</button>
            <button type="button" class="filter-pill" :class="{ active: cityRegionFilter === 'north' }" @click="cityRegionFilter = 'north'">{{ t('cityRegionNorth') }}</button>
            <button type="button" class="filter-pill" :class="{ active: cityRegionFilter === 'central' }" @click="cityRegionFilter = 'central'">{{ t('cityRegionCentral') }}</button>
            <button type="button" class="filter-pill" :class="{ active: cityRegionFilter === 'southwest' }" @click="cityRegionFilter = 'southwest'">{{ t('cityRegionSouthwest') }}</button>
            <button type="button" class="filter-pill" :class="{ active: cityRegionFilter === 'northwest' }" @click="cityRegionFilter = 'northwest'">{{ t('cityRegionNorthwest') }}</button>
          </div>
          <input v-model="citySearch" type="search" :placeholder="t('citySearchPh')" style="width: 190px" />
        </div>
        <div class="city-bundle-grid">
          <button
            v-for="b in filteredCityBundles"
            :key="b.id"
            type="button"
            class="city-bundle-card"
            :class="{ active: probeSettings.sanwang_city === b.id }"
            @click="selectCityBundle(b)"
          >
            <div class="city-bundle-head">
              <strong>{{ cityLabel(b.id) }}</strong>
              <span v-if="b.id === 'guangzhou'" class="city-default-badge">{{ t('sanwangCityDefaultTag') }}</span>
            </div>
            <div class="city-bundle-meta">
              <span>{{ `${t('swShortV4')}: ${formatTargetCityTag(b.metaV4.ct)} · ${formatTargetCityTag(b.metaV4.cu)} · ${formatTargetCityTag(b.metaV4.cm)}` }}</span>
              <span>{{ `${t('swShortV6')}: ${formatTargetCityTag(b.metaV6.ct)} · ${formatTargetCityTag(b.metaV6.cu)} · ${formatTargetCityTag(b.metaV6.cm)}` }}</span>
            </div>
          </button>
        </div>
      </div>

      <div class="eyebrow" style="margin: 14px 0 8px">{{ t('sanwangCustomTargetsTitle') }}</div>
      <div class="form-grid">
        <label>
          {{ t('probeModeLabel') }}
          <select v-model="probeSettings.sanwang_mode">
            <option value="icmp">{{ t('probeModeIcmp') }}</option>
            <option value="tcp">{{ t('probeModeTcp') }}</option>
          </select>
        </label>
        <label class="preset-stack">
          {{ t('targetCtLabel') }}
          <input v-model="probeSettings.sanwang_ct_target" required placeholder="202.96.128.86" @input="markCustomIfDiverged" />
          <select :value="ALL_VERIFIED_V4_PRESETS.ct.some(p => p.ip === probeSettings.sanwang_ct_target) ? probeSettings.sanwang_ct_target : ''" @change="pickCarrierPreset('sanwang_ct_target', $event)">
            <option value="">{{ t('sanwangPresetCustom') }}</option>
            <option v-for="p in ALL_VERIFIED_V4_PRESETS.ct" :key="p.ip" :value="p.ip">{{ lang === 'zh' ? p.labelZh : p.labelEn }}</option>
          </select>
        </label>
        <label class="preset-stack">
          {{ t('targetCuLabel') }}
          <input v-model="probeSettings.sanwang_cu_target" required placeholder="210.21.4.130" @input="markCustomIfDiverged" />
          <select :value="ALL_VERIFIED_V4_PRESETS.cu.some(p => p.ip === probeSettings.sanwang_cu_target) ? probeSettings.sanwang_cu_target : ''" @change="pickCarrierPreset('sanwang_cu_target', $event)">
            <option value="">{{ t('sanwangPresetCustom') }}</option>
            <option v-for="p in ALL_VERIFIED_V4_PRESETS.cu" :key="p.ip" :value="p.ip">{{ lang === 'zh' ? p.labelZh : p.labelEn }}</option>
          </select>
        </label>
        <label class="preset-stack">
          {{ t('targetCmLabel') }}
          <input v-model="probeSettings.sanwang_cm_target" required placeholder="211.136.192.6" @input="markCustomIfDiverged" />
          <select :value="ALL_VERIFIED_V4_PRESETS.cm.some(p => p.ip === probeSettings.sanwang_cm_target) ? probeSettings.sanwang_cm_target : ''" @change="pickCarrierPreset('sanwang_cm_target', $event)">
            <option value="">{{ t('sanwangPresetCustom') }}</option>
            <option v-for="p in ALL_VERIFIED_V4_PRESETS.cm" :key="p.ip" :value="p.ip">{{ lang === 'zh' ? p.labelZh : p.labelEn }}</option>
          </select>
        </label>
        <label class="preset-stack">
          {{ t('targetCtV6Label') }}
          <input v-model="probeSettings.sanwang_ct_v6_target" :placeholder="t('sanwangMissingV6Note')" @input="markCustomIfDiverged" />
          <select :value="ALL_VERIFIED_V6_PRESETS.ct.some(p => p.ip === probeSettings.sanwang_ct_v6_target) ? probeSettings.sanwang_ct_v6_target : ''" @change="pickCarrierPreset('sanwang_ct_v6_target', $event)">
            <option value="">{{ t('sanwangPresetCustom') }}</option>
            <option v-for="p in ALL_VERIFIED_V6_PRESETS.ct" :key="p.ip" :value="p.ip">{{ lang === 'zh' ? p.labelZh : p.labelEn }}</option>
          </select>
        </label>
        <label class="preset-stack">
          {{ t('targetCuV6Label') }}
          <input v-model="probeSettings.sanwang_cu_v6_target" :placeholder="t('sanwangMissingV6Note')" @input="markCustomIfDiverged" />
          <select :value="ALL_VERIFIED_V6_PRESETS.cu.some(p => p.ip === probeSettings.sanwang_cu_v6_target) ? probeSettings.sanwang_cu_v6_target : ''" @change="pickCarrierPreset('sanwang_cu_v6_target', $event)">
            <option value="">{{ t('sanwangPresetCustom') }}</option>
            <option v-for="p in ALL_VERIFIED_V6_PRESETS.cu" :key="p.ip" :value="p.ip">{{ lang === 'zh' ? p.labelZh : p.labelEn }}</option>
          </select>
        </label>
        <label class="preset-stack">
          {{ t('targetCmV6Label') }}
          <input v-model="probeSettings.sanwang_cm_v6_target" :placeholder="t('sanwangMissingV6Note')" @input="markCustomIfDiverged" />
          <select :value="ALL_VERIFIED_V6_PRESETS.cm.some(p => p.ip === probeSettings.sanwang_cm_v6_target) ? probeSettings.sanwang_cm_v6_target : ''" @change="pickCarrierPreset('sanwang_cm_v6_target', $event)">
            <option value="">{{ t('sanwangPresetCustom') }}</option>
            <option v-for="p in ALL_VERIFIED_V6_PRESETS.cm" :key="p.ip" :value="p.ip">{{ lang === 'zh' ? p.labelZh : p.labelEn }}</option>
          </select>
        </label>
        <label>{{ t('probeIntervalLabel') }}<input v-model="probeSettings.sanwang_interval_sec" type="number" min="10" max="3600" /></label>
        <label>{{ t('diskWarnLabel') }}<input v-model="probeSettings.disk_warn_percent" type="number" min="1" max="99" /></label>
        <label>{{ t('diskDangerLabel') }}<input v-model="probeSettings.disk_danger_percent" type="number" min="1" max="100" /></label>
        <label>{{ t('latencyWarnLabel') }}<input v-model="probeSettings.latency_warn_ms" type="number" min="1" max="5000" /></label>
        <label>{{ t('latencyDangerLabel') }}<input v-model="probeSettings.latency_danger_ms" type="number" min="1" max="10000" /></label>
      </div>
      <div class="policy-row" style="margin-top: 10px">
        <button class="add">{{ t('saveConfigBtn') }}</button>
        <button type="button" class="mini danger" @click="clearSanwangHistory">{{ t('clearSanwangHistoryBtn') }}</button>
      </div>
    </form>
  </section>

  <!-- ADD CHECK -->
  <section v-if="showChecks" class="panel panel-body">
    <div class="eyebrow">{{ t('syntheticChecksEyebrow') }}</div>
    <h2>{{ t('addCheckHeading') }}</h2>
    <form class="sec-form" @submit.prevent="createCheck">
      <div class="form-grid">
        <label>{{ t('colName') }}<input v-model="checkForm.name" required :placeholder="t('checkNamePh')" /></label>
        <label>
          {{ t('colType') }}
          <select v-model="checkForm.kind">
            <option value="http">{{ t('checkKindHttp') }}</option>
            <option value="tcp">{{ t('checkKindTcp') }}</option>
            <option value="ping">{{ t('checkKindPing') }}</option>
            <option value="dns">{{ t('checkKindDns') }}</option>
            <option value="ssl">{{ t('checkKindSsl') }}</option>
          </select>
        </label>
        <label>{{ t('colTarget') }}<input v-model="checkForm.target" required :placeholder="t('checkTargetPh')" /></label>
        <label>{{ t('checkIntervalLabel') }}<input v-model.number="checkForm.interval_sec" type="number" min="10" /></label>
        <label v-if="checkForm.kind === 'http'">{{ t('checkExpectedStatus') }}<input v-model.number="checkForm.expected_status" type="number" /></label>
        <label v-if="checkForm.kind === 'http'">{{ t('checkKeywordLabel') }}<input v-model="checkForm.keyword" :placeholder="t('checkKeywordPh')" /></label>
        <label v-if="checkForm.kind === 'ssl'">{{ t('checkSslWarnDays') }}<input v-model.number="checkForm.ssl_warn_days" type="number" min="1" /></label>
      </div>
      <label class="check"><input v-model="checkForm.public" type="checkbox" /> {{ t('checkPublicLabel') }}</label>
      <button class="add">{{ t('createCheckBtn') }}</button>
    </form>

    <div v-if="!checks.length" class="empty" style="margin-top: 14px">
      <strong>{{ t('checksEmptyTitle') }}</strong>
      <button type="button" class="add" style="margin-top: 10px" @click="addExampleCheck">{{ t('checksAddExampleBtn') }}</button>
    </div>
    <div v-if="checks.length" class="table-wrap" style="margin-top: 16px">
      <table>
        <thead>
          <tr>
            <th>{{ t('colName') }}</th>
            <th>{{ t('colType') }}</th>
            <th class="hide-sm">{{ t('colTarget') }}</th>
            <th>{{ t('colStatus') }}</th>
            <th class="hide-sm">{{ t('colLatency') }}</th>
            <th class="hide-sm">{{ t('colSslDays') }}</th>
            <th class="hide-sm">{{ t('colMessage') }}</th>
            <th class="col-actions">{{ t('colActions') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="c in checks" :key="c.id">
            <td>{{ c.name }} <small v-if="c.public" class="green">{{ t('publicTag') }}</small></td>
            <td><code>{{ c.kind.toUpperCase() }}</code></td>
            <td class="hide-sm wrap-cell">{{ c.target }}<Locations v-if="c.kind !== 'ssl'" :id="c.id" :request="request" /></td>
            <td>
              <span class="status" :class="c.last_status === 'up' ? 'is-online' : 'is-offline'">
                <i></i>{{ translateStatus(lang, c.last_status) }}
              </span>
            </td>
            <td class="hide-sm">{{ c.last_latency_ms != null ? `${c.last_latency_ms} ms` : '—' }}</td>
            <td class="hide-sm">{{ c.last_ssl_days != null ? t('daysUnit', { n: c.last_ssl_days }) : '—' }}</td>
            <td class="hide-sm wrap-cell">{{ c.last_message || '—' }}</td>
            <td class="col-actions">
              <div class="actions-cell-wrap">
                <button class="mini" @click="runCheck(c)">{{ t('run') }}</button>
                <button class="mini" @click="loadHistory(c)">{{ t('chart') }}</button>
                <button class="mini danger" @click="deleteCheck(c.id)">{{ t('delete') }}</button>
              </div>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>

  <!-- CHECK LATENCY & LOSS CHART -->
  <section v-if="showChecks && selectedCheck" class="panel panel-body">
    <div class="panel-head" style="padding: 0 0 8px">
      <div>
        <div class="eyebrow">{{ t('checkHistoryEyebrow') }}</div>
        <h2>{{ t('checkHistoryHeading', { name: selectedCheck.name, loss: lossPercent.toFixed(1) }) }}</h2>
      </div>
      <button v-if="history.length" class="mini" @click="exportCheckCsv">{{ t('exportCsvBtn') }}</button>
    </div>
    <MetricChart
      :title="t('checkLatencyChartTitle', { name: selectedCheck.name })"
      :timestamps="historyTimestamps"
      :series="latencySeries"
      :format-value="fmtMs"
    />
  </section>

  <!-- STATUS INCIDENTS -->
  <section v-if="showStatusPolicy" class="panel panel-body">
    <div class="eyebrow">{{ t('announcementsEyebrow') }}</div>
    <h2>{{ t('announcementsHeading') }}</h2>
    <form class="sec-form" @submit.prevent="createIncident">
      <div class="form-grid">
        <label>{{ t('colTitle') }}<input v-model="incForm.title" required :placeholder="t('incidentTitlePh')" /></label>
        <label>
          {{ t('colSeverity') }}
          <select v-model="incForm.severity">
            <option value="info">{{ t('sevInfo') }}</option>
            <option value="warning">{{ t('sevWarning') }}</option>
            <option value="critical">{{ t('sevCritical') }}</option>
          </select>
        </label>
      </div>
      <label>{{ t('incidentDetailsLabel') }}<textarea v-model="incForm.body" rows="3" required></textarea></label>
      <button class="add">{{ t('publishNoticeBtn') }}</button>
    </form>

    <div v-if="incidents.length" class="table-wrap" style="margin-top: 16px">
      <table>
        <thead>
          <tr>
            <th>{{ t('colTitle') }}</th>
            <th>{{ t('colSeverity') }}</th>
            <th>{{ t('colStatus') }}</th>
            <th>{{ t('colCreated') }}</th>
            <th>{{ t('colActions') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="inc in incidents" :key="inc.id">
            <td>{{ inc.title }}</td>
            <td>{{ translateSeverity(lang, inc.severity) }}</td>
            <td>{{ translateStatus(lang, inc.status) }}</td>
            <td>{{ new Date(inc.created_at).toLocaleString() }}</td>
            <td>
              <button v-if="inc.status !== 'resolved'" class="mini" @click="resolveIncident(inc)">{{ t('resolve') }}</button>
              <button class="mini danger" @click="deleteIncident(inc.id)">{{ t('delete') }}</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>
