<script setup lang="ts">
import { ref, onMounted, onUnmounted } from 'vue'
import { useI18n } from '../i18n'

const props = defineProps<{ id: number; request: (path: string, init?: RequestInit) => Promise<Response> }>()
const { t } = useI18n()
const path = '/api/v1/checks/' + props.id + '/locations'
type Point = {
  node_id: string
  checked: number | null
  ok: boolean | null
  latency: number | null
  stale: boolean
}
const points = ref<Point[]>([])
const nodes = ref<{ id: string; metadata: { name: string } }[]>([])
const selected = ref<string[]>([])
const error = ref('')
let timer: number

async function refresh(init = false) {
  try {
    points.value = await (await props.request(path)).json()
    if (init) selected.value = points.value.map((p) => p.node_id)
    error.value = ''
  } catch {
    error.value = t('locationsLoadFailed')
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
    error.value = t('locationsSaveFailed')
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
    {{ p.stale ? t('stale') : p.checked ? `${p.ok ? t('up') : t('failed')} ${p.latency} ms` : t('pending') }}
  </div>
  <details @toggle="open">
    <summary>{{ t('locationsSummary', { n: points.length }) }}</summary>
    <label v-for="n in nodes" :key="n.id">
      <input type="checkbox" v-model="selected" :value="n.id" />{{ n.metadata.name }} ({{ n.id }})
    </label>
    <button type="button" @click="save">{{ t('locationsSaveBtn') }}</button>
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
