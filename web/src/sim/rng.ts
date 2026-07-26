import type { RngFn } from './types.ts'

/** Seedable 32-bit PRNG (mulberry32) — deterministic given a seed, so a
 * "reshuffle" (new seed) vs. "same seed" toggle is meaningful to a student. */
export function mulberry32(seed: number): RngFn {
  let a = seed >>> 0
  return function () {
    a |= 0
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

/** Standard normal draw via Box-Muller, needed for Lognormal severity and
 * as the Gaussian core of the gamma sampler below. */
export function gaussian(rng: RngFn): number {
  let u1 = rng()
  if (u1 === 0) u1 = Number.EPSILON
  const u2 = rng()
  return Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2)
}

/** Gamma(shape, scale) via Marsaglia-Tsang (shape >= 1), with the standard
 * boost trick (Gamma(shape+1) * U^(1/shape)) for shape in (0, 1) — needed
 * because the Negative Binomial's Gamma-Poisson mixture (see frequency.ts)
 * can have r < 1. */
export function gammaSample(rng: RngFn, shape: number, scale: number): number {
  if (shape < 1) {
    const u = rng()
    return gammaSample(rng, shape + 1, scale) * Math.pow(u, 1 / shape)
  }
  const d = shape - 1 / 3
  const c = 1 / Math.sqrt(9 * d)
  for (;;) {
    let x: number
    let v: number
    do {
      x = gaussian(rng)
      v = 1 + c * x
    } while (v <= 0)
    v = v * v * v
    const u = rng()
    if (u < 1 - 0.0331 * x * x * x * x) return d * v * scale
    if (Math.log(u) < 0.5 * x * x + d * (1 - v + Math.log(v))) return d * v * scale
  }
}
