# DRS-Engine

**Dynamic Reinsurance Stochastic Modeling Engine** — a Monte Carlo simulation
engine for modeling risk transfer across layered reinsurance structures
(Quota Share, Risk Excess of Loss, Aggregate Excess of Loss) with a
configurable inuring (dependency) graph between contracts. See
[`spec.md`](spec.md) for the full functional specification.

The engine simulates claim frequency and severity, nets losses through an
arbitrary chain of reinsurance contracts, and reports gross/net loss
summary statistics, VaR/TVaR, Monte Carlo convergence, and a full per-claim
audit trail. It's implemented as a Rust workspace: a dependency-free
simulation library (`drs-core`) plus a CLI/TUI front end (`drs-cli`).

## Requirements

- **Rust** 1.75 or newer (stable toolchain), installed via
  [rustup](https://rustup.rs). Developed and tested against `rustc`/`cargo`
  1.96.
- No other system dependencies. All third-party crates are fetched from
  [crates.io](https://crates.io) on first build.

Check your toolchain:

```bash
rustc --version
cargo --version
```

## Install / Build

Clone the repository and build in release mode (a debug build works too, but
release mode is roughly 30–60x faster and is what the performance
requirements in the spec assume):

```bash
git clone <this-repo-url>
cd large-loss-RI-frequency-severity-model
cargo build --release
```

The compiled binary is at `target/release/drs`. You can either run it
directly or invoke it through Cargo (`cargo run --release -p drs-cli --`),
which will rebuild first if anything changed. Examples below use the
`cargo run` form so they work right after cloning; swap in
`./target/release/drs` if you've already built and prefer to skip Cargo's
up-to-date check.

## Quick Start

Run the example config included in `fixtures/`:

```bash
cargo run --release -p drs-cli -- run --config fixtures/spec_example.json
```

This simulates 100,000 iterations of the three-contract program from the
spec's §6 JSON example (Quota Share → Risk XOL → Aggregate XOL, fully
inuring) and prints:

```
Gross Mean:                 508583.37
Net Mean:                   377341.98
Gross Std Dev:              659681.53
Net Std Dev:                395976.32
VaR_0.95 :                1177072.42
TVaR_0.95 :               1515966.70
```

## CLI Reference

All commands take `--config <path>`, a JSON file matching the schema
described below.

### `run` — full simulation + summary metrics

```bash
drs run --config fixtures/spec_example.json \
  [--seed <u64>] \
  [--alpha 0.95] \
  [--format text|json]
```

- `--seed` overrides the seed baked into the config file, for reproducing or
  varying a run without editing the file.
- `--alpha` sets the VaR/TVaR quantile level (default `0.95`).
- `--format json` prints machine-readable output instead of the text table.

### `inspect` — per-claim gross-to-net waterfall

Drills into one simulated claim and shows exactly how much each contract in
the chain was charged and paid, including which prior contracts' recoveries
were netted out of its entering loss (the audit/lineage trail from the
spec's FR-4.2 and FR-5).

```bash
drs inspect --config fixtures/spec_example.json --claim-id 0 [--format text|json]
```

`--claim-id` is the claim's global 0-based index in iteration order (not the
iteration number). Run `bench` or `run` first if you need to know the total
claim count for a config.

### `sweep` — scenario grid search (no resampling)

Re-evaluates contract math and inuring flags over a grid of parameter
overrides against the *same* simulated raw claims (frequency/severity are
never redrawn), per the spec's FR-3.2 Scenario Sweeper.

```bash
drs sweep --config fixtures/spec_example.json \
  --grid fixtures/sweep_grid_example.json \
  [--alpha 0.95] [--format text|json]
```

The grid file is a JSON array of sweep points:

```json
[
  { "label": "base", "contract_overrides": [], "inuring_overrides": [] },
  {
    "label": "higher_ri2_attachment",
    "contract_overrides": [
      { "contract_index": 1, "attachment": 2000000.0 }
    ],
    "inuring_overrides": []
  },
  {
    "label": "no_ri3_inures_from_ri2",
    "contract_overrides": [],
    "inuring_overrides": [[[2, 1], 0]]
  }
]
```

- `contract_overrides[].contract_index` is the 0-based index into the base
  config's `contracts` array; `attachment`/`limit` are optional overrides
  (omit or set `null` to keep the base value). Quota Share contracts have no
  attachment/limit, so overrides targeting one are ignored.
- `inuring_overrides` is a list of `[[k, m], value]` entries overriding cell
  `I[k][m]` of the base inuring matrix (`value` is `0` or `1`).

### `bench` — timing / NFR-1 check

```bash
drs bench --config fixtures/perf_config.json
```

Prints iteration count, total simulated claims, contract count, and wall
time. The included `fixtures/perf_config.json` is calibrated to the spec's
performance NFR (100,000 iterations, 1M+ claims, 5 contracts, target < 2.0s
— on release builds this engine runs it in well under 100ms).

### `tui` — interactive dashboard

```bash
drs tui --config fixtures/spec_example.json [--seed <u64>]
```

Launches a full-screen terminal UI split into two panes:

- **Left:** a running-mean convergence chart for net retained loss (Monte
  Carlo convergence check, FR-4.3).
- **Right:** the gross-to-net waterfall table for the currently selected
  claim (FR-4.2).

Keybindings:

| Key | Action |
| --- | --- |
| `↓` / `j` | Next claim |
| `↑` / `k` | Previous claim |
| `Page Down` | Jump forward 20 claims |
| `Page Up` | Jump back 20 claims |
| `Home` | Jump to claim 0 |
| `q` / `Esc` | Quit |

The `tui` subcommand requires a real terminal (TTY) to attach to — it will
exit with an error if run with input/output redirected to a file or pipe, or
inside an environment without a TTY.

## Config File Schema

```json
{
  "simulation_config": {
    "iterations": 100000,
    "seed": 42
  },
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
}
```

- **`distributions.frequency.type`**: `poisson` (`params.lambda`),
  `negative_binomial` (`params.r`, `params.p`), or `empirical`
  (`params.values`, `params.weights` — parallel arrays defining a discrete
  distribution).
- **`distributions.severity.type`**: `lognormal` (`params.mu`,
  `params.sigma`), `pareto` (`params.scale`, `params.shape`), `weibull`
  (`params.scale`, `params.shape`), or `empirical` (same shape as above).
- **`contracts[].type`**: `QuotaShare` (`share`, in `(0, 1]`), `RiskXOL`
  (`attachment`, `limit`), or `AggregateXOL` (`attachment`, `limit`).
  `RiskXOL`/`AggregateXOL` accept an optional `reinstatements` object:
  ```json
  "reinstatements": { "count": 2, "premium_rate": 1.0 }
  ```
  which widens the contract's total annual capacity to `limit * (1 + count)`
  and reports the reinstatement premium consumed as a separate cost metric
  (it does not reduce the loss entering other contracts).
- **`inuring_matrix`**: a `K x K` strictly lower-triangular 0/1 matrix
  (`K` = number of contracts, in the same order as `contracts`).
  `inuring_matrix[k][m] = 1` means contract `m`'s payout is netted out of
  the loss entering contract `k` (only valid for `m < k`).

Malformed configs (wrong matrix shape, non-lower-triangular matrix, share
outside `(0, 1]`, duplicate contract ids, zero iterations, etc.) are
rejected with a descriptive error before any simulation runs.

## Running Tests

```bash
cargo test                          # full test suite (debug build, ~0.5s)
cargo test --release -- --ignored performance   # NFR-1 timing assertion
cargo bench -p drs-core             # criterion benchmark, tracks regressions
```

The performance test is `#[ignore]`d by default because it's only meaningful
against an optimized build — a debug build is roughly 30x slower and would
make the 2-second assertion flaky under a plain `cargo test`.

## Project Structure

```
crates/
├── drs-core/            # simulation library (no I/O/terminal dependencies)
│   ├── src/
│   │   ├── config.rs        # JSON config parsing & validation
│   │   ├── distributions.rs # frequency/severity distributions
│   │   ├── contracts.rs     # QS / Risk XOL / Agg XOL payout math
│   │   ├── inuring.rs       # K-stage netting/inuring engine
│   │   ├── simulate.rs      # orchestrates one full simulation run
│   │   ├── analytics.rs     # VaR/TVaR/convergence/summary stats
│   │   ├── lineage.rs       # per-claim gross-to-net audit trail
│   │   └── sweeper.rs       # scenario grid search (FR-3.2)
│   ├── benches/engine_bench.rs
│   └── tests/performance.rs
└── drs-cli/              # binary: CLI + TUI
    └── src/
        ├── main.rs, cli.rs, report.rs
        └── tui/              # ratatui convergence chart + waterfall view
fixtures/                 # example configs used by tests, docs, and benches
spec.md                   # functional specification
```

`drs-core` has no dependency on `drs-cli` and no terminal/CLI-specific
dependencies, so it can be reused directly (e.g. embedded in a future
service) without pulling in `ratatui`/`crossterm`/`clap`.
