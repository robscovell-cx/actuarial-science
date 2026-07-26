use serde::Serialize;

use crate::simulate::SimulationOutput;

/// One contract's step in a claim's gross-to-net waterfall: the loss entering
/// the contract, its payout, and which prior contracts (by inuring flag) fed
/// into that entering loss.
#[derive(Debug, Clone, Serialize)]
pub struct ContractStep {
    pub contract_id: String,
    pub subject_loss_in: f64,
    pub payout_out: f64,
    /// `inuring_applied[m]` is true if contract `m` (m < this contract's
    /// index) inures to the benefit of this contract, i.e. its payout was
    /// netted out of `subject_loss_in`.
    pub inuring_applied: Vec<bool>,
}

/// Full gross-to-net waterfall for a single claim (FR-4.2 claim inspection,
/// FR-5 lineage/auditability): reconstructed purely by indexing into the
/// retained `L`/`R` matrices from the netting engine, since nothing is
/// discarded between contract stages.
#[derive(Debug, Clone, Serialize)]
pub struct ClaimTrace {
    pub claim_id: u64,
    pub claim_iter_id: u32,
    pub gross_loss: f64,
    pub steps: Vec<ContractStep>,
    pub net_loss: f64,
}

/// Reconstructs the waterfall for claim `claim_id`. Returns `None` if
/// `claim_id` is out of range for this simulation output.
pub fn trace_claim(output: &SimulationOutput, claim_id: u64) -> Option<ClaimTrace> {
    let j = claim_id as usize;
    if j >= output.total_claims() {
        return None;
    }

    let num_contracts = output.num_contracts();
    let mut steps = Vec::with_capacity(num_contracts);
    let mut total_ceded = 0.0;

    for k in 0..num_contracts {
        let inuring_applied: Vec<bool> = (0..k)
            .map(|m| output.inuring_matrix[[k, m]] != 0.0)
            .collect();
        let payout_out = output.r[[k, j]];
        total_ceded += payout_out;
        steps.push(ContractStep {
            contract_id: output.contracts[k].id().to_string(),
            subject_loss_in: output.l[[k, j]],
            payout_out,
            inuring_applied,
        });
    }

    Some(ClaimTrace {
        claim_id,
        claim_iter_id: output.claim_iter_id[j],
        gross_loss: output.gross_loss[j],
        net_loss: output.gross_loss[j] - total_ceded,
        steps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::Contract;
    use crate::inuring::{net_losses, NettingResult};
    use approx::assert_relative_eq;
    use ndarray::{Array1, Array2};

    /// Builds a `SimulationOutput` directly from a hand-verified netting
    /// result (bypassing RNG sampling entirely) so this test can assert
    /// exact hand-computed values rather than trying to reverse-engineer a
    /// PRNG's output stream -- the thing under test here is the waterfall
    /// reconstruction logic, not the sampling pipeline (covered separately
    /// in `simulate.rs` and `distributions.rs`).
    fn hand_verified_output() -> SimulationOutput {
        let gross = Array1::from(vec![2_000_000.0, 500_000.0]);
        let contracts = vec![
            Contract::QuotaShare {
                id: "RI_1".into(),
                share: 0.20,
            },
            Contract::RiskXOL {
                id: "RI_2".into(),
                attachment: 1_000_000.0,
                limit: 4_000_000.0,
                reinstatements: None,
            },
            Contract::AggregateXOL {
                id: "RI_3".into(),
                attachment: 5_000_000.0,
                limit: 10_000_000.0,
                reinstatements: None,
            },
        ];
        let inuring_matrix =
            Array2::from_shape_vec((3, 3), vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0])
                .unwrap();
        let iter_bounds = vec![(0usize, 2usize)];

        let NettingResult {
            l,
            r,
            premium_cost,
        } = net_losses(&gross, &contracts, &inuring_matrix, &iter_bounds);

        SimulationOutput {
            claim_id: Array1::from(vec![0u64, 1u64]),
            claim_iter_id: Array1::from(vec![0u32, 0u32]),
            gross_loss: gross,
            l,
            r,
            premium_cost,
            iter_bounds,
            contracts,
            inuring_matrix,
            num_iterations: 1,
        }
    }

    #[test]
    fn traces_full_waterfall_for_claim_zero() {
        let output = hand_verified_output();
        let trace = trace_claim(&output, 0).expect("claim 0 exists");

        assert_eq!(trace.claim_id, 0);
        assert_eq!(trace.claim_iter_id, 0);
        assert_relative_eq!(trace.gross_loss, 2_000_000.0);

        assert_eq!(trace.steps.len(), 3);

        let ri1 = &trace.steps[0];
        assert_eq!(ri1.contract_id, "RI_1");
        assert_relative_eq!(ri1.subject_loss_in, 2_000_000.0);
        assert_relative_eq!(ri1.payout_out, 400_000.0);
        assert!(ri1.inuring_applied.is_empty());

        let ri2 = &trace.steps[1];
        assert_eq!(ri2.contract_id, "RI_2");
        assert_relative_eq!(ri2.subject_loss_in, 1_600_000.0); // 2M - 400k
        assert_relative_eq!(ri2.payout_out, 600_000.0);
        assert_eq!(ri2.inuring_applied, vec![true]); // inures from RI_1

        let ri3 = &trace.steps[2];
        assert_eq!(ri3.contract_id, "RI_3");
        assert_relative_eq!(ri3.subject_loss_in, 1_000_000.0); // 2M - 400k - 600k
        assert_relative_eq!(ri3.payout_out, 0.0); // agg loss 1.4M < 5M attachment
        assert_eq!(ri3.inuring_applied, vec![true, true]); // inures from RI_1 and RI_2

        // net = gross - (400k + 600k + 0)
        assert_relative_eq!(trace.net_loss, 1_000_000.0);
    }

    #[test]
    fn traces_claim_one_with_smaller_loss() {
        let output = hand_verified_output();
        let trace = trace_claim(&output, 1).expect("claim 1 exists");

        assert_relative_eq!(trace.gross_loss, 500_000.0);
        assert_relative_eq!(trace.steps[0].payout_out, 100_000.0); // 0.2 * 500k
        assert_relative_eq!(trace.steps[1].subject_loss_in, 400_000.0); // 500k - 100k
        assert_relative_eq!(trace.steps[1].payout_out, 0.0); // below RI_2 attachment
        assert_relative_eq!(trace.net_loss, 400_000.0); // 500k - 100k - 0 - 0
    }

    #[test]
    fn out_of_range_claim_id_returns_none() {
        let output = hand_verified_output();
        assert!(trace_claim(&output, 999).is_none());
    }
}
