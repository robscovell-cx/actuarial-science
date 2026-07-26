use ndarray::{s, Array1, Array2};

use crate::contracts::{apply_contract, Contract};

/// Result of running the full K-stage inuring/netting engine: `l` and `r` are
/// `(K, T)` matrices (row k = contract k, column j = claim j) giving the
/// subject loss entering each contract and its payout, respectively;
/// `premium_cost` is `(K, num_iterations)` reinstatement premium cost.
/// `l`/`r` are retained in full (never discarded between stages) so that any
/// claim's gross-to-net waterfall can be reconstructed later purely by
/// indexing — this is the mechanism behind FR-4.2/FR-5 lineage tracking.
pub struct NettingResult {
    pub l: Array2<f64>,
    pub r: Array2<f64>,
    pub premium_cost: Array2<f64>,
}

/// Given per-iteration claim counts, returns the `[start, end)` claim-index
/// range for each iteration into the flattened claims axis (iteration i's
/// claims are contiguous, in iteration order).
pub fn iteration_bounds_from_counts(counts: &[u32]) -> Vec<(usize, usize)> {
    let mut bounds = Vec::with_capacity(counts.len());
    let mut cursor = 0usize;
    for &n in counts {
        let start = cursor;
        let end = cursor + n as usize;
        bounds.push((start, end));
        cursor = end;
    }
    bounds
}

/// Runs the Dynamic Inuring Engine (spec §3): for contract k, nets prior
/// contracts' payouts (per the `inuring_matrix` adjacency) out of gross loss
/// to get contract k's subject loss, then applies contract k's payout
/// function. The recurrence `L_{k,j} = X_j - sum_{m<k} I_{k,m} * R_{m,j}` has
/// a genuine sequential dependency across k (R depends on L which depends on
/// earlier R), so the outer loop over K (small: contracts, not claims) cannot
/// be eliminated -- but every operation inside it is a single vectorized
/// expression over all T claims at once, with no per-claim branching:
/// `I_{k, :k} . R[:k, :]` is one matrix-vector product (`ceded`), and
/// `apply_contract` is an elementwise clamp (or, for Aggregate XOL, a
/// segmented per-iteration reduction) rather than an if/else per claim.
pub fn net_losses(
    gross_loss: &Array1<f64>,
    contracts: &[Contract],
    inuring_matrix: &Array2<f64>,
    iter_bounds: &[(usize, usize)],
) -> NettingResult {
    let k = contracts.len();
    let t = gross_loss.len();
    let num_iterations = iter_bounds.len();

    assert_eq!(
        inuring_matrix.shape(),
        &[k, k],
        "inuring_matrix must be K x K where K = contracts.len()"
    );

    let mut l = Array2::<f64>::zeros((k, t));
    let mut r = Array2::<f64>::zeros((k, t));
    let mut premium_cost = Array2::<f64>::zeros((k, num_iterations));

    l.row_mut(0).assign(gross_loss);

    for kk in 0..k {
        if kk > 0 {
            let full_row = inuring_matrix.row(kk);
            let i_row = full_row.slice(s![..kk]);
            let r_prefix = r.slice(s![..kk, ..]);
            let ceded = i_row.dot(&r_prefix);
            l.row_mut(kk).assign(&(gross_loss - &ceded));
        }

        let l_row = l.row(kk).to_owned();
        let output = apply_contract(&contracts[kk], &l_row, iter_bounds);
        r.row_mut(kk).assign(&output.recovery);
        premium_cost.row_mut(kk).assign(&output.premium_cost);
    }

    NettingResult {
        l,
        r,
        premium_cost,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ReinstatementTerms;
    use approx::assert_relative_eq;

    /// The three contracts from spec §6: RI_1 QuotaShare 20%, RI_2 RiskXOL
    /// 1M xs 1M, RI_3 AggregateXOL 5M xs 10M.
    fn spec_example_contracts() -> Vec<Contract> {
        vec![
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
        ]
    }

    /// inuring_matrix from spec §6: [[0,0,0],[1,0,0],[1,1,0]] -- RI_2 inures
    /// from RI_1; RI_3 inures from both RI_1 and RI_2.
    fn spec_example_inuring_matrix() -> Array2<f64> {
        Array2::from_shape_vec((3, 3), vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0]).unwrap()
    }

    #[test]
    fn hand_traced_example_below_agg_attachment() {
        let gross = Array1::from(vec![2_000_000.0, 500_000.0]);
        let contracts = spec_example_contracts();
        let matrix = spec_example_inuring_matrix();
        let bounds = vec![(0usize, 2usize)];

        let result = net_losses(&gross, &contracts, &matrix, &bounds);

        // Contract 0 (QS 20%): L0 = gross, R0 = 0.2 * L0
        assert_relative_eq!(result.l[[0, 0]], 2_000_000.0);
        assert_relative_eq!(result.l[[0, 1]], 500_000.0);
        assert_relative_eq!(result.r[[0, 0]], 400_000.0);
        assert_relative_eq!(result.r[[0, 1]], 100_000.0);

        // Contract 1 (RiskXOL 1M xs 1M): L1 = gross - R0
        assert_relative_eq!(result.l[[1, 0]], 1_600_000.0);
        assert_relative_eq!(result.l[[1, 1]], 400_000.0);
        // R1: claim0 = min(max(1.6M-1M,0),4M) = 0.6M; claim1 = min(max(0.4M-1M,0),4M) = 0
        assert_relative_eq!(result.r[[1, 0]], 600_000.0);
        assert_relative_eq!(result.r[[1, 1]], 0.0);

        // Contract 2 (AggXOL 5M xs 10M): L2 = gross - (R0 + R1)
        assert_relative_eq!(result.l[[2, 0]], 1_000_000.0); // 2M - (400k+600k)
        assert_relative_eq!(result.l[[2, 1]], 400_000.0); // 0.5M - (100k+0)
        // aggregate subject loss = 1.0M + 0.4M = 1.4M < attachment 5M -> no payout
        assert_relative_eq!(result.r[[2, 0]], 0.0);
        assert_relative_eq!(result.r[[2, 1]], 0.0);
    }

    #[test]
    fn hand_traced_example_with_agg_payout_and_proration() {
        let gross = Array1::from(vec![20_000_000.0, 10_000_000.0]);
        let contracts = spec_example_contracts();
        let matrix = spec_example_inuring_matrix();
        let bounds = vec![(0usize, 2usize)];

        let result = net_losses(&gross, &contracts, &matrix, &bounds);

        // R0 = 0.2 * gross
        assert_relative_eq!(result.r[[0, 0]], 4_000_000.0);
        assert_relative_eq!(result.r[[0, 1]], 2_000_000.0);

        // L1 = gross - R0 = [16M, 8M]; R1 = min(max(L1-1M,0),4M), both capped at 4M
        assert_relative_eq!(result.l[[1, 0]], 16_000_000.0);
        assert_relative_eq!(result.l[[1, 1]], 8_000_000.0);
        assert_relative_eq!(result.r[[1, 0]], 4_000_000.0);
        assert_relative_eq!(result.r[[1, 1]], 4_000_000.0);

        // L2 = gross - (R0+R1) = [20M-8M, 10M-6M] = [12M, 4M]; agg = 16M
        assert_relative_eq!(result.l[[2, 0]], 12_000_000.0);
        assert_relative_eq!(result.l[[2, 1]], 4_000_000.0);
        // payout = min(max(16M-5M,0),10M) = 10M, prorated by 12/16 and 4/16
        assert_relative_eq!(result.r[[2, 0]], 7_500_000.0);
        assert_relative_eq!(result.r[[2, 1]], 2_500_000.0);
        assert_relative_eq!(result.r[[2, 0]] + result.r[[2, 1]], 10_000_000.0);
    }

    #[test]
    fn zero_inuring_matrix_means_every_contract_sees_gross_loss() {
        let gross = Array1::from(vec![1_000_000.0, 2_000_000.0]);
        let contracts = vec![
            Contract::QuotaShare {
                id: "A".into(),
                share: 0.5,
            },
            Contract::QuotaShare {
                id: "B".into(),
                share: 0.3,
            },
        ];
        let matrix = Array2::<f64>::zeros((2, 2));
        let bounds = vec![(0usize, 2usize)];

        let result = net_losses(&gross, &contracts, &matrix, &bounds);

        // With no inuring, contract 1 also sees full gross loss (not netted
        // against contract 0's payout).
        assert_relative_eq!(result.l[[1, 0]], 1_000_000.0);
        assert_relative_eq!(result.l[[1, 1]], 2_000_000.0);
        assert_relative_eq!(result.r[[1, 0]], 300_000.0);
        assert_relative_eq!(result.r[[1, 1]], 600_000.0);
    }

    #[test]
    fn reinstatement_premium_flows_through_full_netting_pipeline() {
        let gross = Array1::from(vec![6_000_000.0]);
        let contracts = vec![Contract::RiskXOL {
            id: "RI_1".into(),
            attachment: 1_000_000.0,
            limit: 4_000_000.0,
            reinstatements: Some(ReinstatementTerms {
                count: 1,
                premium_rate: 1.0,
            }),
        }];
        let matrix = Array2::<f64>::zeros((1, 1));
        let bounds = vec![(0usize, 1usize)];

        let result = net_losses(&gross, &contracts, &matrix, &bounds);

        // uncapped = min(max(6M-1M,0),4M) = 4M; capacity 8M -> pays 4M, no reinstatement triggered
        assert_relative_eq!(result.r[[0, 0]], 4_000_000.0);
        assert_relative_eq!(result.premium_cost[[0, 0]], 0.0);
    }

    #[test]
    fn iteration_bounds_from_counts_produces_contiguous_ranges() {
        let bounds = iteration_bounds_from_counts(&[3, 0, 2, 1]);
        assert_eq!(bounds, vec![(0, 3), (3, 3), (3, 5), (5, 6)]);
    }
}
