/** Population mean/variance (divide by n, not n-1) — matches drs-core's
 * `mean_and_population_variance` exactly. */
export function meanAndPopVariance(values: ArrayLike<number>): { mean: number; variance: number } {
  const n = values.length
  let sum = 0
  for (let i = 0; i < n; i++) sum += values[i]
  const mean = sum / n
  let sq = 0
  for (let i = 0; i < n; i++) {
    const d = values[i] - mean
    sq += d * d
  }
  return { mean, variance: sq / n }
}

/** VaR/TVaR on an ascending-sorted array, matching drs-core's
 * `compute_summary_metrics`: idx = clamp(ceil(alpha*n)-1, 0, n-1); VaR is the
 * value at that index; TVaR is the mean of the tail *including* that value. */
export function varTvar(sortedAscending: ArrayLike<number>, alpha: number): { varAlpha: number; tvarAlpha: number } {
  const n = sortedAscending.length
  const idx = Math.min(Math.max(Math.ceil(alpha * n) - 1, 0), n - 1)
  const varAlpha = sortedAscending[idx]
  let sum = 0
  for (let i = idx; i < n; i++) sum += sortedAscending[i]
  const tvarAlpha = sum / (n - idx)
  return { varAlpha, tvarAlpha }
}

/** Running mean in original (unsorted) order, for the Monte Carlo
 * convergence chart — matches drs-core's `running_mean`. */
export function runningMean(values: ArrayLike<number>): Float64Array {
  const n = values.length
  const out = new Float64Array(n)
  let running = 0
  for (let i = 0; i < n; i++) {
    running += values[i]
    out[i] = running / (i + 1)
  }
  return out
}
