<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from '../i18n'
import {
  buildSvgAreaPath,
  buildSvgPath,
  downsampleSeries,
  legendValue,
  type ChartSeries,
} from '../chartData'

export type { ChartSeries }

const { t } = useI18n()

const props = defineProps<{
  title: string
  timestamps: number[]
  series: ChartSeries[]
  fixedMax?: number
  maxCap?: number
  formatValue: (v: number) => string
}>()

const wrapRef = ref<HTMLElement | null>(null)
const containerW = ref(480)
const hoverIndex = ref<number | null>(null)

const H = 140
const PAD_L = 46
const PAD_R = 12
const PAD_T = 12
const PAD_B = 22

let ro: ResizeObserver | null = null

function updateWidth() {
  const w = wrapRef.value?.clientWidth ?? 0
  if (w >= 160) {
    containerW.value = Math.round(w)
  }
}

onMounted(() => {
  updateWidth()
  if (typeof ResizeObserver !== 'undefined' && wrapRef.value) {
    ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const w = Math.round(entry.contentRect.width)
        if (w >= 160 && Math.abs(w - containerW.value) >= 2) {
          containerW.value = w
        }
      }
    })
    ro.observe(wrapRef.value)
  }
  window.addEventListener('resize', updateWidth)
})

onBeforeUnmount(() => {
  ro?.disconnect()
  ro = null
  window.removeEventListener('resize', updateWidth)
})

const svgW = computed(() => Math.max(220, containerW.value))
const plotW = computed(() => Math.max(80, svgW.value - PAD_L - PAD_R))

const resolvedSeries = computed(() =>
  props.series.map((s, idx) => ({
    ...s,
    color: idx === 0 && s.color.includes('--accent') ? 'var(--chart-line, var(--accent))' : s.color,
  })),
)

const sampled = computed(() => {
  const maxPoints = Math.max(48, Math.floor(plotW.value / 2))
  return downsampleSeries(props.timestamps, resolvedSeries.value, maxPoints)
})

const plotTs = computed(() => sampled.value.timestamps)
const plotSeries = computed(() => sampled.value.series)

const maxVal = computed(() => {
  if (props.fixedMax !== undefined) return props.fixedMax
  let max = 0
  for (const s of plotSeries.value) {
    for (const v of s.values) {
      if (v != null && Number.isFinite(v) && v > max) max = v
    }
  }
  if (max <= 0) return props.maxCap != null ? 10 : 100
  const scaled = max * 1.2
  if (props.maxCap !== undefined) {
    return Math.min(props.maxCap, Math.max(1, scaled))
  }
  return scaled
})

function xAt(i: number): number {
  const n = plotTs.value.length
  if (n <= 1) return PAD_L
  return PAD_L + (i / (n - 1)) * plotW.value
}

function yAt(v: number): number {
  const clamped = Math.max(0, Math.min(v, maxVal.value))
  const ratio = maxVal.value > 0 ? clamped / maxVal.value : 0
  return H - PAD_B - ratio * (H - PAD_T - PAD_B)
}

const renderedSeries = computed(() =>
  plotSeries.value.map((s) => {
    const geom = buildSvgPath(s.values, xAt, yAt)
    const area =
      plotSeries.value.length === 1
        ? buildSvgAreaPath(s.values, xAt, yAt, H - PAD_B)
        : ''
    return {
      label: s.label,
      color: s.color,
      path: geom.path,
      dots: geom.dots,
      area,
    }
  }),
)

const multiDaySpan = computed(() => {
  const ts = plotTs.value
  if (ts.length < 2) return false
  return ts[ts.length - 1] - ts[0] > 36 * 3600
})

function fmtTs(ts: number): string {
  const d = new Date(ts * 1000)
  if (multiDaySpan.value) {
    const mm = String(d.getMonth() + 1).padStart(2, '0')
    const dd = String(d.getDate()).padStart(2, '0')
    const hh = String(d.getHours()).padStart(2, '0')
    const mi = String(d.getMinutes()).padStart(2, '0')
    return `${mm}-${dd} ${hh}:${mi}`
  }
  return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
}

const xTicks = computed(() => {
  const ts = plotTs.value
  const n = ts.length
  if (n === 0) return []
  if (n === 1) return [{ idx: 0, x: PAD_L, anchor: 'start' as const, label: fmtTs(ts[0]) }]
  const count = svgW.value >= 520 ? 5 : svgW.value >= 340 ? 4 : 3
  const indices: number[] = []
  for (let k = 0; k < count; k++) {
    const idx = Math.round((k / (count - 1)) * (n - 1))
    if (!indices.includes(idx)) indices.push(idx)
  }
  return indices.map((idx, pos) => ({
    idx,
    x: xAt(idx),
    anchor: (pos === 0 ? 'start' : pos === indices.length - 1 ? 'end' : 'middle') as
      | 'start'
      | 'middle'
      | 'end',
    label: fmtTs(ts[idx]),
  }))
})

const latestSummary = computed(() =>
  plotSeries.value.map((s) => {
    const val = legendValue(s.values, hoverIndex.value)
    return {
      label: s.label,
      color: s.color,
      text: val == null ? '—' : props.formatValue(val),
    }
  }),
)

function onMouseMove(ev: MouseEvent) {
  const n = plotTs.value.length
  if (!n) return
  const svg = ev.currentTarget as SVGSVGElement
  const rect = svg.getBoundingClientRect()
  if (rect.width <= 0) return
  const relX = ((ev.clientX - rect.left) / rect.width) * svgW.value
  const norm = Math.max(0, Math.min(1, (relX - PAD_L) / plotW.value))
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
    <div ref="wrapRef" class="chart-canvas-wrap">
      <div v-if="!plotTs.length" class="chart-empty">{{ t('chartEmpty') }}</div>
      <svg
        v-else
        :viewBox="`0 0 ${svgW} ${H}`"
        preserveAspectRatio="none"
        class="chart-svg"
        @mousemove="onMouseMove"
        @mouseleave="hoverIndex = null"
      >
        <g class="chart-grid">
          <line :x1="PAD_L" :x2="svgW - PAD_R" :y1="PAD_T" :y2="PAD_T" />
          <line :x1="PAD_L" :x2="svgW - PAD_R" :y1="(PAD_T + H - PAD_B) / 2" :y2="(PAD_T + H - PAD_B) / 2" />
          <line :x1="PAD_L" :x2="svgW - PAD_R" :y1="H - PAD_B" :y2="H - PAD_B" />
        </g>
        <text :x="4" :y="PAD_T + 4" class="chart-axis">{{ formatValue(maxVal) }}</text>
        <text :x="4" :y="H - PAD_B" class="chart-axis">0</text>
        <text
          v-for="tk in xTicks"
          :key="tk.idx"
          :x="tk.x"
          :y="H - 5"
          :text-anchor="tk.anchor"
          class="chart-axis"
        >
          {{ tk.label }}
        </text>

        <template v-for="s in renderedSeries" :key="s.label">
          <path v-if="s.area" :d="s.area" :fill="s.color" fill-opacity="0.12" />
          <path v-if="s.path" :d="s.path" fill="none" :stroke="s.color" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round" />
          <circle
            v-for="(pt, pi) in s.dots"
            :key="pi"
            :cx="pt.x"
            :cy="pt.y"
            r="2.2"
            :fill="s.color"
          />
        </template>

        <line
          v-if="hoverIndex !== null && hoverIndex < plotTs.length"
          :x1="xAt(hoverIndex)"
          :x2="xAt(hoverIndex)"
          :y1="PAD_T"
          :y2="H - PAD_B"
          stroke="#8290a4"
          stroke-dasharray="3 3"
          stroke-width="1"
        />
      </svg>
    </div>
  </article>
</template>
