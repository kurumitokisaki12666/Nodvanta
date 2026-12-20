<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from '../i18n'
import {
  computeValuation,
  currencySymbol,
  fmtMoney,
  formatCurrencyMap,
  normalizeCycle,
  type BillingCycle,
} from '../valuation'

type LedgerNode = {
  id: string
  status?: string
  metadata: {
    name: string
    price_amount: number | null
    currency: string
    billing_cycle: string
    expires_on: string | null
    traffic_quota_bytes: number | null
    traffic_reset_day: number | null
  }
  telemetry: null | {
    cpu_percent: number
    load_avg?: [number, number, number] | null
    sanwang?: {
      ct?: { loss_percent: number } | null
      cu?: { loss_percent: number } | null
      cm?: { loss_percent: number } | null
    } | null
  }
  monthly_traffic?: null | {
    total_bytes: number
    calibrated_total_bytes?: number
  }
}

const props = defineProps<{
  nodes: LedgerNode[]
}>()

const { t } = useI18n()

function fmtBytes(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  const i = Math.min(Math.floor(Math.log(n) / Math.log(1024)), 4)
  return `${(n / 1024 ** i).toFixed(i ? 1 : 0)} ${units[i]}`
}

const valuations = computed(() =>
  props.nodes.map((node) => ({
    node,
    val: computeValuation(
      node.metadata.price_amount,
      node.metadata.currency,
      node.metadata.billing_cycle,
      node.metadata.expires_on,
    ),
  })),
)

const totals = computed(() => {
  const purchase = new Map<string, number>()
  const remaining = new Map<string, number>()
  const monthly = new Map<string, number>()
  let unpriced = 0
  for (const { val } of valuations.value) {
    if (!val) {
      unpriced += 1
      continue
    }
    purchase.set(val.currency, (purchase.get(val.currency) ?? 0) + val.price)
    if (val.remainingValue != null) {
      remaining.set(val.currency, (remaining.get(val.currency) ?? 0) + val.remainingValue)
    }
    if (val.monthlyCost > 0) {
      monthly.set(val.currency, (monthly.get(val.currency) ?? 0) + val.monthlyCost)
    }
  }
  return { purchase, remaining, monthly, unpriced }
})

// Manual offline exchange rates (user-supplied only)
const targetCurrency = ref(localStorage.getItem('nodvanta_fx_target') || 'CNY')
const fxRates = ref<Record<string, number>>(
  (() => {
    try {
      return JSON.parse(localStorage.getItem('nodvanta_fx_rates') || '{"USD":7.25,"EUR":7.85,"HKD":0.93,"CNY":1}')
    } catch {
      return { USD: 7.25, EUR: 7.85, HKD: 0.93, CNY: 1 }
    }
  })(),
)

const activeCurrencies = computed(() => {
  const set = new Set<string>(['CNY', 'USD'])
  for (const { val } of valuations.value) if (val) set.add(val.currency)
  return Array.from(set).sort()
})

watch(
  [targetCurrency, fxRates],
  () => {
    localStorage.setItem('nodvanta_fx_target', targetCurrency.value)
    localStorage.setItem('nodvanta_fx_rates', JSON.stringify(fxRates.value))
  },
  { deep: true },
)

function convertMap(map: Map<string, number>): number {
  let sum = 0
  const targetRate = fxRates.value[targetCurrency.value] || 1
  for (const [cur, val] of map.entries()) {
    const curRate = cur === targetCurrency.value ? targetRate : fxRates.value[cur] || 1
    sum += (val * curRate) / targetRate
  }
  return sum
}

// Resale Remaining Value Calculator
const calcNodeId = ref('')
const calcPrice = ref<number>(30)
const calcCurrency = ref('CNY')
const calcCycle = ref<BillingCycle>('monthly')
const calcExpires = ref(new Date(Date.now() + 14 * 86_400_000).toISOString().slice(0, 10))
const calcMode = ref<'fixed' | 'premium'>('fixed')
const calcDeal = ref<number>(20)
const calcTargetPremium = ref<number>(5)

watch(calcNodeId, (id) => {
  const hit = props.nodes.find((n) => n.id === id)
  if (!hit) return
  calcPrice.value = hit.metadata.price_amount ?? 0
  calcCurrency.value = (hit.metadata.currency || 'CNY').toUpperCase()
  calcCycle.value = normalizeCycle(hit.metadata.billing_cycle)
  calcExpires.value = hit.metadata.expires_on || calcExpires.value
})

const calcResult = computed(() => {
  const val = computeValuation(calcPrice.value, calcCurrency.value, calcCycle.value, calcExpires.value)
  const rem = val?.remainingValue ?? 0
  if (calcMode.value === 'fixed') {
    const diff = calcDeal.value - rem
    const rate = rem > 0 ? (diff / rem) * 100 : 0
    return { rem, deal: calcDeal.value, diff, rate }
  }
  const deal = rem + calcTargetPremium.value
  const rate = rem > 0 ? (calcTargetPremium.value / rem) * 100 : 0
  return { rem, deal, diff: calcTargetPremium.value, rate }
})

// Renewal Calendar (current UTC month)
const now = new Date()
const calYear = now.getUTCFullYear()
const calMonth = now.getUTCMonth()
const calYm = `${calYear}-${String(calMonth + 1).padStart(2, '0')}`
const calDays = computed(() => {
  const firstDow = new Date(Date.UTC(calYear, calMonth, 1)).getUTCDay()
  const totalDays = new Date(Date.UTC(calYear, calMonth + 1, 0)).getUTCDate()
  const todayDay = now.getUTCDate()
  const cells: { day: number | null; isToday: boolean; items: { name: string; level: string }[] }[] = []
  for (let i = 0; i < firstDow; i++) cells.push({ day: null, isToday: false, items: [] })
  for (let d = 1; d <= totalDays; d++) {
    const items: { name: string; level: string }[] = []
    for (const { node, val } of valuations.value) {
      const exp = val?.effectiveExpiresOn ?? node.metadata.expires_on
      if (!exp) continue
      const [ey, em, ed] = exp.split('-').map(Number)
      if ((ey === calYear && em === calMonth + 1 && ed === d) || (val?.cycle === 'monthly' && ed === d)) {
        const rem = val?.remainingDays ?? 99
        items.push({
          name: node.metadata.name || node.id,
          level: rem < 3 ? 'danger' : rem < 7 ? 'warn' : '',
        })
      }
    }
    cells.push({ day: d, isToday: d === todayDay, items })
  }
  return cells
})

// Traffic Pool Overview
const trafficPools = computed(() => {
  let meteredCount = 0
  let unmeteredCount = 0
  let totalQuota = 0
  let totalUsed = 0
  for (const n of props.nodes) {
    const used = n.monthly_traffic?.calibrated_total_bytes ?? n.monthly_traffic?.total_bytes ?? 0
    if (n.metadata.traffic_quota_bytes && n.metadata.traffic_quota_bytes > 0) {
      meteredCount += 1
      totalQuota += n.metadata.traffic_quota_bytes
      totalUsed += used
    } else {
      unmeteredCount += 1
    }
  }
  const pct = totalQuota > 0 ? (totalUsed / totalQuota) * 100 : 0
  const statusKey = pct >= 80 ? 'poolStatusWarn' : now.getUTCDate() >= 27 ? 'poolStatusResetSoon' : 'poolStatusSafe'
  return {
    meteredCount,
    unmeteredCount,
    totalQuota,
    totalUsed,
    remaining: Math.max(0, totalQuota - totalUsed),
    pct,
    statusKey,
  }
})

// Cost Advisories (objective thresholds with measured evidence)
const advisories = computed(() => {
  const list: { node: string; kind: 'advisoryIdle' | 'advisoryOfflinePaid' | 'advisoryExpiredPaid' | 'advisoryLowHealth'; evidence: string }[] = []
  for (const { node, val } of valuations.value) {
    const name = node.metadata.name || node.id
    if (val && val.monthlyCost > 0) {
      if (node.status === 'offline') {
        list.push({
          node: name,
          kind: 'advisoryOfflinePaid',
          evidence: `${fmtMoney(val.monthlyCost, val.currency)}${t('perMonth')}`,
        })
      }
      if (node.status === 'online' && node.telemetry && node.telemetry.cpu_percent < 5 && (node.telemetry.load_avg?.[0] ?? 0) < 0.1) {
        list.push({
          node: name,
          kind: 'advisoryIdle',
          evidence: `CPU ${node.telemetry.cpu_percent.toFixed(1)}% · ${fmtMoney(val.monthlyCost, val.currency)}${t('perMonth')}`,
        })
      }
      if (val.autoRenewed) {
        list.push({
          node: name,
          kind: 'advisoryExpiredPaid',
          evidence: `${node.metadata.expires_on} → ${val.effectiveExpiresOn}`,
        })
      }
    }
    const sw = node.telemetry?.sanwang
    if (sw) {
      const maxLoss = Math.max(sw.ct?.loss_percent ?? 0, sw.cu?.loss_percent ?? 0, sw.cm?.loss_percent ?? 0)
      if (maxLoss >= 20) {
        list.push({
          node: name,
          kind: 'advisoryLowHealth',
          evidence: `${maxLoss.toFixed(0)}%`,
        })
      }
    }
  }
  return list
})
</script>

<template>
  <div class="page-head">
    <div>
      <div class="eyebrow">{{ t('ledgerEyebrow') }}</div>
      <h1>{{ t('ledgerTitle1') }}<em>{{ t('ledgerTitle2') }}</em></h1>
      <p>{{ t('ledgerDesc') }}</p>
    </div>
  </div>

  <!-- ASSET OVERVIEW -->
  <div class="ledger-grid">
    <article class="stat-card">
      <span>{{ t('ledgerTotalMachines') }}</span>
      <strong>{{ nodes.length }}</strong>
      <small v-if="totals.unpriced">{{ t('unpricedNodesTag', { n: totals.unpriced }) }}</small>
    </article>
    <article class="stat-card">
      <span>{{ t('ledgerTotalPurchase') }}</span>
      <strong>{{ formatCurrencyMap(totals.purchase) }}</strong>
    </article>
    <article class="stat-card">
      <span>{{ t('ledgerTotalRemaining') }}</span>
      <strong class="green">{{ formatCurrencyMap(totals.remaining) }}</strong>
    </article>
    <article class="stat-card">
      <span>{{ t('ledgerMonthlyTotal') }}</span>
      <strong>{{ formatCurrencyMap(totals.monthly) }}</strong>
    </article>
  </div>

  <!-- MANUAL FX CONVERSION (OFFLINE) -->
  <section class="panel panel-body">
    <h2>{{ t('fxHeading') }}</h2>
    <div class="form-grid" style="margin-top: 8px">
      <label>
        {{ t('fxTargetCurrency') }}
        <select v-model="targetCurrency">
          <option v-for="cur in activeCurrencies" :key="cur" :value="cur">{{ cur }}</option>
        </select>
      </label>
      <label v-for="cur in activeCurrencies.filter((c) => c !== targetCurrency)" :key="cur">
        {{ t('fxRateLabel', { cur }) }} ({{ targetCurrency }})
        <input v-model.number="fxRates[cur]" type="number" step="0.01" min="0.001" />
      </label>
    </div>
    <div class="policy-row" style="margin-top: 10px">
      <span class="nav-pill active">{{ t('fxConvertedRemaining') }}: {{ fmtMoney(convertMap(totals.remaining), targetCurrency) }}</span>
      <span class="nav-pill">{{ t('fxConvertedMonthly') }}: {{ fmtMoney(convertMap(totals.monthly), targetCurrency) }}</span>
    </div>
  </section>

  <!-- RESALE REMAINING VALUE CALCULATOR -->
  <section class="panel panel-body">
    <h2>{{ t('calcHeading') }}</h2>
    <div class="form-grid" style="margin-top: 10px">
      <label>
        {{ t('calcPickNode') }}
        <select v-model="calcNodeId">
          <option value="">{{ t('calcManual') }}</option>
          <option v-for="n in nodes" :key="n.id" :value="n.id">{{ n.metadata.name || n.id }}</option>
        </select>
      </label>
      <label>
        {{ t('fieldBillingCycle') }}
        <select v-model="calcCycle">
          <option value="monthly">{{ t('cycleMonthly') }}</option>
          <option value="quarterly">{{ t('cycleQuarterly') }}</option>
          <option value="semiannual">{{ t('cycleSemiannual') }}</option>
          <option value="yearly">{{ t('cycleYearly') }}</option>
          <option value="biennial">{{ t('cycleBiennial') }}</option>
          <option value="triennial">{{ t('cycleTriennial') }}</option>
          <option value="onetime">{{ t('cycleOnetime') }}</option>
        </select>
      </label>
      <label>{{ t('fieldPrice') }} ({{ currencySymbol(calcCurrency) }})<input v-model.number="calcPrice" type="number" step="0.01" min="0" /></label>
      <label>{{ t('fieldCurrency') }}<input v-model="calcCurrency" maxlength="8" /></label>
      <label>{{ t('fieldExpiryDate') }}<input v-model="calcExpires" type="date" /></label>
      <label>
        {{ t('probeModeLabel') }}
        <select v-model="calcMode">
          <option value="fixed">{{ t('calcModeFixed') }}</option>
          <option value="premium">{{ t('calcModePremium') }}</option>
        </select>
      </label>
      <label v-if="calcMode === 'fixed'">{{ t('calcDealPrice') }}<input v-model.number="calcDeal" type="number" step="0.01" /></label>
      <label v-else>{{ t('calcTargetPremium') }}<input v-model.number="calcTargetPremium" type="number" step="0.01" /></label>
    </div>
    <div class="policy-row" style="margin-top: 12px">
      <span class="nav-pill active">{{ t('calcRealRemaining') }}: {{ fmtMoney(calcResult.rem, calcCurrency) }}</span>
      <span class="nav-pill">{{ t('calcDealPrice') }}: {{ fmtMoney(calcResult.deal, calcCurrency) }}</span>
      <span class="nav-pill">{{ t('calcDiffAmount') }}: {{ calcResult.diff >= 0 ? '+' : '' }}{{ fmtMoney(calcResult.diff, calcCurrency) }}</span>
      <span class="nav-pill">{{ t('calcDiffRate') }}: {{ calcResult.rate >= 0 ? '+' : '' }}{{ calcResult.rate.toFixed(1) }}%</span>
    </div>
  </section>

  <!-- TRAFFIC POOLS -->
  <section class="panel panel-body">
    <h2>{{ t('poolHeading') }}</h2>
    <div class="policy-row" style="margin-top: 8px">
      <span class="nav-pill active">
        {{ t('poolMetered', { n: trafficPools.meteredCount }) }} · {{ fmtBytes(trafficPools.totalUsed) }} / {{ fmtBytes(trafficPools.totalQuota) }} ({{ trafficPools.pct.toFixed(1) }}%) · {{ t('forecastRemaining', { val: fmtBytes(trafficPools.remaining) }) }} · {{ t(trafficPools.statusKey as 'poolStatusSafe' | 'poolStatusWarn' | 'poolStatusResetSoon') }}
      </span>
      <span class="nav-pill">{{ t('poolUnmetered', { n: trafficPools.unmeteredCount }) }}</span>
    </div>
  </section>

  <!-- RENEWAL CALENDAR -->
  <section class="panel panel-body">
    <h2>{{ t('calendarHeading', { ym: calYm }) }}</h2>
    <div class="cal-grid">
      <div v-for="w in t('calWeekdays').split(',')" :key="w" class="hint" style="text-align: center">{{ w }}</div>
      <div v-for="(cell, idx) in calDays" :key="idx" class="cal-day" :class="{ 'is-today': cell.isToday }">
        <span v-if="cell.day">{{ cell.day }}</span>
        <span v-for="(item, j) in cell.items" :key="j" class="cal-tag" :class="item.level">{{ item.name }}</span>
      </div>
    </div>
  </section>

  <!-- COST ADVISORIES -->
  <section class="panel panel-body">
    <h2>{{ t('advisoryHeading') }}</h2>
    <p v-if="!advisories.length" class="hint" style="margin-top: 8px">{{ t('advisoryNone') }}</p>
    <div v-else style="margin-top: 8px">
      <div v-for="(adv, idx) in advisories" :key="idx" class="advisory-row">
        <span><strong>{{ adv.node }}</strong> · {{ t(adv.kind) }}</span>
        <code class="num">{{ adv.evidence }}</code>
      </div>
    </div>
  </section>
</template>
