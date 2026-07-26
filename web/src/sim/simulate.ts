import type { AnimationClaim, BatchResult, Layer, RngFn, SimConfig, SummaryStats } from './types.ts'
import { sampleFrequency } from './frequency.ts'
import { sampleSeverity } from './severity.ts'
import { evaluateChain } from './chain.ts'
import { meanAndPopVariance, varTvar } from './stats.ts'

const ANIMATION_SAMPLE_LIMIT = 150

/** Runs `count` independent iterations (draw a claim count, draw that many
 * severities, push them through the layer chain) and returns per-iteration
 * gross/net totals plus a small rich-detail sample for the animation. */
export function runBatch(config: SimConfig, count: number, rng: RngFn): BatchResult {
  const rawClaimsPerIteration: number[][] = new Array(count)
  for (let i = 0; i < count; i++) {
    const n = sampleFrequency(rng, config.frequency)
    const claims: number[] = new Array(n)
    for (let j = 0; j < n; j++) claims[j] = sampleSeverity(rng, config.severity)
    rawClaimsPerIteration[i] = claims
  }
  return recomputeFromCachedClaims(rawClaimsPerIteration, config.layers)
}

/** Re-runs only the layer-chain evaluation over already-sampled claims — no
 * new RNG draws. Used when the student changes a layer's own parameters
 * (share/attachment/limit) or the layer order, which needs no fresh Monte
 * Carlo sample and can therefore update on every slider tick instantly. */
export function recomputeFromCachedClaims(rawClaimsPerIteration: number[][], layers: Layer[]): BatchResult {
  const count = rawClaimsPerIteration.length
  const grossPerIter = new Float64Array(count)
  const netPerIter = new Float64Array(count)
  const animationSampleClaims: AnimationClaim[] = []

  for (let i = 0; i < count; i++) {
    const claims = rawClaimsPerIteration[i]
    const n = claims.length

    let gross = 0
    for (let j = 0; j < n; j++) gross += claims[j]

    const { finalNetPerClaim, recoveries } = evaluateChain(claims, layers)
    let net = 0
    for (let j = 0; j < n; j++) net += finalNetPerClaim[j]

    grossPerIter[i] = gross
    netPerIter[i] = net

    if (animationSampleClaims.length < ANIMATION_SAMPLE_LIMIT) {
      for (let j = 0; j < n && animationSampleClaims.length < ANIMATION_SAMPLE_LIMIT; j++) {
        animationSampleClaims.push({
          gross: claims[j],
          net: finalNetPerClaim[j],
          perLayerRecovery: recoveries.map((r) => r[j]),
        })
      }
    }
  }

  return { grossPerIter, netPerIter, animationSampleClaims, rawClaimsPerIteration }
}

/** Gross/Net mean/std, VaR/TVaR, and derived ceded % — the live stats panel. */
export function computeSummaryStats(batch: BatchResult, alpha: number): SummaryStats {
  const { mean: grossMean, variance: grossVariance } = meanAndPopVariance(batch.grossPerIter)
  const { mean: netMean, variance: netVariance } = meanAndPopVariance(batch.netPerIter)

  const sortedNet = Array.from(batch.netPerIter).sort((a, b) => a - b)
  const { varAlpha, tvarAlpha } = varTvar(sortedNet, alpha)

  return {
    grossMean,
    grossStdDev: Math.sqrt(grossVariance),
    netMean,
    netStdDev: Math.sqrt(netVariance),
    varAlpha,
    tvarAlpha,
    cededPct: grossMean > 0 ? 1 - netMean / grossMean : 0,
  }
}
