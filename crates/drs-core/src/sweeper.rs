use ndarray::Array2;
use serde::{Deserialize, Serialize};

use crate::analytics::{compute_summary_metrics, SummaryMetrics};
use crate::contracts::Contract;
use crate::inuring::{net_losses, NettingResult};
use crate::simulate::SimulationOutput;

/// Overrides a single contract's attachment/limit for one grid point. Fields
/// left `None` keep the base value. Quota Share contracts have no
/// attachment/limit, so overrides targeting one are ignored.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContractOverride {
    pub contract_index: usize,
    #[serde(default)]
    pub attachment: Option<f64>,
    #[serde(default)]
    pub limit: Option<f64>,
}

/// One point in a scenario sweep grid (FR-3.2): a set of contract parameter
/// overrides plus inuring-matrix cell overrides (`(k, m) -> 0/1`), evaluated
/// against the same cached raw claims as every other point in the grid.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SweepPoint {
    pub label: String,
    #[serde(default)]
    pub contract_overrides: Vec<ContractOverride>,
    #[serde(default)]
    pub inuring_overrides: Vec<((usize, usize), u8)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SweepResult {
    pub label: String,
    pub metrics: SummaryMetrics,
}

fn apply_overrides(
    base_contracts: &[Contract],
    base_inuring_matrix: &Array2<f64>,
    point: &SweepPoint,
) -> (Vec<Contract>, Array2<f64>) {
    let mut contracts = base_contracts.to_vec();
    for over in &point.contract_overrides {
        match &mut contracts[over.contract_index] {
            Contract::RiskXOL {
                attachment, limit, ..
            }
            | Contract::AggregateXOL {
                attachment, limit, ..
            } => {
                if let Some(a) = over.attachment {
                    *attachment = a;
                }
                if let Some(l) = over.limit {
                    *limit = l;
                }
            }
            Contract::QuotaShare { .. } => {
                // No attachment/limit on Quota Share; override is a no-op.
            }
        }
    }

    let mut inuring_matrix = base_inuring_matrix.clone();
    for &((k, m), value) in &point.inuring_overrides {
        inuring_matrix[[k, m]] = value as f64;
    }

    (contracts, inuring_matrix)
}

/// Evaluates one grid point's full simulation output. `gross_loss`,
/// `claim_id`, `claim_iter_id`, and `iter_bounds` are cloned verbatim from
/// `base` -- no RNG is touched, so this only re-runs the contract
/// math/netting stage, per FR-3.2's "without re-simulating raw
/// frequency/severity draws". Returns full per-claim detail; prefer
/// `run_sweep` for a whole grid, which discards this detail per point to
/// stay fast/light and keeps only summary metrics.
pub fn evaluate_point(base: &SimulationOutput, point: &SweepPoint) -> SimulationOutput {
    let (contracts, inuring_matrix) = apply_overrides(&base.contracts, &base.inuring_matrix, point);

    let NettingResult {
        l,
        r,
        premium_cost,
    } = net_losses(&base.gross_loss, &contracts, &inuring_matrix, &base.iter_bounds);

    SimulationOutput {
        claim_id: base.claim_id.clone(),
        claim_iter_id: base.claim_iter_id.clone(),
        gross_loss: base.gross_loss.clone(),
        l,
        r,
        premium_cost,
        iter_bounds: base.iter_bounds.clone(),
        contracts,
        inuring_matrix,
        num_iterations: base.num_iterations,
    }
}

/// Runs a full parametric grid search (FR-3.2 Scenario Sweeper / Batch
/// Optimizer): re-evaluates contract math and inuring for every grid point
/// over the same cached raw claims in `base`. Only summary metrics are kept
/// per point; call `evaluate_point` afterward for a specific point's full
/// per-claim detail.
pub fn run_sweep(base: &SimulationOutput, grid: &[SweepPoint], alpha: f64) -> Vec<SweepResult> {
    grid.iter()
        .map(|point| {
            let output = evaluate_point(base, point);
            SweepResult {
                label: point.label.clone(),
                metrics: compute_summary_metrics(&output, alpha),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RootConfig;
    use crate::simulate::run_simulation;
    use approx::assert_relative_eq;

    fn base_output(iterations: u32) -> SimulationOutput {
        let json = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/spec_example.json"
        ))
        .unwrap();
        let mut config = RootConfig::from_json_str(&json).unwrap();
        config.simulation_config.iterations = iterations;
        run_simulation(&config).unwrap()
    }

    #[test]
    fn sweep_point_with_no_overrides_matches_base_metrics() {
        let base = base_output(2000);
        let alpha = 0.95;
        let base_metrics = compute_summary_metrics(&base, alpha);

        let identity_point = SweepPoint {
            label: "identity".into(),
            contract_overrides: vec![],
            inuring_overrides: vec![],
        };
        let results = run_sweep(&base, &[identity_point], alpha);

        assert_eq!(results.len(), 1);
        assert_relative_eq!(results[0].metrics.gross_mean, base_metrics.gross_mean);
        assert_relative_eq!(results[0].metrics.net_mean, base_metrics.net_mean);
        assert_relative_eq!(results[0].metrics.var_alpha, base_metrics.var_alpha);
    }

    #[test]
    fn sweep_never_touches_cached_claims() {
        let base = base_output(500);
        let gross_before = base.gross_loss.clone();

        let point = SweepPoint {
            label: "raise_attachment".into(),
            contract_overrides: vec![ContractOverride {
                contract_index: 1, // RI_2 (RiskXOL)
                attachment: Some(2_000_000.0),
                limit: None,
            }],
            inuring_overrides: vec![],
        };
        let _ = run_sweep(&base, &[point], 0.95);

        // gross_loss on `base` is untouched (sweeper only reads it) --
        // confirms FR-3.2's "without re-simulating raw frequency/severity
        // draws": nothing in the sweep path can advance or mutate the
        // sampled claims.
        assert_eq!(base.gross_loss.as_slice(), gross_before.as_slice());
    }

    #[test]
    fn raising_risk_xol_attachment_increases_net_retained_loss() {
        let base = base_output(3000);
        let alpha = 0.95;

        let higher_attachment = SweepPoint {
            label: "higher_attachment".into(),
            contract_overrides: vec![ContractOverride {
                contract_index: 1, // RI_2 (RiskXOL), base attachment = 1,000,000
                attachment: Some(3_000_000.0),
                limit: None,
            }],
            inuring_overrides: vec![],
        };
        let results = run_sweep(&base, &[higher_attachment], alpha);
        let base_metrics = compute_summary_metrics(&base, alpha);

        // Raising the Risk XOL attachment means the reinsurer pays less, so
        // the cedent's net retained loss should increase (or at worst stay
        // equal, if no claims fell in the now-excluded band).
        assert!(
            results[0].metrics.net_mean >= base_metrics.net_mean,
            "swept net_mean={}, base net_mean={}",
            results[0].metrics.net_mean,
            base_metrics.net_mean
        );
    }

    #[test]
    fn disabling_inuring_flag_changes_downstream_contract_result() {
        let base = base_output(3000);
        let alpha = 0.95;

        // Turn off RI_3's inuring from RI_2 (I[2][1] = 0 instead of 1):
        // RI_3 now only nets RI_1's payout, so it sees more subject loss and
        // should recover at least as much in aggregate.
        let point = SweepPoint {
            label: "no_inuring_from_ri2".into(),
            contract_overrides: vec![],
            inuring_overrides: vec![((2, 1), 0)],
        };
        let results = run_sweep(&base, &[point], alpha);
        let base_metrics = compute_summary_metrics(&base, alpha);

        assert!(
            results[0].metrics.net_mean <= base_metrics.net_mean,
            "swept net_mean={}, base net_mean={}",
            results[0].metrics.net_mean,
            base_metrics.net_mean
        );
    }

    #[test]
    fn evaluate_point_exposes_full_per_claim_detail() {
        let base = base_output(200);
        let point = SweepPoint {
            label: "detail".into(),
            contract_overrides: vec![ContractOverride {
                contract_index: 0,
                attachment: None,
                limit: None,
            }],
            inuring_overrides: vec![],
        };
        let output = evaluate_point(&base, &point);
        assert_eq!(output.total_claims(), base.total_claims());
        assert_eq!(output.l.shape(), base.l.shape());
    }
}
