<script setup lang="ts">
import { onUnmounted, ref, watch } from 'vue'

const props = defineProps<{
  value: number | null | undefined
  decimals?: number
  suffix?: string
  prefix?: string
}>()

const shown = ref(typeof props.value === 'number' && Number.isFinite(props.value) ? props.value : 0)
let rafId: number | null = null

const reduced =
  typeof window !== 'undefined' &&
  window.matchMedia?.('(prefers-reduced-motion: reduce)').matches

watch(
  () => props.value,
  (next) => {
    if (rafId != null) {
      cancelAnimationFrame(rafId)
      rafId = null
    }
    if (typeof next !== 'number' || !Number.isFinite(next)) return
    if (reduced || Math.abs(next - shown.value) < 0.01) {
      shown.value = next
      return
    }
    const from = shown.value
    const delta = next - from
    const started = performance.now()
    const duration = 320
    const step = (now: number) => {
      const t = Math.min(1, (now - started) / duration)
      const eased = 1 - Math.pow(1 - t, 3)
      shown.value = from + delta * eased
      if (t < 1) rafId = requestAnimationFrame(step)
      else rafId = null
    }
    rafId = requestAnimationFrame(step)
  },
  { immediate: true },
)

onUnmounted(() => {
  if (rafId != null) cancelAnimationFrame(rafId)
})
</script>

<template>
  <span v-if="typeof value === 'number' && Number.isFinite(value)" class="num-tween">
    {{ `${prefix || ''}${shown.toFixed(decimals ?? 0)}${suffix || ''}` }}
  </span>
  <span v-else>—</span>
</template>
