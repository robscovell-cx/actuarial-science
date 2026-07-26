use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(
    name = "drs",
    about = "DRS-Engine: Dynamic Reinsurance Stochastic Modeling Engine"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Run a full simulation and print summary metrics (FR-4.1).
    Run {
        /// Path to the simulation config JSON (see spec §6 for the schema).
        #[arg(long)]
        config: PathBuf,
        /// Override the config's seed for this run.
        #[arg(long)]
        seed: Option<u64>,
        /// Quantile level for VaR/TVaR, e.g. 0.95.
        #[arg(long, default_value_t = 0.95)]
        alpha: f64,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Drill down into a specific claim's gross-to-net waterfall (FR-4.2).
    Inspect {
        #[arg(long)]
        config: PathBuf,
        /// The claim's global index (0-based, in iteration order) to trace.
        #[arg(long)]
        claim_id: u64,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Time a full simulation run (NFR-1 performance verification helper).
    Bench {
        #[arg(long)]
        config: PathBuf,
    },
    /// Run a parametric grid search over contract params/inuring flags
    /// without resampling frequency/severity (FR-3.2).
    Sweep {
        #[arg(long)]
        config: PathBuf,
        /// Path to a JSON array of grid points (see `SweepPoint`).
        #[arg(long)]
        grid: PathBuf,
        #[arg(long, default_value_t = 0.95)]
        alpha: f64,
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        format: OutputFormat,
    },
    /// Launch the interactive TUI: convergence chart + claim waterfall
    /// drill-down (FR-4.2 / FR-4.3).
    Tui {
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        seed: Option<u64>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum OutputFormat {
    Text,
    Json,
}
