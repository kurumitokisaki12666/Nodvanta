<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from '../i18n'

const { t } = useI18n()

export type ChartSeries = {
  label: string
  color: string
  values: (number|null)[]
}

const props = defineProps<{
  title: string
  timestamps: number[]
  series: ChartSeries[]
  fixedMax?: number
  formatValue: (v: number) => string
}>()

const hoverIndex = ref<number | null>(null)
const W = 560
const H = 150
const PAD_L = 42
const PAD_R = 10
const PAD_T = 12
const PAD_B = 22

const maxVal = computed(() => {
  if (props.fixedMax !== undefined) return props.fixedMax
  let max = 0
  for (const s of props.series) {
    for (const v of s.values) {
      if (v != null && v > max) max = v
    }
  }
  return max > 0 ? max * 1.15 : 100
})

function xAt(i: number): number {
  const n = props.timestamps.length
  if (n <= 1) return PAD_L
  return PAD_L + (i / (n - 1)) * (W - PAD_L - PAD_R)
}

function yAt(v: number): number {
  const clamped = Math.max(0, Math.min(v, maxVal.value))
  const ratio = maxVal.value > 0 ? clamped / maxVal.value : 0
  return H - PAD_B - ratio * (H - PAD_T - PAD_B)
}

function linePath(values: (number|null)[]): string {
  return values.map((v,i) => {
    if (v == null) return ''
    const command = values[i-1] == null ? 'M' : 'L'
    return command + xAt(i).toFixed(1) + ',' + yAt(v).toFixed(1)
  }).join(' ')
}

function areaPath(values: (number|null)[]) {
  if (!values.length || values.includes(null)) return ''
  const bottom = H - PAD_B
  return linePath(values) + ' L' + xAt(values.length-1) + ',' + bottom + ' L' + PAD_L + ',' + bottom + ' Z'
}

function fmtTs(ts: number): string {
  const d = new Date(ts * 1000)
  return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
}

const resolvedSeries = computed(() =>
  props.series.map((s, idx) => ({
    ...s,
    color: idx === 0 && s.color.includes('--accent') ? 'var(--chart-line, var(--accent))' : s.color,
  })),
)

const latestSummary = computed(() =>
  resolvedSeries.value.map(s => {
    const idx = hoverIndex.value ?? s.values.length - 1
    const val = idx >= 0 && idx < s.values.length ? s.values[idx] : 0
    return { label: s.label, color: s.color, text: val == null ? '—' : props.formatValue(val) }
  }),
)

function onMouseMove(ev: MouseEvent) {
  const n = props.timestamps.length
  if (!n) return
  const svg = ev.currentTarget as SVGSVGElement
  const rect = svg.getBoundingClientRect()
  const relX = ((ev.clientX - rect.left) / rect.width) * W
  const norm = Math.max(0, Math.min(1, (relX - PAD_L) / (W - PAD_L - PAD_R)))
  hoverIndex.value = Math.round(norm * (n - 1))
}
</script>

<template>
  <article class="chart-card">
    <div class="chart-head">
      <strong>{{ title }}</strong>
      <div class="chart-legend">
        <span v-for="item in latestSummary" :key="item.label">
          <i :style="{ background: item.color }"></i>{{ item.label }}: <b>{{ item.text }}</b>
        </span>
      </div>
    </div>
    <div v-if="!timestamps.length" class="chart-empty">{{ t('chartEmpty') }}</div>
    <svg
      v-else
      :viewBox="`0 0 ${W} ${H}`"
      class="chart-svg"
      @mousemove="onMouseMove"
      @mouseleave="hoverIndex = null"
    >
      <g class="chart-grid">
        <line :x1="PAD_L" :x2="W - PAD_R" :y1="PAD_T" :y2="PAD_T" />
        <line :x1="PAD_L" :x2="W - PAD_R" :y1="(PAD_T + H - PAD_B) / 2" :y2="(PAD_T + H - PAD_B) / 2" />
        <line :x1="PAD_L" :x2="W - PAD_R" :y1="H - PAD_B" :y2="H - PAD_B" />
      </g>
      <text :x="4" :y="PAD_T + 4" class="chart-axis">{{ formatValue(maxVal) }}</text>
      <text :x="4" :y="H - PAD_B" class="chart-axis">0</text>
      <text :x="PAD_L" :y="H - 5" class="chart-axis">{{ fmtTs(timestamps[0]) }}</text>
      <text :x="W - PAD_R" :y="H - 5" text-anchor="end" class="chart-axis">{{ fmtTs(timestamps[timestamps.length - 1]) }}</text>

      <template v-for="s in resolvedSeries" :key="s.label">
        <path :d="areaPath(s.values)" :fill="s.color" fill-opacity="0.12" />
        <path :d="linePath(s.values)" fill="none" :stroke="s.color" stroke-width="1.8" />
      </template>

      <line
        v-if="hoverIndex !== null && hoverIndex < timestamps.length"
        :x1="xAt(hoverIndex)"
        :x2="xAt(hoverIndex)"
        :y1="PAD_T"
        :y2="H - PAD_B"
        stroke="#8290a4"
        stroke-dasharray="3 3"
        stroke-width="1"
      />
    </svg>
  </article>
</template>
