use std::time::Instant;

use drs_core::config::RootConfig;
use drs_core::simulate::run_simulation;

/// NFR-1: 100,000 iterations (1M+ total simulated claims) across 5 contracts
/// in < 2.0 seconds. This is `#[ignore]`d by default because the threshold is
/// only meaningful for an optimized build (`cargo test --release -- --ignored
/// performance`) -- a debug build is roughly 30x slower on this workload and
/// would make the assertion a false negative / flaky under normal `cargo
/// test`. Measured margin on this dev machine: ~0.07s in `--release`, i.e.
/// ~30x headroom under the 2.0s bar (see `crates/drs-core/benches/engine_bench.rs`
/// for the tracked criterion benchmark used to watch for regressions).
#[test]
#[ignore = "run with --release to get a meaningful timing (debug builds are far slower)"]
fn hits_nfr1_performance_target_in_release_mode() {
    let json = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/perf_config.json"
    ))
    .unwrap();
    let config = RootConfig::from_json_str(&json).unwrap();

    let start = Instant::now();
    let output = run_simulation(&config).unwrap();
    let elapsed = start.elapsed();

    assert!(
        output.total_claims() >= 1_000_000,
        "fixture should exercise 1M+ claims, got {}",
        output.total_claims()
    );
    assert_eq!(output.num_contracts(), 5);
    assert!(
        elapsed.as_secs_f64() < 2.0,
        "expected < 2.0s in release mode, took {:.3}s",
        elapsed.as_secs_f64()
    );
}
