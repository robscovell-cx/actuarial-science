// Hardcoded copies of numbers from this repo's own fixtures/spec_example.json
// and two contrasting scenarios — deliberately not imported from the Rust
// fixtures directory, to keep the JS app's build fully decoupled from Cargo.

export const presets = [
  {
    name: 'Textbook Example',
    description: "The DRS-Engine's own worked example from fixtures/spec_example.json.",
    frequency: { type: 'poisson', lambda: 2.5 },
    severity: { type: 'lognormal', mu: 11.5, sigma: 1.2 },
    layers: [
      { id: 'RI_1', type: 'QuotaShare', share: 0.2 },
      { id: 'RI_2', type: 'RiskXOL', attachment: 1_000_000, limit: 4_000_000 },
      { id: 'RI_3', type: 'AggregateXOL', attachment: 5_000_000, limit: 10_000_000 },
    ],
  },
  {
    name: 'Catastrophe-Heavy',
    description: 'Rare but enormous claims (heavy Pareto tail) — the kind of risk reinsurance exists for.',
    frequency: { type: 'poisson', lambda: 0.8 },
    severity: { type: 'pareto', scale: 500_000, shape: 1.8 },
    layers: [
      { id: 'RI_1', type: 'RiskXOL', attachment: 2_000_000, limit: 8_000_000 },
      { id: 'RI_2', type: 'AggregateXOL', attachment: 3_000_000, limit: 15_000_000 },
    ],
  },
  {
    name: 'High-Frequency, Low-Severity',
    description: 'Lots of small claims — a Quota Share alone does most of the work here.',
    frequency: { type: 'negative_binomial', r: 8, p: 0.4 },
    severity: { type: 'lognormal', mu: 9.5, sigma: 0.6 },
    layers: [{ id: 'RI_1', type: 'QuotaShare', share: 0.35 }],
  },
]
