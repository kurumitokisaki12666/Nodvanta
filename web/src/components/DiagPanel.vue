<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { formatError, useI18n } from '../i18n'
import { pushToast } from '../toast'

type NodeBrief = {
  id: string
  name: string
  online: boolean
}

type RouteHop = {
  hop: number
  ip: string
  rtt_ms: number | null
  asn?: string | null
  org?: string | null
}

type RouteResult = {
  target?: string
  tool?: string
  hops?: RouteHop[]
  route_type?: string
  route_evidence?: string
  error?: string | null
  tested_at?: string
}

type UnlockService = {
  service: string
  status: string
  region?: string | null
  detail?: string
}

type UnlockResult = {
  egress_ip?: string | null
  services?: UnlockService[]
  tested_at?: string
}

type DiagJob = {
  id: number
  node_id: string
  kind: string
  target: string
  status: string
  result: (RouteResult & UnlockResult) | null
  created_at: string
  completed_at: string | null
}

const props = defineProps<{
  request: (path: string, init?: RequestInit) => Promise<Response>
  mode: 'route' | 'unlock'
  nodes: NodeBrief[]
}>()

const { lang, t } = useI18n()

const selectedNodeId = ref('')
const routeTarget = ref('202.96.128.86')
const jobs = ref<DiagJob[]>([])
const busy = ref(false)
const panelRouteOut = ref('')
const panelIpOut = ref<Record<string, unknown> | null>(null)

const nodeNameMap = computed(() => {
  const m: Record<string, string> = {}
  for (const n of props.nodes) m[n.id] = n.name || n.id
  return m
})

function ensureNodeSelected() {
  if (!selectedNodeId.value && props.nodes.length) {
    selectedNodeId.value = props.nodes[0].id
  }
}

async function loadJobs() {
  try {
    const kind = props.mode === 'route' ? 'route_trace' : 'ip_unlock'
    const r = await props.request(`/api/v1/diag/jobs?kind=${kind}&limit=20`)
    jobs.value = (await r.json()) as DiagJob[]
  } catch (e) {
    pushToast(formatError(lang.value, e), 'error')
  }
}

async function runNodeRoute() {
  ensureNodeSelected()
  if (!selectedNodeId.value || !routeTarget.value.trim()) return
  busy.value = true
  try {
    await props.request(`/api/v1/nodes/${encodeURIComponent(selectedNodeId.value)}/diag/route-trace`, {
      method: 'POST',
      body: JSON.stringify({ target: routeTarget.value.trim() }),
    })
    pushToast(t('diagJobQueued'), 'success')
    await loadJobs()
  } catch (e) {
    pushToast(formatError(lang.value, e), 'error')
  } finally {
    busy.value = false
  }
}

async function runNodeUnlock() {
  ensureNodeSelected()
  if (!selectedNodeId.value) return
  busy.value = true
  try {
    await props.request(`/api/v1/nodes/${encodeURIComponent(selectedNodeId.value)}/diag/ip-unlock`, {
      method: 'POST',
    })
    pushToast(t('diagJobQueued'), 'success')
    await loadJobs()
  } catch (e) {
    pushToast(formatError(lang.value, e), 'error')
  } finally {
    busy.value = false
  }
}

async function runPanelLocalRoute() {
  if (!routeTarget.value.trim()) return
  busy.value = true
  try {
    const r = await props.request('/api/v1/tools/route-trace', {
      method: 'POST',
      body: JSON.stringify({ target: routeTarget.value.trim() }),
    })
    const d = (await r.json()) as { output?: string; error?: string }
    panelRouteOut.value = d.output || d.error || '—'
  } catch (e) {
    pushToast(formatError(lang.value, e), 'error')
  } finally {
    busy.value = false
  }
}

async function runPanelLocalIp() {
  busy.value = true
  try {
    const r = await props.request('/api/v1/tools/ip-quality', {
      method: 'POST',
      body: JSON.stringify({}),
    })
    panelIpOut.value = (await r.json()) as Record<string, unknown>
  } catch (e) {
    pushToast(formatError(lang.value, e), 'error')
  } finally {
    busy.value = false
  }
}

function unlockStatusText(st: string): string {
  if (st === 'unlocked') return t('diagUnlockUnlocked')
  if (st === 'originals_only') return t('diagUnlockOriginals')
  if (st === 'blocked') return t('diagUnlockBlocked')
  return t('diagUnlockUnknown')
}

onMounted(() => {
  ensureNodeSelected()
  void loadJobs()
})
</script>

<template>
  <!-- ROUTE TRACE MODE -->
  <template v-if="mode === 'route'">
    <section class="panel panel-body">
      <div class="panel-head" style="padding: 0 0 10px">
        <div>
          <div class="eyebrow">{{ t('navRouteTrace') }} · {{ t('diagNodeSourceBadge') }}</div>
          <h2>{{ t('routeTraceHeading') }}</h2>
        </div>
        <button type="button" class="mini" @click="loadJobs">{{ t('refresh') }}</button>
      </div>
      <div class="form-grid">
        <label>
          {{ t('diagSelectNode') }}
          <select v-model="selectedNodeId">
            <option v-for="n in nodes" :key="n.id" :value="n.id">{{ n.name || n.id }}</option>
          </select>
        </label>
        <label>
          {{ t('colTarget') }}
          <input v-model="routeTarget" placeholder="202.96.128.86" />
        </label>
      </div>
      <div class="policy-row" style="margin-top: 10px">
        <button type="button" class="add" :disabled="busy || !selectedNodeId" @click="runNodeRoute">
          {{ t('diagRunNodeRoute') }}
        </button>
        <button type="button" class="mini" :disabled="busy" @click="runPanelLocalRoute">
          {{ t('diagPanelLocalBadge') }}
        </button>
      </div>

      <div v-if="panelRouteOut" class="panel panel-body" style="margin-top: 12px">
        <div class="eyebrow">{{ t('diagPanelLocalBadge') }}</div>
        <pre style="overflow-x: auto; font-size: 11.5px; margin: 6px 0 0">{{ panelRouteOut }}</pre>
      </div>

      <div v-for="j in jobs" :key="j.id" class="panel panel-body" style="margin-top: 12px">
        <div class="appearance-toolbar">
          <div>
            <strong>{{ nodeNameMap[j.node_id] || j.node_id }}</strong>
            <small style="margin-left: 8px; color: var(--text-muted)">
              {{ t('diagNodeSourceBadge') }} · {{ j.target }} · {{ j.status }} · {{ new Date(j.created_at).toLocaleString() }}
            </small>
          </div>
          <span v-if="j.result?.route_type" class="kpi-rating ok">
            {{ `${t('diagRouteTypeLabel')}: ${j.result.route_type}` }}
          </span>
        </div>
        <p v-if="j.result?.route_evidence" class="hint" style="margin: 4px 0 8px">
          {{ `${t('diagRouteEvidenceLabel')}: ${j.result.route_evidence}` }}
        </p>
        <p v-if="j.result?.error" class="error">{{ j.result.error }}</p>
        <div v-if="j.result?.hops?.length" class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>{{ t('diagColHop') }}</th>
                <th>{{ t('colIpAddress') }}</th>
                <th>{{ t('colLatency') }}</th>
                <th>{{ t('diagColAsnOrg') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="h in j.result.hops" :key="h.hop">
                <td>{{ h.hop }}</td>
                <td><code>{{ h.ip }}</code></td>
                <td>{{ h.rtt_ms != null ? `${h.rtt_ms.toFixed(1)} ms` : '—' }}</td>
                <td class="wrap-cell">{{ [h.asn, h.org].filter(Boolean).join(' · ') || '—' }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </section>
  </template>

  <!-- IP UNLOCK MODE -->
  <template v-else>
    <section class="panel panel-body">
      <div class="panel-head" style="padding: 0 0 10px">
        <div>
          <div class="eyebrow">{{ t('navIpUnlock') }} · {{ t('diagNodeSourceBadge') }}</div>
          <h2>{{ t('ipQualityHeading') }}</h2>
        </div>
        <button type="button" class="mini" @click="loadJobs">{{ t('refresh') }}</button>
      </div>
      <div class="form-grid">
        <label>
          {{ t('diagSelectNode') }}
          <select v-model="selectedNodeId">
            <option v-for="n in nodes" :key="n.id" :value="n.id">{{ n.name || n.id }}</option>
          </select>
        </label>
      </div>
      <div class="policy-row" style="margin-top: 10px">
        <button type="button" class="add" :disabled="busy || !selectedNodeId" @click="runNodeUnlock">
          {{ t('diagRunNodeUnlock') }}
        </button>
        <button type="button" class="mini" :disabled="busy" @click="runPanelLocalIp">
          {{ t('diagPanelLocalBadge') }}
        </button>
      </div>

      <div v-if="panelIpOut" class="panel panel-body" style="margin-top: 12px">
        <div class="eyebrow">{{ t('diagPanelLocalBadge') }}</div>
        <pre style="overflow-x: auto; font-size: 11.5px; margin: 6px 0 0">{{ JSON.stringify(panelIpOut, null, 2) }}</pre>
      </div>

      <div v-for="j in jobs" :key="j.id" class="panel panel-body" style="margin-top: 12px">
        <div class="appearance-toolbar">
          <div>
            <strong>{{ nodeNameMap[j.node_id] || j.node_id }}</strong>
            <small style="margin-left: 8px; color: var(--text-muted)">
              {{ t('diagNodeSourceBadge') }} · {{ j.status }} · {{ new Date(j.created_at).toLocaleString() }}
            </small>
          </div>
          <span v-if="j.result?.egress_ip" class="kpi-rating ok">
            {{ `${t('diagEgressIpLabel')}: ${j.result.egress_ip}` }}
          </span>
        </div>
        <div v-if="j.result?.services?.length" class="unlock-grid">
          <div v-for="svc in j.result.services" :key="svc.service" class="unlock-pill" :class="svc.status">
            <strong>{{ svc.service }}</strong>
            <span>
              {{ unlockStatusText(svc.status) }}<template v-if="svc.region"> ({{ svc.region }})</template>
            </span>
          </div>
        </div>
      </div>
    </section>
  </template>
</template>
