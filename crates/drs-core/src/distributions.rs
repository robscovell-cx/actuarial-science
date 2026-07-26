use rand::Rng;
use rand_distr::{Distribution, Gamma, LogNormal, Pareto, Poisson, Weibull};

use crate::config::{
    EmpiricalParams, FrequencyConfig, NegativeBinomialParams, SeverityConfig,
};

#[derive(Debug, thiserror::Error)]
pub enum DistributionError {
    #[error("{dist}: {reason}")]
    InvalidParameter { dist: &'static str, reason: String },
    #[error("empirical distribution requires at least one (value, weight) pair with matching lengths")]
    EmptyOrMismatchedEmpirical,
    #[error("empirical distribution weights must be strictly positive, found {0}")]
    NonPositiveWeight(f64),
}

/// A discrete-support distribution sampled via inverse-CDF over precomputed
/// cumulative weights (O(log n) per draw via binary search after O(n) setup).
#[derive(Debug, Clone)]
pub struct EmpiricalDistribution {
    values: Vec<f64>,
    cumulative_weights: Vec<f64>,
}

impl EmpiricalDistribution {
    pub fn new(values: Vec<f64>, weights: Vec<f64>) -> Result<Self, DistributionError> {
        if values.is_empty() || values.len() != weights.len() {
            return Err(DistributionError::EmptyOrMismatchedEmpirical);
        }
        let mut cumulative_weights = Vec::with_capacity(weights.len());
        let mut running = 0.0;
        for &w in &weights {
            if w <= 0.0 {
                return Err(DistributionError::NonPositiveWeight(w));
            }
            running += w;
            cumulative_weights.push(running);
        }
        let total = running;
        for c in cumulative_weights.iter_mut() {
            *c /= total;
        }
        Ok(Self {
            values,
            cumulative_weights,
        })
    }
}

impl Distribution<f64> for EmpiricalDistribution {
    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> f64 {
        let u: f64 = rng.random();
        let idx = self
            .cumulative_weights
            .partition_point(|&c| c < u)
            .min(self.values.len() - 1);
        self.values[idx]
    }
}

/// Negative Binomial via the standard Gamma-Poisson mixture: draw a Poisson rate
/// lambda ~ Gamma(shape = r, scale = (1-p)/p), then N ~ Poisson(lambda). This
/// avoids depending on a NegativeBinomial type in `rand_distr` (it doesn't ship
/// one as of 0.5) while giving the correct NB(r, p) count distribution with
/// mean r(1-p)/p and matches the FR-1.1 requirement without a bespoke PMF/CDF
/// inversion implementation.
#[derive(Debug, Clone)]
pub struct NegativeBinomial {
    gamma: Gamma<f64>,
}

impl NegativeBinomial {
    pub fn new(r: f64, p: f64) -> Result<Self, DistributionError> {
        if !(r > 0.0) {
            return Err(DistributionError::InvalidParameter {
                dist: "negative_binomial",
                reason: format!("r must be > 0, got {r}"),
            });
        }
        if !(p > 0.0 && p < 1.0) {
            return Err(DistributionError::InvalidParameter {
                dist: "negative_binomial",
                reason: format!("p must be in (0, 1), got {p}"),
            });
        }
        let scale = (1.0 - p) / p;
        let gamma = Gamma::new(r, scale).map_err(|e| DistributionError::InvalidParameter {
            dist: "negative_binomial",
            reason: e.to_string(),
        })?;
        Ok(Self { gamma })
    }
}

impl Distribution<u32> for NegativeBinomial {
    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> u32 {
        let lambda = self.gamma.sample(rng);
        // lambda is drawn from a continuous Gamma and is always > 0, so
        // Poisson::new cannot fail here.
        let poisson = Poisson::new(lambda).expect("gamma-sampled lambda is always > 0");
        poisson.sample(rng).round() as u32
    }
}

/// Claim-count (frequency) distribution: draws a nonnegative integer count per
/// iteration.
#[derive(Debug, Clone)]
pub enum FreqDistribution {
    Poisson(Poisson<f64>),
    NegativeBinomial(NegativeBinomial),
    Empirical(EmpiricalDistribution),
}

impl FreqDistribution {
    pub fn from_config(config: &FrequencyConfig) -> Result<Self, DistributionError> {
        match config {
            FrequencyConfig::Poisson(p) => {
                let dist =
                    Poisson::new(p.lambda).map_err(|e| DistributionError::InvalidParameter {
                        dist: "poisson",
                        reason: e.to_string(),
                    })?;
                Ok(FreqDistribution::Poisson(dist))
            }
            FrequencyConfig::NegativeBinomial(NegativeBinomialParams { r, p }) => {
                Ok(FreqDistribution::NegativeBinomial(NegativeBinomial::new(
                    *r, *p,
                )?))
            }
            FrequencyConfig::Empirical(EmpiricalParams { values, weights }) => {
                Ok(FreqDistribution::Empirical(EmpiricalDistribution::new(
                    values.clone(),
                    weights.clone(),
                )?))
            }
        }
    }

    pub fn sample_count<R: Rng + ?Sized>(&self, rng: &mut R) -> u32 {
        match self {
            FreqDistribution::Poisson(d) => d.sample(rng).round() as u32,
            FreqDistribution::NegativeBinomial(d) => d.sample(rng),
            FreqDistribution::Empirical(d) => d.sample(rng).round().max(0.0) as u32,
        }
    }
}

/// Claim-severity distribution: draws a nonnegative loss amount per claim.
#[derive(Debug, Clone)]
pub enum SevDistribution {
    Lognormal(LogNormal<f64>),
    Pareto(Pareto<f64>),
    Weibull(Weibull<f64>),
    Empirical(EmpiricalDistribution),
}

impl SevDistribution {
    pub fn from_config(config: &SeverityConfig) -> Result<Self, DistributionError> {
        match config {
            SeverityConfig::Lognormal(p) => {
                let dist = LogNormal::new(p.mu, p.sigma).map_err(|e| {
                    DistributionError::InvalidParameter {
                        dist: "lognormal",
                        reason: e.to_string(),
                    }
                })?;
                Ok(SevDistribution::Lognormal(dist))
            }
            SeverityConfig::Pareto(p) => {
                let dist = Pareto::new(p.scale, p.shape).map_err(|e| {
                    DistributionError::InvalidParameter {
                        dist: "pareto",
                        reason: e.to_string(),
                    }
                })?;
                Ok(SevDistribution::Pareto(dist))
            }
            SeverityConfig::Weibull(p) => {
                let dist = Weibull::new(p.scale, p.shape).map_err(|e| {
                    DistributionError::InvalidParameter {
                        dist: "weibull",
                        reason: e.to_string(),
                    }
                })?;
                Ok(SevDistribution::Weibull(dist))
            }
            SeverityConfig::Empirical(EmpiricalParams { values, weights }) => {
                Ok(SevDistribution::Empirical(EmpiricalDistribution::new(
                    values.clone(),
                    weights.clone(),
                )?))
            }
        }
    }

    pub fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> f64 {
        match self {
            SevDistribution::Lognormal(d) => d.sample(rng),
            SevDistribution::Pareto(d) => d.sample(rng),
            SevDistribution::Weibull(d) => d.sample(rng),
            SevDistribution::Empirical(d) => d.sample(rng),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    fn rng() -> ChaCha8Rng {
        ChaCha8Rng::seed_from_u64(1234)
    }

    fn sample_mean<F: FnMut(&mut ChaCha8Rng) -> f64>(mut f: F, n: usize) -> f64 {
        let mut rng = rng();
        let sum: f64 = (0..n).map(|_| f(&mut rng)).sum();
        sum / n as f64
    }

    #[test]
    fn poisson_sample_mean_converges() {
        let dist = FreqDistribution::from_config(&FrequencyConfig::Poisson(
            crate::config::PoissonParams { lambda: 2.5 },
        ))
        .unwrap();
        let mean = sample_mean(|r| dist.sample_count(r) as f64, 200_000);
        assert!((mean - 2.5).abs() < 0.02, "mean was {mean}");
    }

    #[test]
    fn negative_binomial_sample_mean_converges() {
        let r = 4.0;
        let p = 0.6;
        let expected_mean = r * (1.0 - p) / p;
        let dist = NegativeBinomial::new(r, p).unwrap();
        let mut rng = rng();
        let n = 200_000;
        let sum: f64 = (0..n).map(|_| dist.sample(&mut rng) as f64).sum();
        let mean = sum / n as f64;
        assert!(
            (mean - expected_mean).abs() < 0.05 * expected_mean,
            "mean was {mean}, expected ~{expected_mean}"
        );
    }

    #[test]
    fn lognormal_sample_mean_converges() {
        let mu = 11.5_f64;
        let sigma = 1.2_f64;
        let expected_mean = (mu + sigma * sigma / 2.0).exp();
        let dist = SevDistribution::from_config(&SeverityConfig::Lognormal(
            crate::config::LognormalParams { mu, sigma },
        ))
        .unwrap();
        let mean = sample_mean(|r| dist.sample(r), 300_000);
        let relative_error = (mean - expected_mean).abs() / expected_mean;
        assert!(
            relative_error < 0.05,
            "mean was {mean}, expected ~{expected_mean}"
        );
    }

    #[test]
    fn pareto_sample_mean_converges() {
        let scale = 1000.0_f64;
        let shape = 3.0_f64; // shape > 1 required for finite mean
        let expected_mean = shape * scale / (shape - 1.0);
        let dist = SevDistribution::from_config(&SeverityConfig::Pareto(
            crate::config::ParetoParams { scale, shape },
        ))
        .unwrap();
        let mean = sample_mean(|r| dist.sample(r), 300_000);
        let relative_error = (mean - expected_mean).abs() / expected_mean;
        assert!(
            relative_error < 0.05,
            "mean was {mean}, expected ~{expected_mean}"
        );
    }

    #[test]
    fn weibull_sample_mean_converges() {
        let scale = 1000.0_f64;
        let shape = 1.5_f64;
        let expected_mean = scale * statrs_gamma(1.0 + 1.0 / shape);
        let dist = SevDistribution::from_config(&SeverityConfig::Weibull(
            crate::config::WeibullParams { scale, shape },
        ))
        .unwrap();
        let mean = sample_mean(|r| dist.sample(r), 300_000);
        let relative_error = (mean - expected_mean).abs() / expected_mean;
        assert!(
            relative_error < 0.05,
            "mean was {mean}, expected ~{expected_mean}"
        );
    }

    /// Minimal Lanczos-approximation Gamma function, just accurate enough to
    /// validate the Weibull sample mean in the test above without pulling in
    /// an extra dependency.
    fn statrs_gamma(x: f64) -> f64 {
        const G: f64 = 7.0;
        const COEFFS: [f64; 9] = [
            0.99999999999980993,
            676.5203681218851,
            -1259.1392167224028,
            771.32342877765313,
            -176.61502916214059,
            12.507343278686905,
            -0.13857109526572012,
            9.9843695780195716e-6,
            1.5056327351493116e-7,
        ];
        if x < 0.5 {
            std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * statrs_gamma(1.0 - x))
        } else {
            let x = x - 1.0;
            let mut a = COEFFS[0];
            let t = x + G + 0.5;
            for (i, c) in COEFFS.iter().enumerate().skip(1) {
                a += c / (x + i as f64);
            }
            (2.0 * std::f64::consts::PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * a
        }
    }

    #[test]
    fn empirical_distribution_only_returns_supplied_values() {
        let dist =
            EmpiricalDistribution::new(vec![10.0, 20.0, 30.0], vec![1.0, 1.0, 1.0]).unwrap();
        let mut rng = rng();
        for _ in 0..1000 {
            let v = dist.sample(&mut rng);
            assert!(v == 10.0 || v == 20.0 || v == 30.0);
        }
    }

    #[test]
    fn empirical_distribution_respects_weights() {
        // Heavily weight the last bucket; sample mean should land close to it.
        let dist = EmpiricalDistribution::new(vec![0.0, 100.0], vec![1.0, 99.0]).unwrap();
        let mean = sample_mean(|r| dist.sample(r), 100_000);
        assert!(mean > 95.0, "mean was {mean}");
    }

    #[test]
    fn empirical_distribution_rejects_empty_input() {
        let err = EmpiricalDistribution::new(vec![], vec![]).unwrap_err();
        assert!(matches!(
            err,
            DistributionError::EmptyOrMismatchedEmpirical
        ));
    }

    #[test]
    fn empirical_distribution_rejects_non_positive_weight() {
        let err = EmpiricalDistribution::new(vec![1.0, 2.0], vec![1.0, 0.0]).unwrap_err();
        assert!(matches!(err, DistributionError::NonPositiveWeight(_)));
    }

    #[test]
    fn seeded_rng_is_reproducible() {
        let dist = FreqDistribution::from_config(&FrequencyConfig::Poisson(
            crate::config::PoissonParams { lambda: 2.5 },
        ))
        .unwrap();
        let mut rng_a = ChaCha8Rng::seed_from_u64(42);
        let mut rng_b = ChaCha8Rng::seed_from_u64(42);
        let seq_a: Vec<u32> = (0..1000).map(|_| dist.sample_count(&mut rng_a)).collect();
        let seq_b: Vec<u32> = (0..1000).map(|_| dist.sample_count(&mut rng_b)).collect();
        assert_eq!(seq_a, seq_b);
    }
}
