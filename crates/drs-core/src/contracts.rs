use ndarray::{s, Array1};

use crate::config::{ContractConfig, ContractType, ReinstatementTerms};

/// Runtime representation of a reinsurance contract, built from `ContractConfig`.
#[derive(Debug, Clone)]
pub enum Contract {
    QuotaShare {
        id: String,
        share: f64,
    },
    RiskXOL {
        id: String,
        attachment: f64,
        limit: f64,
        reinstatements: Option<ReinstatementTerms>,
    },
    AggregateXOL {
        id: String,
        attachment: f64,
        limit: f64,
        reinstatements: Option<ReinstatementTerms>,
    },
}

impl Contract {
    pub fn from_config(config: &ContractConfig) -> Self {
        match &config.contract {
            ContractType::QuotaShare { share } => Contract::QuotaShare {
                id: config.id.clone(),
                share: *share,
            },
            ContractType::RiskXOL {
                attachment,
                limit,
                reinstatements,
            } => Contract::RiskXOL {
                id: config.id.clone(),
                attachment: *attachment,
                limit: *limit,
                reinstatements: reinstatements.clone(),
            },
            ContractType::AggregateXOL {
                attachment,
                limit,
                reinstatements,
            } => Contract::AggregateXOL {
                id: config.id.clone(),
                attachment: *attachment,
                limit: *limit,
                reinstatements: reinstatements.clone(),
            },
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Contract::QuotaShare { id, .. }
            | Contract::RiskXOL { id, .. }
            | Contract::AggregateXOL { id, .. } => id,
        }
    }
}

/// Output of applying one contract to its entering subject loss: a per-claim
/// recovery vector (shape `T`, aligned with the claims axis — for Aggregate XOL
/// this is already prorated back down to claim level) plus a per-iteration
/// reinstatement premium cost vector (shape `num_iterations`, all zero if the
/// contract has no reinstatement terms).
pub struct ContractOutput {
    pub recovery: Array1<f64>,
    pub premium_cost: Array1<f64>,
}

/// Applies a single contract's payout function across every claim at once.
/// `l` is the subject loss entering this contract for each claim (row k of the
/// netting engine's `L` matrix); `iter_bounds` gives the `[start, end)` claim
/// index range for each iteration, used only by Aggregate XOL (which reduces
/// over claims within an iteration) and by reinstatement tracking (which needs
/// a per-iteration cumulative capacity).
pub fn apply_contract(
    contract: &Contract,
    l: &Array1<f64>,
    iter_bounds: &[(usize, usize)],
) -> ContractOutput {
    match contract {
        Contract::QuotaShare { share, .. } => ContractOutput {
            recovery: l.mapv(|x| share * x),
            premium_cost: Array1::zeros(iter_bounds.len()),
        },
        Contract::RiskXOL {
            attachment,
            limit,
            reinstatements,
            ..
        } => {
            let (recovery, premium_cost) =
                apply_risk_xol(*attachment, *limit, reinstatements, l, iter_bounds);
            ContractOutput {
                recovery,
                premium_cost,
            }
        }
        Contract::AggregateXOL {
            attachment,
            limit,
            reinstatements,
            ..
        } => {
            let (recovery, premium_cost) =
                apply_aggregate_xol(*attachment, *limit, reinstatements, l, iter_bounds);
            ContractOutput {
                recovery,
                premium_cost,
            }
        }
    }
}

/// Risk XOL: `R(L) = min(max(L - A, 0), Limit)` per claim. Without
/// reinstatements this is a pure elementwise vectorized clamp with no
/// per-claim branching. With reinstatements, the layer's total annual
/// capacity is `Limit * (1 + count)`; claims within an iteration consume that
/// shared capacity in order via a per-iteration running total (an
/// unavoidable sequential prefix-sum — reinstatement exhaustion is
/// inherently order-dependent within a year — but still branch-free
/// arithmetic: `min`/`max` clamps rather than `if/else`).
fn apply_risk_xol(
    attachment: f64,
    limit: f64,
    reinstatements: &Option<ReinstatementTerms>,
    l: &Array1<f64>,
    iter_bounds: &[(usize, usize)],
) -> (Array1<f64>, Array1<f64>) {
    let uncapped = l.mapv(|x| (x - attachment).max(0.0).min(limit));

    let Some(terms) = reinstatements else {
        return (uncapped, Array1::zeros(iter_bounds.len()));
    };

    let total_capacity = limit * (1.0 + terms.count as f64);
    let mut recovery = Array1::zeros(l.len());
    let mut premium_cost = Array1::zeros(iter_bounds.len());

    for (iter_idx, &(start, end)) in iter_bounds.iter().enumerate() {
        let mut cumulative_paid = 0.0;
        for j in start..end {
            let remaining_capacity = (total_capacity - cumulative_paid).max(0.0);
            let paid = uncapped[j].min(remaining_capacity);
            recovery[j] = paid;
            cumulative_paid += paid;
        }
        premium_cost[iter_idx] = terms.premium_rate * (cumulative_paid - limit).max(0.0);
    }

    (recovery, premium_cost)
}

/// Aggregate XOL: `R(sum L) = min(max(sum(L) - A_agg, 0), Limit_agg)`,
/// evaluated once per iteration over the sum of subject loss entering this
/// contract, then prorated back to each contributing claim by that claim's
/// share of the iteration's total subject loss — the proration convention
/// confirmed with the user for cases where a later contract inures to an
/// Aggregate XOL contract (spec §3 only defines the netting formula in terms
/// of a per-claim `R_{m,j}`, which an aggregate payout doesn't natively have).
/// Reinstatements widen the total capacity to `Limit_agg * (1 + count)`.
fn apply_aggregate_xol(
    attachment: f64,
    limit: f64,
    reinstatements: &Option<ReinstatementTerms>,
    l: &Array1<f64>,
    iter_bounds: &[(usize, usize)],
) -> (Array1<f64>, Array1<f64>) {
    let total_capacity = match reinstatements {
        Some(terms) => limit * (1.0 + terms.count as f64),
        None => limit,
    };

    let mut recovery = Array1::zeros(l.len());
    let mut premium_cost = Array1::zeros(iter_bounds.len());

    for (iter_idx, &(start, end)) in iter_bounds.iter().enumerate() {
        let segment = l.slice(s![start..end]);
        let agg_loss: f64 = segment.sum();
        let payout = (agg_loss - attachment).max(0.0).min(total_capacity);

        if let Some(terms) = reinstatements {
            premium_cost[iter_idx] = terms.premium_rate * (payout - limit).max(0.0);
        }

        if agg_loss > 0.0 {
            for j in start..end {
                recovery[j] = payout * (l[j] / agg_loss);
            }
        }
    }

    (recovery, premium_cost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn quota_share_cedes_flat_percentage() {
        let l = Array1::from(vec![1000.0, 5_000_000.0]);
        let output = apply_contract(
            &Contract::QuotaShare {
                id: "RI_1".into(),
                share: 0.2,
            },
            &l,
            &[(0, 2)],
        );
        assert_relative_eq!(output.recovery[0], 200.0);
        assert_relative_eq!(output.recovery[1], 1_000_000.0);
        assert_relative_eq!(output.premium_cost[0], 0.0);
    }

    #[test]
    fn risk_xol_applies_attachment_and_limit_without_reinstatement() {
        let l = Array1::from(vec![500_000.0, 3_000_000.0, 6_000_000.0]);
        let output = apply_contract(
            &Contract::RiskXOL {
                id: "RI_2".into(),
                attachment: 1_000_000.0,
                limit: 4_000_000.0,
                reinstatements: None,
            },
            &l,
            &[(0, 3)],
        );
        assert_relative_eq!(output.recovery[0], 0.0); // below attachment
        assert_relative_eq!(output.recovery[1], 2_000_000.0); // within layer
        assert_relative_eq!(output.recovery[2], 4_000_000.0); // capped at limit
        assert_relative_eq!(output.premium_cost[0], 0.0);
    }

    #[test]
    fn risk_xol_reinstatement_exhausts_capacity_within_iteration() {
        // limit=4M, 1 reinstatement -> total capacity 8M, premium_rate=1.0
        let terms = ReinstatementTerms {
            count: 1,
            premium_rate: 1.0,
        };
        let l = Array1::from(vec![5_000_000.0, 6_000_000.0, 3_000_000.0]);
        let output = apply_contract(
            &Contract::RiskXOL {
                id: "RI_2".into(),
                attachment: 1_000_000.0,
                limit: 4_000_000.0,
                reinstatements: Some(terms),
            },
            &l,
            &[(0, 3)],
        );
        // claim 1: uncapped = min(max(5M-1M,0),4M) = 4M; capacity 8M -> pays 4M, cum=4M
        assert_relative_eq!(output.recovery[0], 4_000_000.0);
        // claim 2: uncapped = min(max(6M-1M,0),4M) = 4M; remaining capacity 4M -> pays 4M, cum=8M
        assert_relative_eq!(output.recovery[1], 4_000_000.0);
        // claim 3: uncapped = min(max(3M-1M,0),4M) = 2M; remaining capacity 0 -> pays 0
        assert_relative_eq!(output.recovery[2], 0.0);
        // reinstated amount = cum(8M) - limit(4M) = 4M, premium_rate 1.0 -> premium 4M
        assert_relative_eq!(output.premium_cost[0], 4_000_000.0);
    }

    #[test]
    fn aggregate_xol_prorates_payout_by_subject_loss_share() {
        let l = Array1::from(vec![12_000_000.0, 4_000_000.0]);
        let output = apply_contract(
            &Contract::AggregateXOL {
                id: "RI_3".into(),
                attachment: 5_000_000.0,
                limit: 10_000_000.0,
                reinstatements: None,
            },
            &l,
            &[(0, 2)],
        );
        // agg_loss = 16M, payout = min(max(16M-5M,0),10M) = 10M
        // claim 1 share = 12/16 = 0.75 -> 7.5M; claim 2 share = 4/16 = 0.25 -> 2.5M
        assert_relative_eq!(output.recovery[0], 7_500_000.0);
        assert_relative_eq!(output.recovery[1], 2_500_000.0);
        assert_relative_eq!(output.recovery[0] + output.recovery[1], 10_000_000.0);
    }

    #[test]
    fn aggregate_xol_below_attachment_pays_nothing() {
        let l = Array1::from(vec![1_000_000.0, 400_000.0]);
        let output = apply_contract(
            &Contract::AggregateXOL {
                id: "RI_3".into(),
                attachment: 5_000_000.0,
                limit: 10_000_000.0,
                reinstatements: None,
            },
            &l,
            &[(0, 2)],
        );
        assert_relative_eq!(output.recovery[0], 0.0);
        assert_relative_eq!(output.recovery[1], 0.0);
    }

    #[test]
    fn aggregate_xol_reinstatement_widens_capacity() {
        let terms = ReinstatementTerms {
            count: 1,
            premium_rate: 0.5,
        };
        let l = Array1::from(vec![20_000_000.0]);
        let output = apply_contract(
            &Contract::AggregateXOL {
                id: "RI_3".into(),
                attachment: 5_000_000.0,
                limit: 10_000_000.0,
                reinstatements: Some(terms),
            },
            &l,
            &[(0, 1)],
        );
        // agg_loss=20M, total_capacity = 10M*(1+1) = 20M, payout=min(max(20M-5M,0),20M)=15M
        assert_relative_eq!(output.recovery[0], 15_000_000.0);
        // reinstated = 15M - 10M = 5M, premium_rate 0.5 -> 2.5M
        assert_relative_eq!(output.premium_cost[0], 2_500_000.0);
    }

    #[test]
    fn multiple_iterations_are_independent() {
        let l = Array1::from(vec![5_000_000.0, 6_000_000.0, 3_000_000.0]);
        let terms = ReinstatementTerms {
            count: 0,
            premium_rate: 1.0,
        };
        // Two separate iterations: [claim0] and [claim1, claim2] -- capacity
        // resets between iterations.
        let output = apply_contract(
            &Contract::RiskXOL {
                id: "RI_2".into(),
                attachment: 1_000_000.0,
                limit: 4_000_000.0,
                reinstatements: Some(terms),
            },
            &l,
            &[(0, 1), (1, 3)],
        );
        assert_relative_eq!(output.recovery[0], 4_000_000.0); // iter 0, capacity 4M, pays 4M
        assert_relative_eq!(output.recovery[1], 4_000_000.0); // iter 1, fresh capacity 4M
        assert_relative_eq!(output.recovery[2], 0.0); // iter 1, capacity exhausted
        assert_relative_eq!(output.premium_cost[0], 0.0); // no reinstatement layer used (only base limit)
        assert_relative_eq!(output.premium_cost[1], 0.0);
    }
}
