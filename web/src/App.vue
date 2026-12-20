<script setup lang="ts">
import { onMounted, ref } from 'vue'

type Node = { id: string; last_seen: string; telemetry: { hostname: string; os_name: string; cpu_percent: number; memory_total_bytes: number; memory_used_bytes: number; disk_total_bytes: number; disk_used_bytes: number; network_rx_bytes: number; network_tx_bytes: number; uptime_seconds: number } }
const nodes = ref<Node[]>([])
const loading = ref(true)
const error = ref('')
const now = ref(Date.now())
const bytes = (value: number) => { if (!value) return '0 B'; const units = ['B', 'KB', 'MB', 'GB', 'TB']; const i = Math.min(Math.floor(Math.log(value) / Math.log(1024)), units.length - 1); return `${(value / 1024 ** i).toFixed(i ? 1 : 0)} ${units[i]}` }
const ago = (iso: string) => { const s = Math.max(0, Math.floor((now.value - Date.parse(iso)) / 1000)); return s < 60 ? `${s}s ago` : `${Math.floor(s / 60)}m ago` }
const online = (node: Node) => now.value - Date.parse(node.last_seen) < 90_000
async function refresh() { try { const response = await fetch('/api/v1/nodes'); if (!response.ok) throw new Error(`API ${response.status}`); nodes.value = await response.json(); error.value = '' } catch (e) { error.value = e instanceof Error ? e.message : 'API unavailable' } finally { loading.value = false } }
onMounted(() => { void refresh(); window.setInterval(() => { now.value = Date.now() }, 1000); window.setInterval(() => { void refresh() }, 15_000) })
</script>

<template>
  <main class="shell">
    <aside class="rail"><div class="brand-mark">N</div><div class="rail-icons"><button class="active" aria-label="Overview">▦</button><button aria-label="Nodes">◉</button><button aria-label="Checks">⌁</button></div><div class="rail-bottom">?</div></aside>
    <section class="content">
      <header class="topbar"><div class="wordmark">NODVANTA <span>INFRASTRUCTURE</span></div><div class="profile"><i></i> PERSONAL WORKSPACE <b>JD</b></div></header>
      <div class="page-head"><div><div class="eyebrow">SYSTEM OVERVIEW <span>·</span> LIVE</div><h1>Your infrastructure, <em>in focus.</em></h1><p>A quiet view of everything that keeps your stack alive.</p></div><button class="refresh" @click="refresh">↻ &nbsp; Refresh</button></div>
      <div class="stats"><article class="stat-card"><span>REGISTERED NODES</span><strong>{{ nodes.length.toString().padStart(2, '0') }}</strong><small>Across all regions</small><div class="stat-icon">◉</div></article><article class="stat-card"><span>CURRENTLY ONLINE</span><strong class="green">{{ nodes.filter(online).length.toString().padStart(2, '0') }}</strong><small><i class="pulse"></i> Reporting normally</small><div class="stat-icon">⌁</div></article><article class="stat-card"><span>ACTIVE ALERTS</span><strong>00</strong><small>All systems nominal</small><div class="stat-icon">⌑</div></article><article class="stat-card"><span>AVG. CPU LOAD</span><strong>{{ nodes.length ? (nodes.reduce((sum, n) => sum + n.telemetry.cpu_percent, 0) / nodes.length).toFixed(1) : '—' }}<small class="unit">%</small></strong><small>Across reporting nodes</small><div class="stat-icon">⌇</div></article></div>
      <section class="panel"><div class="panel-head"><div><div class="eyebrow">YOUR FLEET</div><h2>Nodes <span>{{ nodes.length }}</span></h2></div><button class="add" title="Agent enrollment is not available yet">＋ Add node</button></div>
        <div v-if="error" class="notice">API not connected · {{ error }} <span>Start the Nodvanta API to load live nodes.</span></div>
        <div v-else-if="loading" class="empty">Loading node telemetry…</div>
        <div v-else-if="!nodes.length" class="empty"><div class="empty-orbit">◉</div><strong>Your fleet is ready for its first node.</strong><span>Start the API and enroll an agent to see live telemetry here.</span></div>
        <div v-else class="table-wrap"><table><thead><tr><th>NODE</th><th>STATUS</th><th>CPU</th><th>MEMORY</th><th>STORAGE</th><th>UPTIME</th><th>LAST SEEN</th></tr></thead><tbody><tr v-for="node in nodes" :key="node.id"><td><b class="node-avatar">{{ node.telemetry.hostname.slice(0, 1).toUpperCase() }}</b><span class="node-name">{{ node.telemetry.hostname }}<small>{{ node.telemetry.os_name }} · {{ node.id }}</small></span></td><td><span class="status" :class="online(node) ? 'is-online' : 'is-offline'"><i></i>{{ online(node) ? 'Online' : 'Offline' }}</span></td><td>{{ node.telemetry.cpu_percent.toFixed(1) }}%</td><td>{{ bytes(node.telemetry.memory_used_bytes) }} <small>/ {{ bytes(node.telemetry.memory_total_bytes) }}</small></td><td>{{ bytes(node.telemetry.disk_used_bytes) }} <small>/ {{ bytes(node.telemetry.disk_total_bytes) }}</small></td><td>{{ Math.floor(node.telemetry.uptime_seconds / 86400) }}d {{ Math.floor(node.telemetry.uptime_seconds % 86400 / 3600) }}h</td><td>{{ ago(node.last_seen) }}</td></tr></tbody></table></div>
        <footer v-if="nodes.length" class="table-foot">Showing {{ nodes.length }} nodes <span>Updates every 15 seconds · timestamps UTC</span></footer>
      </section>
      <footer class="footer"><span>© 2026 NODVANTA</span><span>BUILT FOR CLARITY <i>·</i> RUNS CLOSE TO HOME</span><span>API <b :class="error ? 'red' : 'green'">{{ error ? 'DISCONNECTED' : 'READY' }}</b></span></footer>
    </section>
  </main>
</template>
