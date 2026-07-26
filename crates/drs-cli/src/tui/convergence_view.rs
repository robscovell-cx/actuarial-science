use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::symbols;
use ratatui::widgets::{Axis, Block, Borders, Chart, Dataset, GraphType};
use ratatui::Frame;

/// Renders the running-mean-of-net-loss convergence chart (FR-4.3).
pub fn render(frame: &mut Frame, area: Rect, convergence: &[f64]) {
    let block = Block::default()
        .title("Convergence: Running Net Loss Mean (FR-4.3)")
        .borders(Borders::ALL);

    if convergence.is_empty() {
        frame.render_widget(block, area);
        return;
    }

    let points: Vec<(f64, f64)> = convergence
        .iter()
        .enumerate()
        .map(|(i, &v)| (i as f64, v))
        .collect();

    let min_y = convergence.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_y = convergence.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    // Guard against a degenerate (zero-height) y range so the chart always
    // has a visible span to draw against.
    let (min_y, max_y) = if (max_y - min_y).abs() < f64::EPSILON {
        (min_y - 1.0, max_y + 1.0)
    } else {
        (min_y, max_y)
    };

    let datasets = vec![Dataset::default()
        .name("net loss running mean")
        .marker(symbols::Marker::Braille)
        .graph_type(GraphType::Line)
        .style(Style::default().fg(Color::Cyan))
        .data(&points)];

    let chart = Chart::new(datasets)
        .block(block)
        .x_axis(
            Axis::default()
                .title("Iteration")
                .bounds([0.0, convergence.len() as f64]),
        )
        .y_axis(
            Axis::default()
                .title("Net Loss")
                .bounds([min_y, max_y])
                .labels(vec![format!("{min_y:.0}"), format!("{max_y:.0}")]),
        );

    frame.render_widget(chart, area);
}
