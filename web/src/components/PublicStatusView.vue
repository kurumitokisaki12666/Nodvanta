<script setup lang="ts">
import { onMounted, ref } from 'vue'

type PublicStatus = {
  enabled: boolean
  generated_at: string
  nodes: {
    id: string
    name: string
    group_name: string
    region: string
    status: string
    last_seen: string | null
    cpu_percent: number | null
    mem_percent: number | null
    disk_percent: number | null
  }[]
  checks: {
    id: number
    name: string
    kind: string
    status: string
    latency_ms: number | null
    ssl_days_left: number | null
    uptime_percent: number
  }[]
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

const data = ref<PublicStatus | null>(null)
const error = ref('')
const loading = ref(true)

async function load() {
  loading.value = true
  error.value = ''
  try {
    const r = await fetch('/api/v1/public/status')
    if (r.status === 404) {
      error.value = 'Public status page is disabled by the administrator.'
      return
    }
    if (!r.ok) throw new Error(`HTTP ${r.status}`)
    data.value = (await r.json()) as PublicStatus
  } catch (e) {
    error.value = e instanceof Error ? e.message : 'Unable to load status page'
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
  <main class="content" style="padding-bottom: 48px">
    <header class="topbar">
      <div class="wordmark">NODVANTA <span>PUBLIC STATUS</span></div>
      <div class="top-nav">
        <button class="refresh" @click="load">↻ Refresh</button>
        <a class="nav-pill" href="/">Admin Panel</a>
      </div>
    </header>

    <div class="page-head">
      <div>
        <div class="eyebrow">SERVICE HEALTH <span>·</span> PUBLIC</div>
        <h1>System <em>status.</em></h1>
        <p v-if="data">Last updated {{ new Date(data.generated_at).toLocaleString() }}</p>
      </div>
    </div>

    <p v-if="error" class="notice">{{ error }}</p>
    <div v-else-if="loading && !data" class="empty">Loading status…</div>

    <template v-else-if="data">
      <section v-if="data.incidents.length" class="panel panel-body">
        <div class="eyebrow">ANNOUNCEMENTS &amp; INCIDENTS</div>
        <h2>Notices</h2>
        <div v-for="inc in data.incidents" :key="inc.id" class="incident-card">
          <div class="incident-head">
            <strong>{{ inc.title }}</strong>
            <span class="status" :class="inc.status === 'resolved' ? 'is-online' : 'is-offline'">
              <i></i>{{ inc.status }}
            </span>
          </div>
          <p class="hint">{{ inc.body }}</p>
          <small class="hint">{{ new Date(inc.created_at).toLocaleString() }}</small>
        </div>
      </section>

      <section class="panel">
        <div class="panel-head">
          <div>
            <div class="eyebrow">PUBLIC NODES</div>
            <h2>Infrastructure <span>{{ data.nodes.length }}</span></h2>
          </div>
        </div>
        <div v-if="!data.nodes.length" class="empty"><strong>No public nodes configured.</strong></div>
        <div v-else class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>NODE</th>
                <th>REGION</th>
                <th>STATUS</th>
                <th>CPU</th>
                <th>MEMORY</th>
                <th>DISK</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="n in data.nodes" :key="n.id">
                <td>{{ n.name }}</td>
                <td>{{ n.region || '—' }}</td>
                <td>
                  <span class="status" :class="n.status === 'online' ? 'is-online' : 'is-offline'">
                    <i></i>{{ n.status }}
                  </span>
                </td>
                <td>{{ n.cpu_percent != null ? `${n.cpu_percent.toFixed(1)}%` : '—' }}</td>
                <td>{{ n.mem_percent != null ? `${n.mem_percent.toFixed(1)}%` : '—' }}</td>
                <td>{{ n.disk_percent != null ? `${n.disk_percent.toFixed(1)}%` : '—' }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>

      <section class="panel">
        <div class="panel-head">
          <div>
            <div class="eyebrow">PUBLIC SERVICES</div>
            <h2>Service Checks <span>{{ data.checks.length }}</span></h2>
          </div>
        </div>
        <div v-if="!data.checks.length" class="empty"><strong>No public service checks configured.</strong></div>
        <div v-else class="table-wrap">
          <table>
            <thead>
              <tr>
                <th>SERVICE</th>
                <th>TYPE</th>
                <th>STATUS</th>
                <th>UPTIME</th>
                <th>LATENCY</th>
                <th>SSL DAYS</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="c in data.checks" :key="c.id">
                <td>{{ c.name }}</td>
                <td><code>{{ c.kind }}</code></td>
                <td>
                  <span class="status" :class="c.status === 'up' ? 'is-online' : 'is-offline'">
                    <i></i>{{ c.status }}
                  </span>
                </td>
                <td>{{ c.uptime_percent.toFixed(2) }}%</td>
                <td>{{ c.latency_ms != null ? `${c.latency_ms} ms` : '—' }}</td>
                <td>{{ c.ssl_days_left != null ? `${c.ssl_days_left} d` : '—' }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </template>
  </main>
</template>
