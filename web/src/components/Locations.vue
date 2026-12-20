<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
const props = defineProps<{ id: number; request: (path: string, init?: RequestInit) => Promise<Response> }>()
const path = '/api/v1/checks/' + props.id + '/locations'
type Point = {
  node_id: string
  checked: number | null
  ok: boolean | null
  latency: number | null
  stale: boolean
}
const points = ref<Point[]>([]),
  nodes = ref<{ id: string; metadata: { name: string } }[]>([]),
  selected = ref<string[]>([]),
  error = ref('')
let timer: number
async function refresh(init = false) {
  try {
    points.value = await (await props.request(path)).json()
    if (init) selected.value = points.value.map((p) => p.node_id)
    error.value = ''
  } catch {
    error.value = '读取失败'
  }
}
onMounted(async () => {
  await refresh(true)
  timer = window.setInterval(() => refresh(), 15000)
})
onUnmounted(() => clearInterval(timer))
async function open(e: Event) {
  if ((e.target as HTMLDetailsElement).open) nodes.value = await (await props.request('/api/v1/nodes')).json()
}
async function save() {
  try {
    await props.request(path, { method: 'PUT', body: JSON.stringify(selected.value) })
    await refresh(true)
  } catch {
    error.value = '保存失败'
  }
}
</script>
<template>
  <div
    v-for="p in points"
    :key="p.node_id"
    :style="{ color: !p.stale && p.ok === false ? 'var(--danger)' : undefined }"
  >
    {{ p.node_id }} ·
    {{ p.stale ? '过期' : p.checked ? (p.ok ? '正常' : '失败') + ' ' + p.latency + ' ms' : '待上报' }}
  </div>
  <details @toggle="open">
    <summary>检测点 ({{ points.length }})</summary>
    <label v-for="n in nodes" :key="n.id"
      ><input type="checkbox" v-model="selected" :value="n.id" />{{ n.metadata.name }} ({{ n.id }})</label
    >
    <button type="button" @click="save">保存检测点</button>
  </details>
  {{ error }}
</template>
<style scoped>
label {
  display: block;
}
summary {
  cursor: pointer;
}
</style>
