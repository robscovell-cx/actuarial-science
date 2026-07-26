# System Requirements & Functional Specification

**Project Name:** Dynamic Reinsurance Stochastic Modeling Engine (DRS-Engine)

**Document Version:** 1.0

**Target Audience:** Software Engineers, Actuarial Developers, Quantitative Engineers

---

## 1. System Overview

The **DRS-Engine** is a high-performance Monte Carlo simulation engine designed to model risk transfer across complex reinsurance structures. It simulates claim frequencies and severities, applies layered reinsurance contracts (Quota Share, Risk Excess of Loss, Aggregate Excess of Loss), and resolves multi-contract dependencies (Inuring logic) via a directed evaluation graph.

The system replaces legacy spreadsheet models with a scalable, auditable, and vectorized execution engine.

---

## 2. Core Mathematical & Domain Model

### 2.1 Simulation Generation

For each iteration $i \in \{1, \dots, M\}$:

1. **Frequency Simulation:** Draw total claim count $N_i \sim \mathcal{D}_{\text{freq}}(\theta_{\text{freq}})$, where $\mathcal{D}_{\text{freq}}$ can be Poisson, Negative Binomial, etc.
2. **Severity Simulation:** Generate individual claim amounts $X_{i,j}$ for $j \in \{1, \dots, N_i\}$ where $X_{i,j} \sim \mathcal{D}_{\text{sev}}(\theta_{\text{sev}})$.

### 2.2 Reinsurance Contract Functions

A contract $C_k$ takes an entering loss $L$ and calculates the reinsurer's payout $R_k(L)$:

* **Quota Share (QS):**

$$R_k(L) = c_k \cdot L \quad \text{where } c_k \in (0, 1]$$


* **Risk Excess of Loss (Risk XOL):**

$$R_k(L) = \min\left(\max(L - A_k, 0), L_k\right)$$



*(where $A_k$ is Attachment Point / Retention, and $L_k$ is Limit)*
* **Aggregate Excess of Loss (Agg XOL):**

$$R_k\left(\sum_{j} L_j\right) = \min\left(\max\left(\sum_{j} L_j - A_k^{\text{agg}}, 0\right), L_k^{\text{agg}}\right)$$



---

## 3. Dynamic Inuring Engine (Dependency Graph)

The core feature is the **Inuring Resolution Framework**. Rather than hardcoding calculation order, contracts are ordered sequentially $C_1, C_2, \dots, C_K$.

### 3.1 Inuring Matrix Configuration

The user specifies a boolean matrix $I \in \{0, 1\}^{K \times K}$:

* $I_{k, m} = 1$: Contract $m$ **inures to the benefit of** Contract $k$ ($m < k$). The payout of Contract $m$ reduces the loss entering Contract $k$.
* $I_{k, m} = 0$: Contract $m$ is ignored by Contract $k$ (Contract $k$ evaluates loss gross of Contract $m$).

### 3.2 Loss Netting Algorithm

For claim $j$ under Contract $k$:


$$L_{k, j} = X_j - \sum_{m < k} \left( I_{k, m} \cdot R_{m, j} \right)$$


Where $L_{k, j}$ is the subject loss entering Contract $k$.

---

## 4. Functional Requirements

### FR-1: Stochastic Parameterization

* **FR-1.1:** Support user-defined frequency distributions (Poisson, Negative Binomial, Empirical).
* **FR-1.2:** Support user-defined severity distributions (Lognormal, Pareto, Weibull, Empirical).
* **FR-1.3:** Allow fixed random seeding for exact simulation reproducibility.

### FR-2: Reinsurance Structure Definition

* **FR-2.1:** Enable dynamic instantiation of $K$ reinsurance contracts.
* **FR-2.2:** Support flexible contract parameter configuration:
* Type: `[QuotaShare, RiskXOL, AggregateXOL]`
* Ceded Share / Cession % ($c$)
* Attachment Points ($A$) and Limits ($L$)
* Reinstatement structures (optional parameter expansion)


* **FR-2.3:** Provide an $K \times K$ adjacency matrix interface (UI or API) to toggle inuring paths ($0$ or $1$).

### FR-3: Simulation Engine & Processing

* **FR-3.1 Execution Pipeline:**
1. Generate Frequency and Severities across $M$ iterations.
2. For each iteration, pass claims through the evaluated DAG of contracts.
3. Apply per-claim contracts (QS, Risk XOL).
4. Aggregate remaining losses and evaluate annual aggregate contracts (Agg XOL).


* **FR-3.2 Scenario Sweeper (Batch Optimizer):**
* Execute parametric grid searches across varying attachment points, limits, and inuring flags without re-simulating raw frequency/severity draws.



### FR-4: Output & Analytics

* **FR-4.1 Summary Metrics:** Calculate Gross vs Net Expected Loss, Variance, Standard Deviation, Value at Risk ($\text{VaR}_\alpha$), and Tail Value at Risk ($\text{TVaR}_\alpha$).
* **FR-4.2 Claim Inspection Mode:** Allow drill-down into specific individual simulation paths (e.g., $N_i = 3$) to output step-by-step gross-to-net waterfall logs for validation.
* **FR-4.3 Convergence Check:** Calculate running Net Means to verify Monte Carlo convergence.

---

## 5. Non-Functional Requirements

| Requirement | Specification |
| --- | --- |
| **Performance** | Execute 100,000 iterations ($1M+$ total simulated claims) across 5 contracts in $< 2.0$ seconds using vectorized compute operations. |
| **Scalability** | Compute logic decoupled from UI; engine deployable as a stateless microservice or multi-threaded C++/Rust/NumPy backend. |
| **Auditability** | Full lineage tracking: Every net loss figure must be traceable back to raw simulated claim IDs and applied inuring flags. |

---

## 6. Target Data Schema (JSON Spec Example)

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

> **Note on Implementation Architecture:** To maximize execution speed, the core calculation loop should avoid explicit conditional branching (`if/else`) inside simulation loops. Instead, utilize **matrix-based vectorization** or **just-in-time (JIT) compilation** (e.g., Numba, PyTorch, C++) to execute the inuring calculations across all claims in parallel.
