use std::collections::HashSet;
use std::path::Path;

use ndarray::Array2;
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("simulation_config.iterations must be > 0")]
    InvalidIterations,
    #[error("inuring_matrix must be square: expected {expected}x{expected}, got {rows}x{cols}")]
    MatrixNotSquare {
        expected: usize,
        rows: usize,
        cols: usize,
    },
    #[error("inuring_matrix size ({matrix_size}) must equal contract count ({contract_count})")]
    MatrixSizeMismatch {
        matrix_size: usize,
        contract_count: usize,
    },
    #[error("inuring_matrix values must be 0 or 1, found {value} at [{row}][{col}]")]
    InvalidMatrixValue { row: usize, col: usize, value: u8 },
    #[error(
        "inuring_matrix must be strictly lower triangular (contract k can only inure from m < k): I[{k}][{m}] = 1 is not allowed"
    )]
    NotStrictlyLowerTriangular { k: usize, m: usize },
    #[error("contract `{id}`: QuotaShare share must be in (0, 1], got {share}")]
    InvalidShare { id: String, share: f64 },
    #[error("contract `{id}`: attachment must be >= 0, got {attachment}")]
    InvalidAttachment { id: String, attachment: f64 },
    #[error("contract `{id}`: limit must be > 0, got {limit}")]
    InvalidLimit { id: String, limit: f64 },
    #[error(
        "contract `{id}`: reinstatement count must be >= 0 (got {count}) and premium_rate must be >= 0 (got {premium_rate})"
    )]
    InvalidReinstatement {
        id: String,
        count: u32,
        premium_rate: f64,
    },
    #[error("duplicate contract id `{0}`")]
    DuplicateContractId(String),
    #[error("contracts list must not be empty")]
    NoContracts,
    #[error("failed to parse config JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("failed to read config file: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SimulationConfig {
    pub iterations: u32,
    pub seed: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PoissonParams {
    pub lambda: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NegativeBinomialParams {
    /// Dispersion / number-of-successes parameter (r > 0, need not be an integer).
    pub r: f64,
    /// Success probability in (0, 1).
    pub p: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EmpiricalParams {
    pub values: Vec<f64>,
    pub weights: Vec<f64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", content = "params", rename_all = "snake_case")]
pub enum FrequencyConfig {
    Poisson(PoissonParams),
    NegativeBinomial(NegativeBinomialParams),
    Empirical(EmpiricalParams),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LognormalParams {
    pub mu: f64,
    pub sigma: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ParetoParams {
    pub scale: f64,
    pub shape: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WeibullParams {
    pub scale: f64,
    pub shape: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", content = "params", rename_all = "snake_case")]
pub enum SeverityConfig {
    Lognormal(LognormalParams),
    Pareto(ParetoParams),
    Weibull(WeibullParams),
    Empirical(EmpiricalParams),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DistributionsConfig {
    pub frequency: FrequencyConfig,
    pub severity: SeverityConfig,
}

/// Reinstatement terms for Risk XOL / Aggregate XOL contracts: `count` additional
/// limit tranches beyond the first, each costing `premium_rate` (as a fraction of
/// the limit reinstated) as a separate, non-netting cost metric.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ReinstatementTerms {
    pub count: u32,
    #[serde(default)]
    pub premium_rate: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type")]
pub enum ContractType {
    QuotaShare {
        share: f64,
    },
    RiskXOL {
        attachment: f64,
        limit: f64,
        #[serde(default)]
        reinstatements: Option<ReinstatementTerms>,
    },
    AggregateXOL {
        attachment: f64,
        limit: f64,
        #[serde(default)]
        reinstatements: Option<ReinstatementTerms>,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ContractConfig {
    pub id: String,
    #[serde(flatten)]
    pub contract: ContractType,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RootConfig {
    pub simulation_config: SimulationConfig,
    pub distributions: DistributionsConfig,
    pub contracts: Vec<ContractConfig>,
    pub inuring_matrix: Vec<Vec<u8>>,
}

impl RootConfig {
    pub fn from_json_str(s: &str) -> Result<Self, ConfigError> {
        let config: RootConfig = serde_json::from_str(s)?;
        config.validate()?;
        Ok(config)
    }

    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let contents = std::fs::read_to_string(path)?;
        Self::from_json_str(&contents)
    }

    pub fn num_contracts(&self) -> usize {
        self.contracts.len()
    }

    /// The inuring matrix converted to a dense f64 ndarray for use as the linear
    /// operator in the netting recurrence (see `inuring.rs`).
    pub fn inuring_matrix_f64(&self) -> Array2<f64> {
        let k = self.inuring_matrix.len();
        let mut arr = Array2::zeros((k, k));
        for (row_idx, row) in self.inuring_matrix.iter().enumerate() {
            for (col_idx, &value) in row.iter().enumerate() {
                arr[[row_idx, col_idx]] = value as f64;
            }
        }
        arr
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.simulation_config.iterations == 0 {
            return Err(ConfigError::InvalidIterations);
        }

        if self.contracts.is_empty() {
            return Err(ConfigError::NoContracts);
        }

        let mut seen_ids = HashSet::with_capacity(self.contracts.len());
        for contract in &self.contracts {
            if !seen_ids.insert(contract.id.clone()) {
                return Err(ConfigError::DuplicateContractId(contract.id.clone()));
            }
            validate_contract(contract)?;
        }

        let k = self.contracts.len();
        let rows = self.inuring_matrix.len();
        if rows != k {
            return Err(ConfigError::MatrixSizeMismatch {
                matrix_size: rows,
                contract_count: k,
            });
        }
        for (row_idx, row) in self.inuring_matrix.iter().enumerate() {
            if row.len() != k {
                return Err(ConfigError::MatrixNotSquare {
                    expected: k,
                    rows,
                    cols: row.len(),
                });
            }
            for (col_idx, &value) in row.iter().enumerate() {
                if value > 1 {
                    return Err(ConfigError::InvalidMatrixValue {
                        row: row_idx,
                        col: col_idx,
                        value,
                    });
                }
                if col_idx >= row_idx && value != 0 {
                    return Err(ConfigError::NotStrictlyLowerTriangular {
                        k: row_idx,
                        m: col_idx,
                    });
                }
            }
        }

        Ok(())
    }
}

fn validate_contract(contract: &ContractConfig) -> Result<(), ConfigError> {
    match &contract.contract {
        ContractType::QuotaShare { share } => {
            if !(*share > 0.0 && *share <= 1.0) {
                return Err(ConfigError::InvalidShare {
                    id: contract.id.clone(),
                    share: *share,
                });
            }
        }
        ContractType::RiskXOL {
            attachment,
            limit,
            reinstatements,
        }
        | ContractType::AggregateXOL {
            attachment,
            limit,
            reinstatements,
        } => {
            if *attachment < 0.0 {
                return Err(ConfigError::InvalidAttachment {
                    id: contract.id.clone(),
                    attachment: *attachment,
                });
            }
            if *limit <= 0.0 {
                return Err(ConfigError::InvalidLimit {
                    id: contract.id.clone(),
                    limit: *limit,
                });
            }
            if let Some(terms) = reinstatements {
                if terms.premium_rate < 0.0 {
                    return Err(ConfigError::InvalidReinstatement {
                        id: contract.id.clone(),
                        count: terms.count,
                        premium_rate: terms.premium_rate,
                    });
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec_example_json() -> &'static str {
        r#"{
            "simulation_config": { "iterations": 100000, "seed": 42 },
            "distributions": {
                "frequency": { "type": "poisson", "params": { "lambda": 2.5 } },
                "severity": { "type": "lognormal", "params": { "mu": 11.5, "sigma": 1.2 } }
            },
            "contracts": [
                { "id": "RI_1", "type": "QuotaShare", "share": 0.20 },
                { "id": "RI_2", "type": "RiskXOL", "attachment": 1000000, "limit": 4000000 },
                { "id": "RI_3", "type": "AggregateXOL", "attachment": 5000000, "limit": 10000000 }
            ],
            "inuring_matrix": [
                [0, 0, 0],
                [1, 0, 0],
                [1, 1, 0]
            ]
        }"#
    }

    #[test]
    fn parses_spec_example() {
        let config = RootConfig::from_json_str(spec_example_json()).expect("should parse & validate");
        assert_eq!(config.num_contracts(), 3);
        assert_eq!(config.simulation_config.iterations, 100_000);
        assert_eq!(config.simulation_config.seed, 42);
        match &config.contracts[0].contract {
            ContractType::QuotaShare { share } => assert_eq!(*share, 0.20),
            _ => panic!("expected QuotaShare"),
        }
    }

    #[test]
    fn inuring_matrix_converts_to_f64() {
        let config = RootConfig::from_json_str(spec_example_json()).unwrap();
        let m = config.inuring_matrix_f64();
        assert_eq!(m.shape(), &[3, 3]);
        assert_eq!(m[[1, 0]], 1.0);
        assert_eq!(m[[2, 0]], 1.0);
        assert_eq!(m[[2, 1]], 1.0);
        assert_eq!(m[[0, 0]], 0.0);
    }

    #[test]
    fn rejects_zero_iterations() {
        let json = spec_example_json().replace("\"iterations\": 100000", "\"iterations\": 0");
        let err = RootConfig::from_json_str(&json).unwrap_err();
        assert!(matches!(err, ConfigError::InvalidIterations));
    }

    #[test]
    fn rejects_quota_share_out_of_range() {
        let json = spec_example_json().replace("\"share\": 0.20", "\"share\": 1.5");
        let err = RootConfig::from_json_str(&json).unwrap_err();
        assert!(matches!(err, ConfigError::InvalidShare { .. }));
    }

    #[test]
    fn rejects_non_strictly_lower_triangular_matrix() {
        let json = spec_example_json().replace(
            "[0, 0, 0],\n                [1, 0, 0],\n                [1, 1, 0]",
            "[0, 0, 1],\n                [1, 0, 0],\n                [1, 1, 0]",
        );
        let err = RootConfig::from_json_str(&json).unwrap_err();
        assert!(matches!(err, ConfigError::NotStrictlyLowerTriangular { .. }));
    }

    #[test]
    fn rejects_duplicate_contract_ids() {
        let json = spec_example_json().replace("\"id\": \"RI_2\"", "\"id\": \"RI_1\"");
        let err = RootConfig::from_json_str(&json).unwrap_err();
        assert!(matches!(err, ConfigError::DuplicateContractId(_)));
    }

    #[test]
    fn accepts_reinstatement_terms() {
        let json = r#"{
            "simulation_config": { "iterations": 100, "seed": 1 },
            "distributions": {
                "frequency": { "type": "poisson", "params": { "lambda": 1.0 } },
                "severity": { "type": "lognormal", "params": { "mu": 10.0, "sigma": 1.0 } }
            },
            "contracts": [
                { "id": "RI_1", "type": "RiskXOL", "attachment": 100000, "limit": 500000,
                  "reinstatements": { "count": 2, "premium_rate": 1.0 } }
            ],
            "inuring_matrix": [[0]]
        }"#;
        let config = RootConfig::from_json_str(json).expect("should parse");
        match &config.contracts[0].contract {
            ContractType::RiskXOL { reinstatements, .. } => {
                let terms = reinstatements.as_ref().expect("reinstatements present");
                assert_eq!(terms.count, 2);
                assert_eq!(terms.premium_rate, 1.0);
            }
            _ => panic!("expected RiskXOL"),
        }
    }
}
