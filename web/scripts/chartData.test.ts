import test from 'node:test'
import assert from 'node:assert/strict'
import {
  alignSanwangSeries,
  buildSvgPath,
  downsampleSeries,
  legendValue,
} from '../src/chartData.ts'

const LABELS = {
  ctMs: 'CT',
  cuMs: 'CU',
  cmMs: 'CM',
  ctLoss: 'CT%',
  cuLoss: 'CU%',
  cmLoss: 'CM%',
}

test('alignSanwangSeries merges staggered carrier timestamps without 0ms sawtooth', () => {
  // CT/CU/CM staggered by 2-5s, including crossing a :59/:01 minute boundary
  const ct = [
    { ts: 1700000059, avg_ms: 31.2, loss_percent: 0 },
    { ts: 1700000119, avg_ms: 31.5, loss_percent: 0 },
    { ts: 1700000179, avg_ms: 30.9, loss_percent: 0 },
  ]
  const cu = [
    { ts: 1700000061, avg_ms: 33.0, loss_percent: 0 },
    { ts: 1700000121, avg_ms: 32.8, loss_percent: 0 },
    { ts: 1700000181, avg_ms: 33.4, loss_percent: 0 },
  ]
  const cm = [
    { ts: 1700000064, avg_ms: 59.1, loss_percent: 0 },
    { ts: 1700000124, avg_ms: 58.7, loss_percent: 0 },
    { ts: 1700000184, avg_ms: 59.5, loss_percent: 0 },
  ]

  const aligned = alignSanwangSeries(ct, cu, cm, LABELS)
  assert.equal(aligned.timestamps.length, 3, 'should collapse staggered rounds into 3 aligned buckets')

  for (const s of aligned.latencySeries) {
    assert.equal(s.values.length, 3)
    for (const v of s.values) {
      assert.ok(v != null && v > 25, `expected real latency > 25ms, got ${v}`)
    }
  }
  assert.deepEqual(aligned.latencySeries[0].values, [31.2, 31.5, 30.9])
  assert.deepEqual(aligned.latencySeries[1].values, [33.0, 32.8, 33.4])
  assert.deepEqual(aligned.latencySeries[2].values, [59.1, 58.7, 59.5])
})

test('100% packet loss produces null latency gap (broken SVG path) and 100% loss', () => {
  const ct = [
    { ts: 1700000000, avg_ms: 31, loss_percent: 0 },
    { ts: 1700000060, avg_ms: null, loss_percent: 100 },
    { ts: 1700000120, avg_ms: 32, loss_percent: 0 },
    { ts: 1700000180, avg_ms: 33, loss_percent: 0 },
  ]
  const aligned = alignSanwangSeries(ct, [], [], LABELS)
  assert.deepEqual(aligned.latencySeries[0].values, [31, null, 32, 33])
  assert.deepEqual(aligned.lossSeries[0].values, [0, 100, 0, 0])

  const geom = buildSvgPath(
    aligned.latencySeries[0].values,
    (i) => i * 100,
    (v) => 100 - v,
  )
  // Index 0 is an isolated point (followed by null), rendered as a dot;
  // indices 2..3 form a continuous segment starting with M (never dropping to y=100 for 0ms).
  assert.equal(geom.dots.length, 1)
  assert.equal(geom.dots[0].y, 69)
  assert.equal(geom.path, 'M200.0,68.0 L300.0,67.0')
  assert.ok(!geom.path.includes(',100.0'), 'must never draw null as 0ms')
})

test('legendValue returns latest non-null value and null when series has no data', () => {
  assert.equal(legendValue([31, 32, null], null), 32)
  assert.equal(legendValue([null, null], null), null)
  assert.equal(legendValue([31, null, 33], 1), null)
  assert.equal(legendValue([31, null, 33], 2), 33)
})

test('downsampleSeries reduces dense points to pixel budget while preserving null outages', () => {
  const n = 600
  const ts = Array.from({ length: n }, (_, i) => 1700000000 + i * 60)
  const vals = ts.map((_, i) => (i >= 200 && i < 260 ? null : 40))
  const out = downsampleSeries(ts, [{ label: 'CT', color: '#22c55e', values: vals }], 60)
  assert.equal(out.timestamps.length, 60)
  assert.equal(out.series[0].values.length, 60)
  assert.ok(out.series[0].values.some((v) => v === null), 'outage gap must remain null')
  assert.ok(
    out.series[0].values.every((v) => v === null || v === 40),
    'non-null buckets must keep true 40ms value',
  )
})
