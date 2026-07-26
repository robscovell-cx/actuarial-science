import type { FrequencyConfig, RngFn } from './types.ts'
import { gammaSample } from './rng.ts'

/** Knuth's algorithm: product of uniforms against e^-lambda. Fine for the
 * modest lambda values this lab exposes (single-digit to low tens) — not
 * suitable for very large lambda (L underflows to 0), which is why the
 * frequency slider is bounded in the UI. */
function samplePoissonKnuth(rng: RngFn, lambda: number): number {
  const L = Math.exp(-lambda)
  let k = 0
  let p = 1
  do {
    k++
    p *= rng()
  } while (p > L)
  return k - 1
}

/** Negative Binomial via the Gamma-Poisson mixture, mirroring drs-core:
 * lambda ~ Gamma(r, (1-p)/p), then N ~ Poisson(lambda). */
function sampleNegativeBinomial(rng: RngFn, r: number, p: number): number {
  const lambda = gammaSample(rng, r, (1 - p) / p)
  return samplePoissonKnuth(rng, lambda)
}

/** Draws a nonnegative claim count for one iteration. */
export function sampleFrequency(rng: RngFn, config: FrequencyConfig): number {
  switch (config.type) {
    case 'poisson':
      return samplePoissonKnuth(rng, config.lambda)
    case 'negative_binomial':
      return sampleNegativeBinomial(rng, config.r, config.p)
  }
}
