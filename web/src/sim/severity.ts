import type { RngFn, SeverityConfig } from './types.ts'
import { gaussian } from './rng.ts'

function sampleLognormal(rng: RngFn, mu: number, sigma: number): number {
  return Math.exp(mu + sigma * gaussian(rng))
}

/** Standard Pareto Type I inverse-CDF: X = scale / U^(1/shape), U in (0,1].
 * Uses `1 - rng()` rather than `rng()` directly so U never lands exactly on
 * 0 (which would blow up to Infinity). */
function samplePareto(rng: RngFn, scale: number, shape: number): number {
  const u = 1 - rng()
  return scale / Math.pow(u, 1 / shape)
}

function sampleWeibull(rng: RngFn, scale: number, shape: number): number {
  const u = 1 - rng()
  return scale * Math.pow(-Math.log(u), 1 / shape)
}

/** Draws one claim's loss amount. */
export function sampleSeverity(rng: RngFn, config: SeverityConfig): number {
  switch (config.type) {
    case 'lognormal':
      return sampleLognormal(rng, config.mu, config.sigma)
    case 'pareto':
      return samplePareto(rng, config.scale, config.shape)
    case 'weibull':
      return sampleWeibull(rng, config.scale, config.shape)
  }
}
