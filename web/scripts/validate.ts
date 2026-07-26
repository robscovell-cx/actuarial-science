/**
 * One-off validation script (not part of the shipped app) reproducing the
 * Rust drs-core unit tests' known expected values, to check the JS engine
 * port before any UI is built on top of it. Run with `npx tsx scripts/validate.ts`.
 */
import { mulberry32 } from '../src/sim/rng.ts'
import { sampleFrequency } from '../src/sim/frequency.ts'
import { sampleSeverity } from '../src/sim/severity.ts'
import { quotaShare, riskXOL, aggregateXOL } from '../src/sim/contracts.ts'
import { evaluateChain } from '../src/sim/chain.ts'
import { varTvar, runningMean } from '../src/sim/stats.ts'
import type { Layer } from '../src/sim/types.ts'

let failures = 0

function check(name: string, actual: number, expected: number, tol: number) {
  const ok = Math.abs(actual - expected) <= tol
  if (!ok) failures++
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}: actual=${actual} expected=${expected} (tol ${tol})`)
}

console.log('--- contracts.rs: quota_share_cedes_flat_percentage ---')
{
  const r = quotaShare([1000.0, 5_000_000.0], 0.2)
  check('QS claim0', r[0], 200.0, 1e-9)
  check('QS claim1', r[1], 1_000_000.0, 1e-6)
}

console.log('--- contracts.rs: risk_xol_applies_attachment_and_limit_without_reinstatement ---')
{
  const r = riskXOL([500_000.0, 3_000_000.0, 6_000_000.0], 1_000_000.0, 4_000_000.0)
  check('RiskXOL below attachment', r[0], 0.0, 1e-9)
  check('RiskXOL within layer', r[1], 2_000_000.0, 1e-6)
  check('RiskXOL capped at limit', r[2], 4_000_000.0, 1e-6)
}

console.log('--- contracts.rs: aggregate_xol_prorates_payout_by_subject_loss_share ---')
{
  const r = aggregateXOL([12_000_000.0, 4_000_000.0], 5_000_000.0, 10_000_000.0)
  check('AggXOL prorated claim0', r[0], 7_500_000.0, 1e-3)
  check('AggXOL prorated claim1', r[1], 2_500_000.0, 1e-3)
}

console.log('--- contracts.rs: aggregate_xol_below_attachment_pays_nothing ---')
{
  const r = aggregateXOL([1_000_000.0, 400_000.0], 5_000_000.0, 10_000_000.0)
  check('AggXOL below attachment claim0', r[0], 0.0, 1e-9)
  check('AggXOL below attachment claim1', r[1], 0.0, 1e-9)
}

console.log('--- inuring.rs: hand_traced_example_with_agg_payout_and_proration ---')
{
  const layers: Layer[] = [
    { id: 'RI_1', type: 'QuotaShare', share: 0.2 },
    { id: 'RI_2', type: 'RiskXOL', attachment: 1_000_000.0, limit: 4_000_000.0 },
    { id: 'RI_3', type: 'AggregateXOL', attachment: 5_000_000.0, limit: 10_000_000.0 },
  ]
  const { finalNetPerClaim, recoveries } = evaluateChain([20_000_000.0, 10_000_000.0], layers)
  check('R0 claim0', recoveries[0][0], 4_000_000.0, 1e-3)
  check('R0 claim1', recoveries[0][1], 2_000_000.0, 1e-3)
  check('R1 claim0', recoveries[1][0], 4_000_000.0, 1e-3)
  check('R1 claim1', recoveries[1][1], 4_000_000.0, 1e-3)
  check('R2 (agg, prorated) claim0', recoveries[2][0], 7_500_000.0, 1e-3)
  check('R2 (agg, prorated) claim1', recoveries[2][1], 2_500_000.0, 1e-3)
  check('final net claim0', finalNetPerClaim[0], 20_000_000.0 - 4_000_000.0 - 4_000_000.0 - 7_500_000.0, 1e-3)
  check('final net claim1', finalNetPerClaim[1], 10_000_000.0 - 2_000_000.0 - 4_000_000.0 - 2_500_000.0, 1e-3)
}

console.log('--- inuring.rs: hand_traced_example_below_agg_attachment ---')
{
  const layers: Layer[] = [
    { id: 'RI_1', type: 'QuotaShare', share: 0.2 },
    { id: 'RI_2', type: 'RiskXOL', attachment: 1_000_000.0, limit: 4_000_000.0 },
    { id: 'RI_3', type: 'AggregateXOL', attachment: 5_000_000.0, limit: 10_000_000.0 },
  ]
  const { recoveries } = evaluateChain([2_000_000.0, 500_000.0], layers)
  check('R0 claim0', recoveries[0][0], 400_000.0, 1e-3)
  check('R0 claim1', recoveries[0][1], 100_000.0, 1e-3)
  check('R1 claim0', recoveries[1][0], 600_000.0, 1e-3)
  check('R1 claim1', recoveries[1][1], 0.0, 1e-9)
  check('R2 below agg attachment claim0', recoveries[2][0], 0.0, 1e-9)
  check('R2 below agg attachment claim1', recoveries[2][1], 0.0, 1e-9)
}

console.log('--- analytics.rs: var_and_tvar_on_known_uniform_dataset ---')
{
  const sorted = Array.from({ length: 10 }, (_, i) => i + 1)
  const { varAlpha, tvarAlpha } = varTvar(sorted, 0.9)
  check('VaR_0.9', varAlpha, 9.0, 1e-9)
  check('TVaR_0.9', tvarAlpha, 9.5, 1e-9)
}

console.log('--- analytics.rs: running_mean_matches_hand_computation ---')
{
  const series = runningMean([10.0, 20.0, 30.0])
  check('running mean[0]', series[0], 10.0, 1e-9)
  check('running mean[1]', series[1], 15.0, 1e-9)
  check('running mean[2]', series[2], 20.0, 1e-9)
}

console.log('--- distributions.rs: sample-mean convergence checks (JS PRNG, distributional not bit-exact) ---')
{
  const rng = mulberry32(1234)
  const n = 300_000

  let sum = 0
  for (let i = 0; i < n; i++) sum += sampleFrequency(rng, { type: 'poisson', lambda: 2.5 })
  check('Poisson(2.5) mean', sum / n, 2.5, 0.05)

  const r = 4.0
  const p = 0.6
  sum = 0
  for (let i = 0; i < n; i++) sum += sampleFrequency(rng, { type: 'negative_binomial', r, p })
  check('NegBinom(r=4,p=0.6) mean', sum / n, (r * (1 - p)) / p, 0.15)

  const mu = 11.5
  const sigma = 1.2
  sum = 0
  for (let i = 0; i < n; i++) sum += sampleSeverity(rng, { type: 'lognormal', mu, sigma })
  check('Lognormal(mu=11.5,sigma=1.2) mean', sum / n, Math.exp(mu + (sigma * sigma) / 2), Math.exp(mu + (sigma * sigma) / 2) * 0.1)

  const scale = 1000.0
  const shape = 3.0
  sum = 0
  for (let i = 0; i < n; i++) sum += sampleSeverity(rng, { type: 'pareto', scale, shape })
  check('Pareto(scale=1000,shape=3) mean', sum / n, (shape * scale) / (shape - 1), ((shape * scale) / (shape - 1)) * 0.1)

  const wScale = 1000.0
  const wShape = 1.5
  // Gamma(1 + 1/shape) via Lanczos approximation, mirroring the Rust test's helper.
  function gammaFn(x: number): number {
    const g = 7
    const c = [
      0.99999999999980993, 676.5203681218851, -1259.1392167224028, 771.32342877765313,
      -176.61502916214059, 12.507343278686905, -0.13857109526572012, 9.9843695780195716e-6,
      1.5056327351493116e-7,
    ]
    if (x < 0.5) return Math.PI / (Math.sin(Math.PI * x) * gammaFn(1 - x))
    x -= 1
    let a = c[0]
    const t = x + g + 0.5
    for (let i = 1; i < c.length; i++) a += c[i] / (x + i)
    return Math.sqrt(2 * Math.PI) * Math.pow(t, x + 0.5) * Math.exp(-t) * a
  }
  const expectedWeibullMean = wScale * gammaFn(1 + 1 / wShape)
  sum = 0
  for (let i = 0; i < n; i++) sum += sampleSeverity(rng, { type: 'weibull', scale: wScale, shape: wShape })
  check('Weibull(scale=1000,shape=1.5) mean', sum / n, expectedWeibullMean, expectedWeibullMean * 0.1)
}

console.log(`\n${failures === 0 ? 'ALL CHECKS PASSED' : `${failures} CHECK(S) FAILED`}`)
process.exit(failures === 0 ? 0 : 1)
