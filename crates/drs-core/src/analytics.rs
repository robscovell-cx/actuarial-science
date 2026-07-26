use ndarray::{s, Array1, Axis};
use serde::Serialize;

use crate::simulate::SimulationOutput;

/// Gross vs Net expected loss, dispersion, and tail-risk summary metrics
/// (FR-4.1). "Net" here means the cedent's total retained loss after every
/// contract's recovery is deducted (`gross - sum_k R[k, :]`) -- this is the
/// general formula regardless of inuring topology: each contract's payout is
/// money actually received from a reinsurer, so it reduces the cedent's
/// retained position whether or not that contract also inures into a later
/// one (inuring only changes *which loss layer* each contract is calculated
/// against, not whether its own payment counts).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct SummaryMetrics {
    pub alpha: f64,
    pub gross_mean: f64,
    pub net_mean: f64,
    pub gross_variance: f64,
    pub net_variance: f64,
    pub gross_std_dev: f64,
    pub net_std_dev: f64,
    pub var_alpha: f64,
    pub tvar_alpha: f64,
}

fn per_iteration_totals(values: &Array1<f64>, iter_bounds: &[(usize, usize)]) -> Array1<f64> {
    let mut totals = Array1::zeros(iter_bounds.len());
    for (i, &(start, end)) in iter_bounds.iter().enumerate() {
        totals[i] = values.slice(s![start..end]).sum();
    }
    totals
}

fn mean_and_population_variance(x: &Array1<f64>) -> (f64, f64) {
    let n = x.len() as f64;
    let mean = x.sum() / n;
    let variance = x.mapv(|v| (v - mean).powi(2)).sum() / n;
    (mean, variance)
}

/// Per-iteration total net retained loss (gross minus every contract's
/// recovery, summed across claims in that iteration).
pub fn net_loss_per_iteration(output: &SimulationOutput) -> Array1<f64> {
    let total_ceded = output.r.sum_axis(Axis(0));
    let net_per_claim = &output.gross_loss - &total_ceded;
    per_iteration_totals(&net_per_claim, &output.iter_bounds)
}

/// Per-iteration total gross loss.
pub fn gross_loss_per_iteration(output: &SimulationOutput) -> Array1<f64> {
    per_iteration_totals(&output.gross_loss, &output.iter_bounds)
}

/// Computes VaR_alpha/TVaR_alpha and gross/net mean/variance/std across
/// iterations (FR-4.1). `alpha` is the quantile level, e.g. 0.95 for the 95th
/// percentile.
pub fn compute_summary_metrics(output: &SimulationOutput, alpha: f64) -> SummaryMetrics {
    let gross_per_iter = gross_loss_per_iteration(output);
    let net_per_iter = net_loss_per_iteration(output);

    let (gross_mean, gross_variance) = mean_and_population_variance(&gross_per_iter);
    let (net_mean, net_variance) = mean_and_population_variance(&net_per_iter);

    let mut sorted_net: Vec<f64> = net_per_iter.to_vec();
    sorted_net.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = sorted_net.len();
    let var_idx = ((alpha * n as f64).ceil() as usize)
        .saturating_sub(1)
        .min(n.saturating_sub(1));
    let var_alpha = sorted_net[var_idx];
    let tail = &sorted_net[var_idx..];
    let tvar_alpha = tail.iter().sum::<f64>() / tail.len() as f64;

    SummaryMetrics {
        alpha,
        gross_mean,
        net_mean,
        gross_variance,
        net_variance,
        gross_std_dev: gross_variance.sqrt(),
        net_std_dev: net_variance.sqrt(),
        var_alpha,
        tvar_alpha,
    }
}

/// Running mean of net loss as a function of iteration count, for Monte
/// Carlo convergence checking (FR-4.3).
pub fn net_convergence_series(output: &SimulationOutput) -> Array1<f64> {
    running_mean(&net_loss_per_iteration(output))
}

fn running_mean(values: &Array1<f64>) -> Array1<f64> {
    let mut running_sum = 0.0;
    let mut result = Array1::zeros(values.len());
    for (i, &v) in values.iter().enumerate() {
        running_sum += v;
        result[i] = running_sum / (i + 1) as f64;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn var_and_tvar_on_known_uniform_dataset() {
        // sorted_net = [1..10]; alpha=0.9 -> idx = ceil(9)-1 = 8 (0-indexed) -> value 9
        let sorted: Vec<f64> = (1..=10).map(|x| x as f64).collect();
        let n = sorted.len();
        let alpha = 0.9;
        let var_idx = ((alpha * n as f64).ceil() as usize)
            .saturating_sub(1)
            .min(n - 1);
        assert_eq!(var_idx, 8);
        assert_relative_eq!(sorted[var_idx], 9.0);
        let tail = &sorted[var_idx..];
        let tvar = tail.iter().sum::<f64>() / tail.len() as f64;
        assert_relative_eq!(tvar, 9.5);
    }

    #[test]
    fn running_mean_matches_hand_computation() {
        let values = Array1::from(vec![10.0, 20.0, 30.0]);
        let series = running_mean(&values);
        assert_relative_eq!(series[0], 10.0);
        assert_relative_eq!(series[1], 15.0);
        assert_relative_eq!(series[2], 20.0);
    }

    #[test]
    fn per_iteration_totals_sums_within_bounds() {
        let values = Array1::from(vec![1.0, 2.0, 3.0, 4.0, 5.0]);
        let bounds = vec![(0usize, 2usize), (2, 2), (2, 5)];
        let totals = per_iteration_totals(&values, &bounds);
        assert_relative_eq!(totals[0], 3.0); // 1+2
        assert_relative_eq!(totals[1], 0.0); // empty iteration
        assert_relative_eq!(totals[2], 12.0); // 3+4+5
    }

    #[test]
    fn net_mean_is_less_than_gross_mean_for_ceding_program() {
        use crate::config::RootConfig;
        use crate::simulate::run_simulation;

        let json = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/spec_example.json"
        ))
        .unwrap();
        let mut config = RootConfig::from_json_str(&json).unwrap();
        config.simulation_config.iterations = 5000;
        let output = run_simulation(&config).unwrap();

        let metrics = compute_summary_metrics(&output, 0.95);
        assert!(
            metrics.net_mean < metrics.gross_mean,
            "net_mean={}, gross_mean={}",
            metrics.net_mean,
            metrics.gross_mean
        );
        assert!(metrics.tvar_alpha >= metrics.var_alpha);
    }
}
