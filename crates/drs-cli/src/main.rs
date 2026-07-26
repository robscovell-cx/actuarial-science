mod cli;
mod report;
mod tui;

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use clap::Parser;
use drs_core::analytics::compute_summary_metrics;
use drs_core::lineage::trace_claim;
use drs_core::sweeper::{run_sweep, SweepPoint};
use drs_core::{run_simulation, RootConfig};

use cli::{Cli, Command, OutputFormat};

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Run {
            config,
            seed,
            alpha,
            format,
        } => run_command(&config, seed, alpha, format),
        Command::Inspect {
            config,
            claim_id,
            format,
        } => inspect_command(&config, claim_id, format),
        Command::Bench { config } => bench_command(&config),
        Command::Sweep {
            config,
            grid,
            alpha,
            format,
        } => sweep_command(&config, &grid, alpha, format),
        Command::Tui { config, seed } => tui_command(&config, seed),
    }
}

fn load_config(path: &Path, seed_override: Option<u64>) -> Result<RootConfig> {
    let mut config = RootConfig::from_file(path)
        .with_context(|| format!("failed to load config from {}", path.display()))?;
    if let Some(seed) = seed_override {
        config.simulation_config.seed = seed;
    }
    Ok(config)
}

fn run_command(
    config_path: &PathBuf,
    seed: Option<u64>,
    alpha: f64,
    format: OutputFormat,
) -> Result<()> {
    let config = load_config(config_path, seed)?;
    let output = run_simulation(&config).context("simulation failed")?;
    let metrics = compute_summary_metrics(&output, alpha);
    match format {
        OutputFormat::Text => print!("{}", report::format_summary_text(&metrics)),
        OutputFormat::Json => println!("{}", report::format_summary_json(&metrics)?),
    }
    Ok(())
}

fn inspect_command(config_path: &PathBuf, claim_id: u64, format: OutputFormat) -> Result<()> {
    let config = load_config(config_path, None)?;
    let output = run_simulation(&config).context("simulation failed")?;
    let trace = trace_claim(&output, claim_id).ok_or_else(|| {
        anyhow::anyhow!(
            "claim_id {} out of range (total simulated claims: {})",
            claim_id,
            output.total_claims()
        )
    })?;
    match format {
        OutputFormat::Text => print!("{}", report::format_trace_text(&trace)),
        OutputFormat::Json => println!("{}", report::format_trace_json(&trace)?),
    }
    Ok(())
}

fn sweep_command(
    config_path: &PathBuf,
    grid_path: &PathBuf,
    alpha: f64,
    format: OutputFormat,
) -> Result<()> {
    let config = load_config(config_path, None)?;
    let base = run_simulation(&config).context("base simulation failed")?;

    let grid_json = std::fs::read_to_string(grid_path)
        .with_context(|| format!("failed to read grid file {}", grid_path.display()))?;
    let grid: Vec<SweepPoint> = serde_json::from_str(&grid_json)
        .with_context(|| format!("failed to parse grid file {}", grid_path.display()))?;

    let results = run_sweep(&base, &grid, alpha);
    match format {
        OutputFormat::Text => print!("{}", report::format_sweep_text(&results)),
        OutputFormat::Json => println!("{}", report::format_sweep_json(&results)?),
    }
    Ok(())
}

fn tui_command(config_path: &PathBuf, seed: Option<u64>) -> Result<()> {
    let config = load_config(config_path, seed)?;
    let output = run_simulation(&config).context("simulation failed")?;
    tui::run_tui(output)
}

fn bench_command(config_path: &PathBuf) -> Result<()> {
    let config = load_config(config_path, None)?;
    let start = Instant::now();
    let output = run_simulation(&config).context("simulation failed")?;
    let elapsed = start.elapsed();
    println!(
        "Simulated {} iterations, {} total claims, {} contracts in {:.3}s",
        output.num_iterations,
        output.total_claims(),
        output.num_contracts(),
        elapsed.as_secs_f64()
    );
    Ok(())
}
