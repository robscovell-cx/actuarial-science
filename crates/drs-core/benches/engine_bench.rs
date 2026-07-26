use criterion::{black_box, criterion_group, criterion_main, Criterion};
use drs_core::config::RootConfig;
use drs_core::simulate::run_simulation;

fn perf_config() -> RootConfig {
    let json = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/perf_config.json"
    ))
    .expect("perf_config.json fixture should exist");
    RootConfig::from_json_str(&json).expect("perf_config.json should be valid")
}

/// NFR-1: 100,000 iterations / 1M+ claims / 5 contracts in < 2.0s. The fixture
/// (lambda=10.5) yields ~1.05M claims at 100k iterations.
fn bench_full_pipeline(c: &mut Criterion) {
    let config = perf_config();
    let mut group = c.benchmark_group("full_simulation");
    group.sample_size(10);
    group.bench_function("100k_iterations_1m_claims_5_contracts", |b| {
        b.iter(|| run_simulation(black_box(&config)).unwrap())
    });
    group.finish();
}

criterion_group!(benches, bench_full_pipeline);
criterion_main!(benches);
