export type RngFn = () => number

export type FrequencyConfig =
  | { type: 'poisson'; lambda: number }
  | { type: 'negative_binomial'; r: number; p: number }

export type SeverityConfig =
  | { type: 'lognormal'; mu: number; sigma: number }
  | { type: 'pareto'; scale: number; shape: number }
  | { type: 'weibull'; scale: number; shape: number }

export type Layer =
  | { id: string; type: 'QuotaShare'; share: number }
  | { id: string; type: 'RiskXOL'; attachment: number; limit: number }
  | { id: string; type: 'AggregateXOL'; attachment: number; limit: number }

export interface SimConfig {
  frequency: FrequencyConfig
  severity: SeverityConfig
  layers: Layer[]
}

export interface ChainResult {
  finalNetPerClaim: number[]
  recoveries: number[][]
}

export interface AnimationClaim {
  gross: number
  net: number
  perLayerRecovery: number[]
}

export interface BatchResult {
  grossPerIter: Float64Array
  netPerIter: Float64Array
  animationSampleClaims: AnimationClaim[]
  /** Raw per-iteration claim severities, cached so a layer-only change (no
   * new distribution params) can re-run just the chain instead of resampling. */
  rawClaimsPerIteration: number[][]
}

export interface SummaryStats {
  grossMean: number
  grossStdDev: number
  netMean: number
  netStdDev: number
  varAlpha: number
  tvarAlpha: number
  cededPct: number
}
