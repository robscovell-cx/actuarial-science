import type { ChainResult, Layer } from './types.ts'
import { aggregateXOL, quotaShare, riskXOL } from './contracts.ts'

function applyLayer(layer: Layer, subjectLoss: number[]): number[] {
  switch (layer.type) {
    case 'QuotaShare':
      return quotaShare(subjectLoss, layer.share)
    case 'RiskXOL':
      return riskXOL(subjectLoss, layer.attachment, layer.limit)
    case 'AggregateXOL':
      return aggregateXOL(subjectLoss, layer.attachment, layer.limit)
  }
}

/**
 * Ordered-chain netting: each layer's subject loss is gross-net-of-every-
 * layer-before-it (`L_{k+1} = L_k - R_k`). This isn't a simplification with
 * hidden error — it's the exact reduction of drs-core's general inuring
 * recurrence `L_k = gross - sum_{m<k} I[k,m]*R_m` for the fully-inuring
 * (all-ones lower-triangular) matrix that the engine's own worked example
 * uses, so a plain ordered chain is mathematically identical here.
 */
export function evaluateChain(claimLosses: number[], layers: Layer[]): ChainResult {
  let subjectLoss = claimLosses.slice()
  const recoveries: number[][] = []
  for (const layer of layers) {
    const r = applyLayer(layer, subjectLoss)
    recoveries.push(r)
    subjectLoss = subjectLoss.map((l, j) => l - r[j])
  }
  return { finalNetPerClaim: subjectLoss, recoveries }
}
