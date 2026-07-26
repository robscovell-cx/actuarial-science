use anyhow::Result;
use drs_core::lineage::ClaimTrace;
use drs_core::sweeper::SweepResult;
use drs_core::SummaryMetrics;

pub fn format_summary_text(metrics: &SummaryMetrics) -> String {
    format!(
        "Gross Mean:        {:>18.2}\n\
         Net Mean:          {:>18.2}\n\
         Gross Std Dev:     {:>18.2}\n\
         Net Std Dev:       {:>18.2}\n\
         VaR_{:<5.2}:        {:>18.2}\n\
         TVaR_{:<5.2}:       {:>18.2}\n",
        metrics.gross_mean,
        metrics.net_mean,
        metrics.gross_std_dev,
        metrics.net_std_dev,
        metrics.alpha,
        metrics.var_alpha,
        metrics.alpha,
        metrics.tvar_alpha,
    )
}

pub fn format_summary_json(metrics: &SummaryMetrics) -> Result<String> {
    Ok(serde_json::to_string_pretty(metrics)?)
}

pub fn format_trace_text(trace: &ClaimTrace) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "Claim {} (iteration {})\nGross Loss: {:.2}\n\n",
        trace.claim_id, trace.claim_iter_id, trace.gross_loss
    ));
    out.push_str(&format!(
        "{:<10} {:>16} {:>16}  {}\n",
        "Contract", "Subject Loss In", "Payout Out", "Inures From"
    ));
    for step in &trace.steps {
        let inures_from: Vec<String> = step
            .inuring_applied
            .iter()
            .enumerate()
            .filter(|(_, &applied)| applied)
            .map(|(idx, _)| trace.steps[idx].contract_id.clone())
            .collect();
        out.push_str(&format!(
            "{:<10} {:>16.2} {:>16.2}  {}\n",
            step.contract_id,
            step.subject_loss_in,
            step.payout_out,
            if inures_from.is_empty() {
                "-".to_string()
            } else {
                inures_from.join(", ")
            }
        ));
    }
    out.push_str(&format!("\nNet Retained Loss: {:.2}\n", trace.net_loss));
    out
}

pub fn format_trace_json(trace: &ClaimTrace) -> Result<String> {
    Ok(serde_json::to_string_pretty(trace)?)
}

pub fn format_sweep_text(results: &[SweepResult]) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{:<24} {:>16} {:>16} {:>16} {:>16}\n",
        "Label", "Gross Mean", "Net Mean", "VaR", "TVaR"
    ));
    for result in results {
        out.push_str(&format!(
            "{:<24} {:>16.2} {:>16.2} {:>16.2} {:>16.2}\n",
            result.label,
            result.metrics.gross_mean,
            result.metrics.net_mean,
            result.metrics.var_alpha,
            result.metrics.tvar_alpha,
        ));
    }
    out
}

pub fn format_sweep_json(results: &[SweepResult]) -> Result<String> {
    Ok(serde_json::to_string_pretty(results)?)
}
