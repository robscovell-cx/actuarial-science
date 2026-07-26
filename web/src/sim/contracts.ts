/** Quota Share: reinsurer pays a flat percentage of every loss. */
export function quotaShare(losses: number[], share: number): number[] {
  return losses.map((l) => share * l)
}

/** Risk XOL: reinsurer pays the part of *one claim* between the attachment
 * point and attachment+limit. Reinstatements are deliberately out of scope
 * for this lab (the real DRS-Engine supports them; kept simple here). */
export function riskXOL(losses: number[], attachment: number, limit: number): number[] {
  return losses.map((l) => Math.min(Math.max(l - attachment, 0), limit))
}

/** Aggregate XOL: the attachment/limit clamp applies to the *sum* of all
 * claims entering this layer in the iteration, then the payout is prorated
 * back to each claim by its share of that sum — mirrors drs-core's
 * `apply_aggregate_xol` proration convention exactly. */
export function aggregateXOL(losses: number[], attachment: number, limit: number): number[] {
  const aggLoss = losses.reduce((a, b) => a + b, 0)
  if (aggLoss <= 0) return losses.map(() => 0)
  const payout = Math.min(Math.max(aggLoss - attachment, 0), limit)
  return losses.map((l) => payout * (l / aggLoss))
}
