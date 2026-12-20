<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { Lang } from '../i18n'

type PublicTraffic = {
  rx_bytes: number
  tx_bytes: number
  total_bytes: number
  quota_bytes: number | null
  reset_day: number | null
}

type SparkPoint = {
  ts: number
  cpu_percent: number
  mem_percent: number
  net_rx_bps: number
  net_tx_bps: number
}

type PublicNode = {
  id: string
  name: string
  group_name: string
  region: string
  status: string
  last_seen: string | null
  last_seen_seconds_ago: number | null
  cpu_percent: number | null
  mem_percent: number | null
  disk_percent: number | null
  mem_used_bytes: number | null
  mem_total_bytes: number | null
  disk_used_bytes: number | null
  disk_total_bytes: number | null
  load_avg: [number, number, number] | null
  uptime_seconds: number | null
  network_rx_bps: number | null
  network_tx_bps: number | null
  monthly_traffic: PublicTraffic | null
  expires_on: string | null
  days_until_expiry: number | null
  provider: string | null
  os_name: string | null
  arch: string | null
  sparkline: SparkPoint[]
}

type PublicCheck = {
  id: number
  name: string
  kind: string
  status: string
  latency_ms: number | null
  ssl_days_left: number | null
  uptime_percent: number
  history_bars: { ts: number; ok: boolean; latency_ms: number }[]
}

type PublicStatus = {
  enabled: boolean
  generated_at: string
  summary: {
    total_nodes: number
    online_nodes: number
    avg_cpu_percent: number | null
    avg_mem_percent: number | null
    total_monthly_traffic_bytes: number
    total_rx_bps: number
    total_tx_bps: number
  }
  nodes: PublicNode[]
  checks: PublicCheck[]
  incidents: {
    id: number
    title: string
    body: string
    severity: string
    status: string
    created_at: string
    resolved_at: string | null
  }[]
}

const props = defineProps<{
  lang: Lang
  theme: string
}>()

const emit = defineEmits<{
  (e: 'toggleLang'): void
  (e: 'toggleTheme'): void
}>()

const data = ref<PublicStatus | null>(null)
const error = ref('')
const loading = ref(true)

const isZh = computed(() => props.lang === 'zh')

const themeLabel = computed(() => {
  if (props.theme === 'glass') return isZh.value ? '毛玻璃' : 'Glass'
  if (props.theme === 'dark') return isZh.value ? '深色' : 'Dark'
  return isZh.value ? '浅色' : 'Light'
})

function regionFlag(region: string): string {
  const code = region.trim().slice(0, 2).toUpperCase()
  if (/^[A-Z]{2}$/.test(code)) {
    return String.fromCodePoint(0x1f1e6 + (code.charCodeAt(0) - 65), 0x1f1e6 + (code.charCodeAt(1) - 65))
  }
  return '🌐'
}

function fmtBytes(n: number | null | undefined): string {
  if (n == null || !Number.isFinite(n)) return '—'
  if (n === 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.min(Math.floor(Math.log(n) / Math.log(1024)), 4)
  return `${(n / 1024 ** i).toFixed(i ? 1 : 0)} ${units[i]}`
}

function fmtRate(bps: number | null | undefined): string {
  if (bps == null) return '—'
  return `${fmtBytes(bps)}/s`
}

function fmtUptime(sec: number | null | undefined): string {
  if (sec == null) return '—'
  const d = Math.floor(sec / 86400)
  const h = Math.floor((sec % 86400) / 3600)
  const m = Math.floor((sec % 3600) / 60)
  if (isZh.value) {
    if (d > 0) return `${d}天 ${h}小时`
    if (h > 0) return `${h}小时 ${m}分`
    return `${m}分钟`
  }
  if (d > 0) return `${d}d ${h}h`
  if (h > 0) return `${h}h ${m}m`
  return `${m}m`
}

function fmtAgo(sec: number | null | undefined): string {
  if (sec == null) return isZh.value ? '从未上报' : 'Never'
  if (sec < 10) return isZh.value ? '刚刚' : 'Just now'
  if (sec < 60) return isZh.value ? `${sec}秒前` : `${sec}s ago`
  if (sec < 3600) return isZh.value ? `${Math.floor(sec / 60)}分钟前` : `${Math.floor(sec / 60)}m ago`
  return isZh.value ? `${Math.floor(sec / 3600)}小时前` : `${Math.floor(sec / 3600)}h ago`
}

function statusClass(status: string): string {
  if (status === 'online' || status === 'up' || status === 'resolved') return 'is-online'
  if (status === 'suspected') return 'is-suspected'
  return 'is-offline'
}

function statusText(status: string): string {
  if (isZh.value) {
    if (status === 'online') return '在线'
    if (status === 'suspected') return '疑似离线'
    if (status === 'offline') return '离线'
    if (status === 'pending') return '待上报'
    if (status === 'up') return '正常'
    if (status === 'down') return '异常'
    if (status === 'resolved') return '已恢复'
    return status
  }
  return status.charAt(0).toUpperCase() + status.slice(1)
}

function barLevel(pct: number | null | undefined): string {
  if (pct == null) return ''
  if (pct >= 90) return 'danger'
  if (pct >= 75) return 'warn'
  return ''
}

function trafficPct(t: PublicTraffic | null): number | null {
  if (!t || !t.quota_bytes || t.quota_bytes <= 0) return null
  return Math.min(100, (t.total_bytes / t.quota_bytes) * 100)
}

function sparkPath(points: SparkPoint[], pick: (p: SparkPoint) => number): string {
  if (points.length < 2) return ''
  const w = 260
  const h = 42
  return points
    .map((p, i) => {
      const x = (i / (points.length - 1)) * w
      const v = Math.max(0, Math.min(100, pick(p)))
      const y = h - 3 - (v / 100) * (h - 6)
      return `${x.toFixed(1)},${y.toFixed(1)}`
    })
    .join(' ')
}

function sparkArea(points: SparkPoint[], pick: (p: SparkPoint) => number): string {
  const line = sparkPath(points, pick)
  if (!line) return ''
  return `0,42 ${line} 260,42`
}

function nodeSubline(n: PublicNode): string {
  const parts: string[] = []
  if (n.provider) parts.push(n.provider)
  if (n.os_name) parts.push(n.os_name)
  if (n.arch) parts.push(n.arch)
  if (n.group_name) parts.push(n.group_name)
  return parts.join(' · ')
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const r = await fetch('/api/v1/public/status')
    if (r.status === 404) {
      error.value = isZh.value ? '管理员未开启公开状态页。' : 'Public status page is disabled by the administrator.'
      return
    }
    if (!r.ok) throw new Error(`HTTP ${r.status}`)
    data.value = (await r.json()) as PublicStatus
  } catch (e) {
    error.value = e instanceof Error ? e.message : isZh.value ? '状态数据加载失败' : 'Unable to load status page'
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  void load()
  window.setInterval(() => {
    void load()
  }, 30_000)
})
</script>

<template>
  <main class="status-shell">
    <header class="status-topbar">
      <div class="status-brand">
        <div class="brand-mark">N</div>
        <div>
          <div class="status-brand-title">Nodvanta {{ isZh ? '实时状态' : 'Live Status' }}</div>
          <div class="status-brand-sub">
            {{ data ? (isZh ? `更新于 ${new Date(data.generated_at).toLocaleTimeString()}` : `Updated ${new Date(data.generated_at).toLocaleTimeString()}`) : 'STATUS' }}
          </div>
        </div>
      </div>

      <div class="status-controls">
        <button type="button" class="nav-pill" @click="emit('toggleTheme')">{{ themeLabel }}</button>
        <button type="button" class="nav-pill" @click="emit('toggleLang')">{{ isZh ? 'EN' : '中文' }}</button>
        <button type="button" class="refresh" @click="load">↻ {{ isZh ? '刷新' : 'Refresh' }}</button>
        <a class="nav-pill" href="/">{{ isZh ? '管理后台' : 'Admin' }}</a>
      </div>
    </header>

    <p v-if="error" class="notice">{{ error }}</p>
    <div v-else-if="loading && !data" class="empty">{{ isZh ? '正在加载节点状态…' : 'Loading status…' }}</div>

    <template v-else-if="data">
      <!-- Top Summary Strip -->
      <section class="status-summary">
        <article class="summary-tile">
          <div class="summary-tile-label">{{ isZh ? '在线节点' : 'Online Nodes' }}</div>
          <div class="summary-tile-value green">{{ data.summary.online_nodes }} / {{ data.summary.total_nodes }}</div>
          <div class="summary-tile-sub">
            {{ data.summary.online_nodes === data.summary.total_nodes && data.summary.total_nodes > 0
              ? (isZh ? '全部运行正常' : 'All systems operational')
              : (isZh ? `${data.summary.total_nodes - data.summary.online_nodes} 台离线或待上报` : `${data.summary.total_nodes - data.summary.online_nodes} offline/pending`) }}
          </div>
        </article>

        <article class="summary-tile">
          <div class="summary-tile-label">{{ isZh ? '平均 CPU' : 'Avg CPU' }}</div>
          <div class="summary-tile-value">
            {{ data.summary.avg_cpu_percent != null ? `${data.summary.avg_cpu_percent.toFixed(1)}%` : '—' }}
          </div>
          <div class="summary-tile-sub">{{ isZh ? '仅统计在线节点' : 'Online nodes average' }}</div>
        </article>

        <article class="summary-tile">
          <div class="summary-tile-label">{{ isZh ? '平均内存' : 'Avg Memory' }}</div>
          <div class="summary-tile-value">
            {{ data.summary.avg_mem_percent != null ? `${data.summary.avg_mem_percent.toFixed(1)}%` : '—' }}
          </div>
          <div class="summary-tile-sub">{{ isZh ? '仅统计在线节点' : 'Online nodes average' }}</div>
        </article>

        <article class="summary-tile">
          <div class="summary-tile-label">{{ isZh ? '本月总流量 / 实时速率' : 'Monthly Traffic / Rate' }}</div>
          <div class="summary-tile-value">{{ fmtBytes(data.summary.total_monthly_traffic_bytes) }}</div>
          <div class="summary-tile-sub">↓ {{ fmtRate(data.summary.total_rx_bps) }} · ↑ {{ fmtRate(data.summary.total_tx_bps) }}</div>
        </article>
      </section>

      <!-- Announcements / Incidents (only shown when non-empty) -->
      <section v-if="data.incidents.length" class="panel panel-body">
        <div class="eyebrow">{{ isZh ? '维护与故障公告' : 'ANNOUNCEMENTS' }}</div>
        <div v-for="inc in data.incidents" :key="inc.id" class="incident-card">
          <div class="incident-head">
            <strong>{{ inc.title }}</strong>
            <span class="status" :class="statusClass(inc.status)"><i></i>{{ statusText(inc.status) }}</span>
          </div>
          <p class="hint">{{ inc.body }}</p>
          <small class="hint">{{ new Date(inc.created_at).toLocaleString() }}</small>
        </div>
      </section>

      <!-- Public Node Cards Grid -->
      <div class="status-section-head">
        <h2>{{ isZh ? '服务器节点' : 'Server Nodes' }}</h2>
        <span>{{ data.nodes.length }} {{ isZh ? '台公开节点' : 'public nodes' }}</span>
      </div>

      <div v-if="!data.nodes.length" class="panel empty">
        <strong>{{ isZh ? '暂未公开任何节点' : 'No public nodes configured' }}</strong>
      </div>

      <section v-else class="node-card-grid">
        <article v-for="n in data.nodes" :key="n.id" class="node-card">
          <div class="node-card-head">
            <div class="node-card-title-wrap">
              <div class="region-badge" :title="n.region || 'Global'">
                <span>{{ regionFlag(n.region) }}</span>
                <span v-if="n.region" class="region-code">{{ n.region }}</span>
              </div>
              <div style="min-width: 0">
                <div class="node-card-title">{{ n.name }}</div>
                <div v-if="nodeSubline(n)" class="node-card-sub">{{ nodeSubline(n) }}</div>
              </div>
            </div>
            <div style="text-align: right; flex-shrink: 0">
              <span class="status" :class="statusClass(n.status)"><i></i>{{ statusText(n.status) }}</span>
              <div class="node-card-sub" style="margin-top: 4px">{{ fmtAgo(n.last_seen_seconds_ago) }}</div>
            </div>
          </div>

          <!-- CPU / Memory / Disk Progress Bars -->
          <div class="metric-bars">
            <div class="metric-bar-row">
              <div class="metric-bar-meta">
                <span class="metric-bar-label">CPU</span>
                <span class="metric-bar-val">{{ n.cpu_percent != null ? `${n.cpu_percent.toFixed(1)}%` : '—' }}</span>
              </div>
              <div class="bar-track">
                <div class="bar-fill" :class="barLevel(n.cpu_percent)" :style="{ width: `${Math.min(100, n.cpu_percent ?? 0)}%` }"></div>
              </div>
            </div>

            <div class="metric-bar-row">
              <div class="metric-bar-meta">
                <span class="metric-bar-label">{{ isZh ? '内存' : 'RAM' }}</span>
                <span class="metric-bar-val">
                  <template v-if="n.mem_total_bytes">
                    {{ fmtBytes(n.mem_used_bytes) }} / {{ fmtBytes(n.mem_total_bytes) }} ({{ (n.mem_percent ?? 0).toFixed(0) }}%)
                  </template>
                  <template v-else>—</template>
                </span>
              </div>
              <div class="bar-track">
                <div class="bar-fill" :class="barLevel(n.mem_percent)" :style="{ width: `${Math.min(100, n.mem_percent ?? 0)}%` }"></div>
              </div>
            </div>

            <div class="metric-bar-row">
              <div class="metric-bar-meta">
                <span class="metric-bar-label">{{ isZh ? '磁盘' : 'Disk' }}</span>
                <span class="metric-bar-val">
                  <template v-if="n.disk_total_bytes">
                    {{ fmtBytes(n.disk_used_bytes) }} / {{ fmtBytes(n.disk_total_bytes) }} ({{ (n.disk_percent ?? 0).toFixed(0) }}%)
                  </template>
                  <template v-else>—</template>
                </span>
              </div>
              <div class="bar-track">
                <div class="bar-fill" :class="barLevel(n.disk_percent)" :style="{ width: `${Math.min(100, n.disk_percent ?? 0)}%` }"></div>
              </div>
            </div>
          </div>

          <!-- Key Specs 2x2 -->
          <div class="node-specs">
            <div class="spec-box">
              <div class="spec-label">{{ isZh ? '系统负载' : 'Load Avg' }}</div>
              <div class="spec-val">{{ n.load_avg ? n.load_avg.map(v => v.toFixed(2)).join(' / ') : '—' }}</div>
            </div>
            <div class="spec-box">
              <div class="spec-label">{{ isZh ? '在线时长' : 'Uptime' }}</div>
              <div class="spec-val">{{ fmtUptime(n.uptime_seconds) }}</div>
            </div>
            <div class="spec-box">
              <div class="spec-label">{{ isZh ? '实时速率' : 'Network' }}</div>
              <div class="spec-val">↓{{ fmtRate(n.network_rx_bps) }} ↑{{ fmtRate(n.network_tx_bps) }}</div>
            </div>
            <div class="spec-box">
              <div class="spec-label">{{ isZh ? '到期倒计时' : 'Expiry' }}</div>
              <div
                class="spec-val"
                :class="n.days_until_expiry != null && n.days_until_expiry < 7 ? 'red' : ''"
              >
                <template v-if="n.days_until_expiry != null">
                  {{ n.days_until_expiry < 0
                    ? (isZh ? '已到期' : 'Expired')
                    : (isZh ? `剩余 ${n.days_until_expiry} 天` : `${n.days_until_expiry}d left`) }}
                </template>
                <template v-else>—</template>
              </div>
            </div>
          </div>

          <!-- Monthly Traffic Bar (only when traffic or quota data exists) -->
          <div v-if="n.monthly_traffic" class="traffic-box">
            <div class="metric-bar-meta">
              <span class="metric-bar-label">
                {{ isZh ? '本月流量' : 'Monthly Traffic' }}
                <template v-if="n.monthly_traffic.reset_day">
                  ({{ isZh ? `每月${n.monthly_traffic.reset_day}日重置` : `resets day ${n.monthly_traffic.reset_day}` }})
                </template>
              </span>
              <span class="metric-bar-val">
                {{ fmtBytes(n.monthly_traffic.total_bytes) }}
                <template v-if="n.monthly_traffic.quota_bytes">
                  / {{ fmtBytes(n.monthly_traffic.quota_bytes) }}
                </template>
              </span>
            </div>
            <div v-if="trafficPct(n.monthly_traffic) != null" class="bar-track">
              <div
                class="bar-fill"
                :class="barLevel(trafficPct(n.monthly_traffic))"
                :style="{ width: `${trafficPct(n.monthly_traffic) ?? 0}%` }"
              ></div>
            </div>
          </div>

          <!-- 1h Mini Trend Sparkline -->
          <div v-if="n.sparkline.length >= 2" class="sparkline-box">
            <div class="sparkline-head">
              <span>{{ isZh ? '近 1 小时趋势' : '1h Trend' }}</span>
              <div class="sparkline-legend">
                <span><i style="background: var(--accent)"></i>CPU</span>
                <span><i style="background: var(--accent-2)"></i>{{ isZh ? '内存' : 'RAM' }}</span>
              </div>
            </div>
            <svg viewBox="0 0 260 42" preserveAspectRatio="none" class="sparkline-svg">
              <polygon :points="sparkArea(n.sparkline, p => p.cpu_percent)" fill="var(--accent)" fill-opacity="0.14" />
              <polyline :points="sparkPath(n.sparkline, p => p.cpu_percent)" fill="none" stroke="var(--accent)" stroke-width="1.8" />
              <polyline :points="sparkPath(n.sparkline, p => p.mem_percent)" fill="none" stroke="var(--accent-2)" stroke-width="1.5" stroke-dasharray="3 2" />
            </svg>
          </div>
        </article>
      </section>

      <!-- Service Checks (COMPLETELY HIDDEN when empty!) -->
      <template v-if="data.checks.length">
        <div class="status-section-head">
          <h2>{{ isZh ? '服务可用性检测' : 'Service Availability' }}</h2>
          <span>{{ data.checks.length }} {{ isZh ? '项公开检测' : 'checks' }}</span>
        </div>

        <section class="check-card-grid">
          <article v-for="c in data.checks" :key="c.id" class="check-card">
            <div class="check-card-head">
              <div>
                <strong>{{ c.name }}</strong>
                <span class="region-code" style="margin-left: 8px">{{ c.kind.toUpperCase() }}</span>
              </div>
              <span class="status" :class="statusClass(c.status)"><i></i>{{ statusText(c.status) }}</span>
            </div>

            <div class="check-bars">
              <div
                v-for="(bar, idx) in c.history_bars"
                :key="idx"
                class="check-bar-seg"
                :class="bar.ok ? 'ok' : 'fail'"
                :title="`${new Date(bar.ts * 1000).toLocaleTimeString()} · ${bar.ok ? 'OK' : 'FAIL'} · ${bar.latency_ms}ms`"
              ></div>
              <div
                v-for="pad in Math.max(0, 24 - c.history_bars.length)"
                :key="`p-${pad}`"
                class="check-bar-seg"
              ></div>
            </div>

            <div class="check-card-foot">
              <span>{{ isZh ? '可用率' : 'Uptime' }} {{ c.uptime_percent.toFixed(2) }}%</span>
              <span>
                {{ c.latency_ms != null ? `${c.latency_ms} ms` : '—' }}
                <template v-if="c.ssl_days_left != null"> · SSL {{ c.ssl_days_left }}{{ isZh ? '天' : 'd' }}</template>
              </span>
            </div>
          </article>
        </section>
      </template>
    </template>
  </main>
</template>
