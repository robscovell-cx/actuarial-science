use ratatui::layout::{Constraint, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, Cell, Row, Table};
use ratatui::Frame;

use super::app::App;

/// Renders the current claim's gross-to-net waterfall (FR-4.2 claim
/// inspection), reconstructed via `drs_core::lineage::trace_claim`.
pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let Some(trace) = app.current_trace() else {
        let block = Block::default()
            .title("Claim Waterfall")
            .borders(Borders::ALL);
        frame.render_widget(block, area);
        return;
    };

    let title = format!(
        "Claim {}/{} | iter {} | gross {:.2} | net {:.2} | \u{2191}/\u{2193} or j/k, PgUp/PgDn, q to quit",
        trace.claim_id,
        app.output.total_claims().saturating_sub(1),
        trace.claim_iter_id,
        trace.gross_loss,
        trace.net_loss,
    );
    let block = Block::default().title(title).borders(Borders::ALL);

    let header = Row::new(vec!["Contract", "Loss In", "Payout Out", "Inures From"])
        .style(Style::default().add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = trace
        .steps
        .iter()
        .map(|step| {
            let inures_from: Vec<String> = step
                .inuring_applied
                .iter()
                .enumerate()
                .filter(|(_, &applied)| applied)
                .map(|(m, _)| trace.steps[m].contract_id.clone())
                .collect();
            Row::new(vec![
                Cell::from(step.contract_id.clone()),
                Cell::from(format!("{:.2}", step.subject_loss_in)),
                Cell::from(format!("{:.2}", step.payout_out)),
                Cell::from(if inures_from.is_empty() {
                    "-".to_string()
                } else {
                    inures_from.join(", ")
                }),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(10),
        Constraint::Length(16),
        Constraint::Length(16),
        Constraint::Min(10),
    ];
    let table = Table::new(rows, widths).header(header).block(block);
    frame.render_widget(table, area);
}
