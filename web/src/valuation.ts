export type BillingCycle =
  | 'monthly'
  | 'quarterly'
  | 'semiannual'
  | 'yearly'
  | 'biennial'
  | 'triennial'
  | 'onetime'

export type ValuationResult = {
  price: number
  currency: string
  cycle: BillingCycle
  cycleDays: number
  effectiveExpiresOn: string | null
  autoRenewed: boolean
  remainingDays: number | null
  remainingValue: number | null
  dailyCost: number | null
  monthlyCost: number
}

export function normalizeCycle(raw: string | null | undefined): BillingCycle {
  switch ((raw || 'monthly').trim().toLowerCase()) {
    case 'quarterly':
    case 'quarter':
    case '3m':
      return 'quarterly'
    case 'semiannual':
    case 'semi-annual':
    case '6m':
      return 'semiannual'
    case 'yearly':
    case 'annual':
    case 'annually':
    case '1y':
    case '12m':
      return 'yearly'
    case 'biennial':
    case '2y':
    case '24m':
      return 'biennial'
    case 'triennial':
    case '3y':
    case '36m':
      return 'triennial'
    case 'onetime':
    case 'one-time':
    case 'lifetime':
      return 'onetime'
    default:
      return 'monthly'
  }
}

export function cycleDays(cycle: BillingCycle): number {
  switch (cycle) {
    case 'monthly':
      return 30
    case 'quarterly':
      return 90
    case 'semiannual':
      return 180
    case 'yearly':
      return 365
    case 'biennial':
      return 730
    case 'triennial':
      return 1095
    case 'onetime':
      return 0
  }
}

export function cycleMonths(cycle: BillingCycle): number {
  switch (cycle) {
    case 'monthly':
      return 1
    case 'quarterly':
      return 3
    case 'semiannual':
      return 6
    case 'yearly':
      return 12
    case 'biennial':
      return 24
    case 'triennial':
      return 36
    case 'onetime':
      return 0
  }
}

export function currencySymbol(currency: string): string {
  const c = (currency || 'USD').trim().toUpperCase()
  if (c === 'CNY' || c === 'RMB') return '¥'
  if (c === 'USD') return '$'
  if (c === 'EUR') return '€'
  if (c === 'GBP') return '£'
  if (c === 'HKD') return 'HK$'
  if (c === 'JPY') return 'JP¥'
  return `${c} `
}

export function fmtMoney(amount: number, currency: string): string {
  return `${currencySymbol(currency)}${amount.toFixed(2)}`
}

function addMonthsUtc(y: number, m0: number, d: number, add: number): Date {
  const total = y * 12 + m0 + add
  const ny = Math.floor(total / 12)
  const nm0 = ((total % 12) + 12) % 12
  const lastDay = new Date(Date.UTC(ny, nm0 + 1, 0)).getUTCDate()
  return new Date(Date.UTC(ny, nm0, Math.min(d, lastDay)))
}

export function computeValuation(
  priceAmount: number | null | undefined,
  currency: string | null | undefined,
  billingCycle: string | null | undefined,
  expiresOn: string | null | undefined,
  todayDate = new Date(),
): ValuationResult | null {
  if (priceAmount == null || !Number.isFinite(priceAmount) || priceAmount <= 0) return null
  const cycle = normalizeCycle(billingCycle)
  const cDays = cycleDays(cycle)
  const cur = (currency || 'USD').trim().toUpperCase() || 'USD'
  const mStep = cycleMonths(cycle)
  const monthlyCost = mStep > 0 ? Math.round((priceAmount / mStep) * 100) / 100 : 0
  const dailyCost = cDays > 0 ? Math.round((priceAmount / cDays) * 100) / 100 : null

  const todayUtc = Date.UTC(
    todayDate.getUTCFullYear(),
    todayDate.getUTCMonth(),
    todayDate.getUTCDate(),
  )

  let autoRenewed = false
  let effectiveDate: Date | null = null
  if (expiresOn && /^\d{4}-\d{2}-\d{2}$/.test(expiresOn)) {
    const [yy, mm, dd] = expiresOn.split('-').map(Number)
    effectiveDate = new Date(Date.UTC(yy, mm - 1, dd))
    if (mStep > 0 && effectiveDate.getTime() < todayUtc) {
      let guard = 0
      while (effectiveDate.getTime() < todayUtc && guard < 120) {
        effectiveDate = addMonthsUtc(
          effectiveDate.getUTCFullYear(),
          effectiveDate.getUTCMonth(),
          effectiveDate.getUTCDate(),
          mStep,
        )
        guard += 1
      }
      autoRenewed = true
    }
  }

  const remainingDays = effectiveDate
    ? Math.max(0, Math.round((effectiveDate.getTime() - todayUtc) / 86_400_000))
    : null
  const remainingValue =
    remainingDays != null && cDays > 0
      ? Math.round(Math.min(priceAmount, Math.max(0, (priceAmount * remainingDays) / cDays)) * 100) / 100
      : null

  return {
    price: priceAmount,
    currency: cur,
    cycle,
    cycleDays: cDays,
    effectiveExpiresOn: effectiveDate ? effectiveDate.toISOString().slice(0, 10) : null,
    autoRenewed,
    remainingDays,
    remainingValue,
    dailyCost,
    monthlyCost,
  }
}

export function formatCurrencyMap(map: Record<string, number> | Map<string, number>): string {
  const entries = map instanceof Map ? Array.from(map.entries()) : Object.entries(map)
  const nonZero = entries.filter(([, v]) => Number.isFinite(v) && v > 0)
  if (!nonZero.length) return '—'
  return nonZero
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([cur, val]) => fmtMoney(val, cur))
    .join(' · ')
}
