export type ChartSeries = {
  label: string
  color: string
  values: (number | null)[]
}

export type SanwangSample = {
  ts: number
  avg_ms: number | null
  loss_percent: number
}

export type SanwangLabels = {
  ctMs: string
  cuMs: string
  cmMs: string
  ctLoss: string
  cuLoss: string
  cmLoss: string
}

export type AlignedSanwangChart = {
  timestamps: number[]
  latencySeries: ChartSeries[]
  lossSeries: ChartSeries[]
}

function medianPositiveStep(seriesList: SanwangSample[][]): number {
  const diffs: number[] = []
  for (const arr of seriesList) {
    for (let i = 1; i < arr.length; i++) {
      const d = arr[i].ts - arr[i - 1].ts
      if (d > 0) diffs.push(d)
    }
  }
  if (!diffs.length) return 60
  diffs.sort((a, b) => a - b)
  return diffs[Math.floor(diffs.length / 2)]
}

/**
 * Aligns multi-carrier (CT/CU/CM) probe series onto a single time axis by
 * clustering timestamps that fall within the same probe round (even across
 * minute boundaries, e.g. :59 vs :01).
 *
 * Rules:
 * - Never substitutes `0` for missing timestamps or 100%-loss samples.
 * - When a carrier has 100% packet loss (`avg_ms === null` or `loss_percent >= 100`),
 *   latency is `null` (line breaks cleanly) while loss is `100`.
 */
export function alignSanwangSeries(
  ctArr: SanwangSample[],
  cuArr: SanwangSample[],
  cmArr: SanwangSample[],
  labels: SanwangLabels,
  windowOverrideSec?: number,
): AlignedSanwangChart {
  const tagged: { ts: number; carrier: 0 | 1 | 2; sample: SanwangSample }[] = []
  for (const s of ctArr) tagged.push({ ts: s.ts, carrier: 0, sample: s })
  for (const s of cuArr) tagged.push({ ts: s.ts, carrier: 1, sample: s })
  for (const s of cmArr) tagged.push({ ts: s.ts, carrier: 2, sample: s })
  if (!tagged.length) {
    return { timestamps: [], latencySeries: [], lossSeries: [] }
  }
  tagged.sort((a, b) => a.ts - b.ts)

  const step = medianPositiveStep([ctArr, cuArr, cmArr])
  const windowSec =
    windowOverrideSec ?? Math.min(25, Math.max(5, Math.floor(step * 0.4)))

  type Bucket = {
    startTs: number
    tsSum: number
    tsCount: number
    msSum: [number, number, number]
    msCount: [number, number, number]
    lossSum: [number, number, number]
    lossCount: [number, number, number]
  }

  const buckets: Bucket[] = []
  for (const item of tagged) {
    let cur = buckets[buckets.length - 1]
    if (!cur || item.ts - cur.startTs > windowSec) {
      cur = {
        startTs: item.ts,
        tsSum: 0,
        tsCount: 0,
        msSum: [0, 0, 0],
        msCount: [0, 0, 0],
        lossSum: [0, 0, 0],
        lossCount: [0, 0, 0],
      }
      buckets.push(cur)
    }
    cur.tsSum += item.ts
    cur.tsCount += 1
    const c = item.carrier
    const loss = item.sample.loss_percent
    if (Number.isFinite(loss)) {
      cur.lossSum[c] += loss
      cur.lossCount[c] += 1
    }
    const ms = item.sample.avg_ms
    if (ms != null && Number.isFinite(ms) && loss < 100) {
      cur.msSum[c] += ms
      cur.msCount[c] += 1
    }
  }

  const timestamps = buckets.map((b) => Math.round(b.tsSum / b.tsCount))
  const pickMs = (c: 0 | 1 | 2): (number | null)[] =>
    buckets.map((b) => (b.msCount[c] > 0 ? b.msSum[c] / b.msCount[c] : null))
  const pickLoss = (c: 0 | 1 | 2): (number | null)[] =>
    buckets.map((b) => (b.lossCount[c] > 0 ? b.lossSum[c] / b.lossCount[c] : null))

  return {
    timestamps,
    latencySeries: [
      { label: labels.ctMs, color: '#22c55e', values: pickMs(0) },
      { label: labels.cuMs, color: '#60a5fa', values: pickMs(1) },
      { label: labels.cmMs, color: '#f59e0b', values: pickMs(2) },
    ],
    lossSeries: [
      { label: labels.ctLoss, color: '#22c55e', values: pickLoss(0) },
      { label: labels.cuLoss, color: '#60a5fa', values: pickLoss(1) },
      { label: labels.cmLoss, color: '#f59e0b', values: pickLoss(2) },
    ],
  }
}

/**
 * Downsamples dense time series to fit pixel width without stretching the canvas.
 * Preserves null gaps (a bucket is null only when all samples inside it are null).
 */
export function downsampleSeries(
  timestamps: number[],
  series: ChartSeries[],
  maxPoints: number,
): { timestamps: number[]; series: ChartSeries[] } {
  const n = timestamps.length
  const cap = Math.max(2, Math.floor(maxPoints))
  if (n <= cap) {
    return { timestamps, series }
  }

  const outTs: number[] = []
  const outVals: (number | null)[][] = series.map(() => [])
  const bucketSize = n / cap

  for (let b = 0; b < cap; b++) {
    const start = Math.floor(b * bucketSize)
    const end = Math.min(n, Math.max(start + 1, Math.floor((b + 1) * bucketSize)))
    const mid = Math.min(n - 1, Math.floor((start + end - 1) / 2))
    outTs.push(timestamps[mid])

    for (let s = 0; s < series.length; s++) {
      let sum = 0
      let count = 0
      const vals = series[s].values
      for (let i = start; i < end; i++) {
        const v = vals[i]
        if (v != null && Number.isFinite(v)) {
          sum += v
          count += 1
        }
      }
      outVals[s].push(count > 0 ? sum / count : null)
    }
  }

  return {
    timestamps: outTs,
    series: series.map((s, idx) => ({ ...s, values: outVals[idx] })),
  }
}

/**
 * Returns the legend value for a series:
 * - When hovering: returns the exact value at hoverIndex (null -> '—').
 * - When not hovering: scans backwards for the latest non-null finite value (never 0 for missing).
 */
export function legendValue(
  values: (number | null)[],
  hoverIndex: number | null,
): number | null {
  if (hoverIndex !== null) {
    if (hoverIndex < 0 || hoverIndex >= values.length) return null
    const v = values[hoverIndex]
    return v != null && Number.isFinite(v) ? v : null
  }
  for (let i = values.length - 1; i >= 0; i--) {
    const v = values[i]
    if (v != null && Number.isFinite(v)) return v
  }
  return null
}

/**
 * Builds an SVG line path that breaks cleanly on `null` gaps (never draws 0 for null)
 * and also returns coordinates of isolated single points (bounded by null on both sides)
 * so they remain visible as dots.
 */
export function buildSvgPath(
  values: (number | null)[],
  xAt: (i: number) => number,
  yAt: (v: number) => number,
): { path: string; dots: { x: number; y: number }[] } {
  const parts: string[] = []
  const dots: { x: number; y: number }[] = []
  for (let i = 0; i < values.length; i++) {
    const v = values[i]
    if (v == null || !Number.isFinite(v)) continue
    const prevNull = i === 0 || values[i - 1] == null || !Number.isFinite(values[i - 1] as number)
    const nextNull =
      i === values.length - 1 || values[i + 1] == null || !Number.isFinite(values[i + 1] as number)
    const x = xAt(i)
    const y = yAt(v)
    if (prevNull && nextNull) {
      dots.push({ x, y })
    } else {
      parts.push((prevNull ? 'M' : 'L') + x.toFixed(1) + ',' + y.toFixed(1))
    }
  }
  return { path: parts.join(' '), dots }
}

/**
 * Builds an SVG area fill path for contiguous non-null segments (single-series charts).
 */
export function buildSvgAreaPath(
  values: (number | null)[],
  xAt: (i: number) => number,
  yAt: (v: number) => number,
  bottomY: number,
): string {
  const segs: string[] = []
  let start = -1
  const flush = (end: number) => {
    if (start < 0 || end - start < 1) return
    const pts: string[] = []
    for (let i = start; i <= end; i++) {
      const v = values[i] as number
      pts.push((i === start ? 'M' : 'L') + xAt(i).toFixed(1) + ',' + yAt(v).toFixed(1))
    }
    pts.push('L' + xAt(end).toFixed(1) + ',' + bottomY.toFixed(1))
    pts.push('L' + xAt(start).toFixed(1) + ',' + bottomY.toFixed(1))
    pts.push('Z')
    segs.push(pts.join(' '))
  }
  for (let i = 0; i < values.length; i++) {
    const v = values[i]
    if (v != null && Number.isFinite(v)) {
      if (start < 0) start = i
    } else {
      if (start >= 0) {
        flush(i - 1)
        start = -1
      }
    }
  }
  if (start >= 0) flush(values.length - 1)
  return segs.join(' ')
}

/**
 * Builds an SVG `<path d="...">` for a single carrier's real 1-hour latency sparkline.
 * Breaks across `null` (100% loss) samples; returns `""` when fewer than 2 real samples exist
 * so the UI draws an honest empty baseline instead of fabricating values.
 */
export function buildCarrierSparkPath(
  values: (number | null)[] | undefined | null,
  w = 88,
  h = 18,
): string {
  if (!values || values.length < 2) return ''
  const valid = values.filter((v): v is number => v != null && Number.isFinite(v) && v >= 0)
  if (valid.length < 2) return ''
  const minV = Math.min(...valid)
  const maxV = Math.max(...valid)
  const span = Math.max(4, maxV - minV)
  const padY = 2.5
  const innerH = Math.max(4, h - padY * 2)
  const n = values.length
  const cmds: string[] = []
  let penDown = false
  for (let i = 0; i < n; i++) {
    const v = values[i]
    if (v == null || !Number.isFinite(v) || v < 0) {
      penDown = false
      continue
    }
    const x = (i / (n - 1)) * w
    const norm = (v - minV) / span
    const y = h - padY - norm * innerH
    cmds.push(`${penDown ? 'L' : 'M'}${x.toFixed(1)},${y.toFixed(1)}`)
    penDown = true
  }
  return cmds.join(' ')
}

/**
 * Builds a closed SVG area `<path d="...">` underneath a carrier sparkline
 * for soft translucent vertical gradient fill. Returns `""` when fewer than
 * 2 real samples exist (never fabricates area on missing data).
 */
export function buildCarrierSparkAreaPath(
  values: (number | null)[] | undefined | null,
  w = 88,
  h = 18,
): string {
  if (!values || values.length < 2) return ''
  const valid = values.filter((v): v is number => v != null && Number.isFinite(v) && v >= 0)
  if (valid.length < 2) return ''
  const minV = Math.min(...valid)
  const maxV = Math.max(...valid)
  const span = Math.max(4, maxV - minV)
  const padY = 2.5
  const innerH = Math.max(4, h - padY * 2)
  const n = values.length
  const segments: string[] = []
  let firstX: number | null = null
  let lastX = 0
  for (let i = 0; i < n; i++) {
    const v = values[i]
    if (v == null || !Number.isFinite(v) || v < 0) continue
    const x = (i / (n - 1)) * w
    const norm = (v - minV) / span
    const y = h - padY - norm * innerH
    if (firstX === null) {
      firstX = x
      segments.push(`M${x.toFixed(1)},${y.toFixed(1)}`)
    } else {
      segments.push(`L${x.toFixed(1)},${y.toFixed(1)}`)
    }
    lastX = x
  }
  if (firstX === null) return ''
  segments.push(`L${lastX.toFixed(1)},${h.toFixed(1)}`, `L${firstX.toFixed(1)},${h.toFixed(1)}`, 'Z')
  return segments.join(' ')
}
