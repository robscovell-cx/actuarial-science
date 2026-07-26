use ndarray::{Array1, Array2};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::config::RootConfig;
use crate::contracts::Contract;
use crate::distributions::{DistributionError, FreqDistribution, SevDistribution};
use crate::inuring::{self, NettingResult};

#[derive(Debug, thiserror::Error)]
pub enum SimulateError {
    #[error("invalid distribution configuration: {0}")]
    Distribution(#[from] DistributionError),
}

/// Full output of one simulation run. `l`/`r`/`premium_cost` are retained in
/// full (not discarded after computing summary stats) so that any individual
/// claim's gross-to-net waterfall can be reconstructed later purely by
/// indexing -- see `lineage.rs`.
pub struct SimulationOutput {
    pub claim_id: Array1<u64>,
    pub claim_iter_id: Array1<u32>,
    pub gross_loss: Array1<f64>,
    pub l: Array2<f64>,
    pub r: Array2<f64>,
    pub premium_cost: Array2<f64>,
    pub iter_bounds: Vec<(usize, usize)>,
    pub contracts: Vec<Contract>,
    pub inuring_matrix: Array2<f64>,
    pub num_iterations: usize,
}

impl SimulationOutput {
    pub fn num_contracts(&self) -> usize {
        self.contracts.len()
    }

    pub fn total_claims(&self) -> usize {
        self.gross_loss.len()
    }
}

/// Runs the full pipeline (spec §2/§3, FR-3.1): samples frequency and
/// severity for every iteration, then passes the flattened claims through the
/// K-stage inuring engine.
pub fn run_simulation(config: &RootConfig) -> Result<SimulationOutput, SimulateError> {
    let freq_dist = FreqDistribution::from_config(&config.distributions.frequency)?;
    let sev_dist = SevDistribution::from_config(&config.distributions.severity)?;
    let mut rng = ChaCha8Rng::seed_from_u64(config.simulation_config.seed);

    let num_iterations = config.simulation_config.iterations as usize;
    let counts: Vec<u32> = (0..num_iterations)
        .map(|_| freq_dist.sample_count(&mut rng))
        .collect();
    let iter_bounds = inuring::iteration_bounds_from_counts(&counts);
    let total_claims = iter_bounds.last().map(|&(_, end)| end).unwrap_or(0);

    let mut gross_loss = Array1::<f64>::zeros(total_claims);
    let mut claim_iter_id = Array1::<u32>::zeros(total_claims);
    for (iter_idx, &(start, end)) in iter_bounds.iter().enumerate() {
        for j in start..end {
            gross_loss[j] = sev_dist.sample(&mut rng);
            claim_iter_id[j] = iter_idx as u32;
        }
    }
    let claim_id: Array1<u64> = Array1::from_iter(0..total_claims as u64);

    let contracts: Vec<Contract> = config.contracts.iter().map(Contract::from_config).collect();
    let inuring_matrix = config.inuring_matrix_f64();

    let NettingResult {
        l,
        r,
        premium_cost,
    } = inuring::net_losses(&gross_loss, &contracts, &inuring_matrix, &iter_bounds);

    Ok(SimulationOutput {
        claim_id,
        claim_iter_id,
        gross_loss,
        l,
        r,
        premium_cost,
        iter_bounds,
        contracts,
        inuring_matrix,
        num_iterations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec_example_config() -> RootConfig {
        let json = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/spec_example.json"
        ))
        .expect("fixture should exist");
        RootConfig::from_json_str(&json).expect("fixture should be valid")
    }

    #[test]
    fn run_simulation_produces_consistent_shapes() {
        let mut config = spec_example_config();
        config.simulation_config.iterations = 1000;
        let output = run_simulation(&config).unwrap();

        assert_eq!(output.num_iterations, 1000);
        assert_eq!(output.iter_bounds.len(), 1000);
        let total = output.total_claims();
        assert_eq!(output.gross_loss.len(), total);
        assert_eq!(output.claim_id.len(), total);
        assert_eq!(output.claim_iter_id.len(), total);
        assert_eq!(output.l.shape(), &[3, total]);
        assert_eq!(output.r.shape(), &[3, total]);
        assert_eq!(output.premium_cost.shape(), &[3, 1000]);
    }

    #[test]
    fn run_simulation_is_deterministic_given_fixed_seed() {
        let mut config = spec_example_config();
        config.simulation_config.iterations = 500;

        let out_a = run_simulation(&config).unwrap();
        let out_b = run_simulation(&config).unwrap();

        assert_eq!(out_a.gross_loss.as_slice(), out_b.gross_loss.as_slice());
        assert_eq!(out_a.r.as_slice(), out_b.r.as_slice());
    }

    #[test]
    fn subject_loss_never_goes_meaningfully_negative_in_spec_example() {
        // Sanity check: the spec's three contracts (QS 20%, Risk XOL, Agg
        // XOL) cede non-overlapping fractions/layers of the same gross loss,
        // so cumulative cessions netted out of gross loss should never drive
        // any contract's subject loss deeply negative.
        let mut config = spec_example_config();
        config.simulation_config.iterations = 2000;
        let output = run_simulation(&config).unwrap();

        for k in 0..output.num_contracts() {
            for j in 0..output.total_claims() {
                let l_kj = output.l[[k, j]];
                assert!(
                    l_kj >= -1e-6,
                    "contract {k}, claim {j}: subject loss = {l_kj}"
                );
            }
        }
    }
}
