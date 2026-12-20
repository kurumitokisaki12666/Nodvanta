<script setup lang="ts">
import { computed, ref } from 'vue'
import { translateStatus, useI18n } from '../i18n'

const { lang, t } = useI18n()
type NodeSummary = {
  id: string
  name: string
  region: string
  status: string
  cpu_percent: number | null
  mem_percent: number | null
  disk_percent: number | null
  days_until_expiry: number | null
}
const props = defineProps<{ nodes: NodeSummary[]; zh: boolean; warning: number }>()
// Representative city coordinates. Unknown regions are deliberately unplaced.
const cities: [RegExp, number, number][] = [
  [/东京|東京|tokyo|tyo|nrt/i, 139.69, 35.68],
  [/香港|hong\s*kong|hkg|\bhk\b/i, 114.17, 22.32],
  [/大阪|osaka|kix/i, 135.5, 34.69],
  [/新加坡|singapore|\bsg\b/i, 103.82, 1.35],
  [/首尔|seoul|icn/i, 126.98, 37.57],
  [/台北|taipei|台湾/i, 121.56, 25.03],
  [/洛杉矶|los angeles|lax/i, -118.24, 34.05],
  [/圣何塞|san jose|sjc/i, -121.89, 37.34],
  [/西雅图|seattle/i, -122.33, 47.61],
  [/纽约|new york|nyc/i, -74, 40.71],
  [/法兰克福|frankfurt/i, 8.68, 50.11],
  [/伦敦|london/i, -0.13, 51.51],
  [/阿姆斯特丹|amsterdam/i, 4.9, 52.37],
  [/巴黎|paris/i, 2.35, 48.86],
  [/上海|shanghai/i, 121.47, 31.23],
  [/北京|beijing/i, 116.4, 39.9],
  [/广州|guangzhou/i, 113.26, 23.13],
  [/悉尼|sydney/i, 151.21, -33.87],
  [/孟买|mumbai/i, 72.88, 19.08],
  [/圣保罗|são paulo/i, -46.63, -23.55],
]
const selected = ref('')
const pins = computed(() => {
  const groups = new Map<string, { x: number; y: number; nodes: NodeSummary[] }>()
  for (const node of props.nodes) {
    const city = cities.find(([pattern]) => pattern.test(node.region))
    if (!city) continue
    const [, lon, lat] = city
    const key = lon + ',' + lat
    const pin = groups.get(key) ?? { x: (lon + 180) / 3.6, y: (90 - lat) / 1.8, nodes: [] }
    pin.nodes.push(node)
    groups.set(key, pin)
  }
  return [...groups.values()]
})
const current = computed(() => props.nodes.find((n) => n.id === selected.value))
function level(n: NodeSummary) {
  if (n.status === 'offline') return 'down'
  return n.status !== 'online' ||
    (n.disk_percent ?? 0) >= props.warning ||
    (n.days_until_expiry ?? 99) < 7 ||
    (n.cpu_percent ?? 0) >= 90 ||
    (n.mem_percent ?? 0) >= 90
    ? 'attention'
    : 'up'
}
function cycle(nodes: NodeSummary[]) {
  selected.value = nodes[(nodes.findIndex((n) => n.id === selected.value) + 1) % nodes.length].id
}
</script>
<template>
  <section class="geography">
    <div class="atlas">
      <button
        v-for="pin in pins"
        :key="pin.nodes[0].id"
        :style="{ left: pin.x + '%', top: pin.y + '%' }"
        :aria-label="pin.nodes.map((n) => n.name).join(', ')"
        @click="cycle(pin.nodes)"
      >
        <span
          :class="
            pin.nodes.some((n) => level(n) === 'down')
              ? 'down'
              : pin.nodes.some((n) => level(n) === 'attention')
                ? 'attention'
                : 'up'
          "
          >{{ pin.nodes.length > 1 ? pin.nodes.length : '' }}</span
        >
      </button>
    </div>
    <div class="places">
      <button v-for="n in nodes" :key="n.id" :aria-pressed="selected === n.id" @click="selected = n.id">
        <i :class="level(n)"></i>{{ n.name }} · {{ n.region || '—' }}
        <small v-if="!pins.some((p) => p.nodes.includes(n))">{{ t('mapUnmapped') }}</small>
      </button>
    </div>
    <p v-if="current">
      {{
        t('mapSelectedSummary', {
          name: current.name,
          status: translateStatus(lang, current.status),
          cpu: current.cpu_percent?.toFixed(1) ?? '—',
          ram: current.mem_percent?.toFixed(1) ?? '—',
          disk: current.disk_percent?.toFixed(1) ?? '—',
        })
      }}
    </p>
  </section>
</template>
<style scoped>
.atlas {
  position: relative;
  aspect-ratio: 2;
  width: min(100%, 1060px);
  margin: auto;
  background: url('/land.svg') center/contain no-repeat;
}
button {
  background: none;
  border: 0;
  cursor: pointer;
  min-height: 44px;
}
.atlas button {
  position: absolute;
  transform: translate(-50%, -50%);
  width: 44px;
  display: grid;
  place-items: center;
}
.atlas span,
.places i {
  display: inline-block;
  border-radius: 50%;
  width: 11px;
  height: 11px;
  outline: 2px solid var(--bg-base);
}
.atlas span:not(:empty) {
  width: 21px;
  height: 21px;
  color: #101418;
  font: 600 13px/21px var(--font-mono);
}
.up {
  background: #42c580;
}
.down {
  background: #fb6464;
}
.attention {
  background: #edb642;
}
.places {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.places i {
  margin-right: 8px;
}
.places button[aria-pressed='true'] {
  text-decoration: underline;
  text-underline-offset: 5px;
}
</style>
