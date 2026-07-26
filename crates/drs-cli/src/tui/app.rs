use std::io;
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use drs_core::analytics::net_convergence_series;
use drs_core::lineage::{trace_claim, ClaimTrace};
use drs_core::SimulationOutput;
use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::Terminal;

use super::{convergence_view, waterfall_view};

/// TUI state: the completed simulation output (presentation reuses
/// `drs-core`'s analytics/lineage directly -- no simulation logic lives
/// here), a precomputed convergence series (FR-4.3), and which claim is
/// currently drilled into (FR-4.2).
pub struct App {
    pub output: SimulationOutput,
    pub convergence: Vec<f64>,
    pub current_claim_id: u64,
}

impl App {
    pub fn new(output: SimulationOutput) -> Self {
        let convergence = net_convergence_series(&output).to_vec();
        Self {
            output,
            convergence,
            current_claim_id: 0,
        }
    }

    pub fn current_trace(&self) -> Option<ClaimTrace> {
        trace_claim(&self.output, self.current_claim_id)
    }

    pub fn next_claim(&mut self) {
        let max_id = self.output.total_claims().saturating_sub(1) as u64;
        if self.current_claim_id < max_id {
            self.current_claim_id += 1;
        }
    }

    pub fn prev_claim(&mut self) {
        self.current_claim_id = self.current_claim_id.saturating_sub(1);
    }

    pub fn jump_to_claim(&mut self, claim_id: u64) {
        let max_id = self.output.total_claims().saturating_sub(1) as u64;
        self.current_claim_id = claim_id.min(max_id);
    }
}

/// Launches the interactive TUI: a convergence chart alongside a
/// claim-waterfall drill-down, navigable with the arrow keys / j,k, `q` to
/// quit.
pub fn run_tui(output: SimulationOutput) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(output);
    let run_result = event_loop(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    run_result
}

fn event_loop<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> Result<()> {
    loop {
        terminal.draw(|frame| {
            let chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
                .split(frame.area());
            convergence_view::render(frame, chunks[0], &app.convergence);
            waterfall_view::render(frame, chunks[1], app);
        })?;

        if event::poll(Duration::from_millis(250))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => break,
                        KeyCode::Down | KeyCode::Char('j') => app.next_claim(),
                        KeyCode::Up | KeyCode::Char('k') => app.prev_claim(),
                        KeyCode::PageDown => {
                            for _ in 0..20 {
                                app.next_claim();
                            }
                        }
                        KeyCode::PageUp => {
                            for _ in 0..20 {
                                app.prev_claim();
                            }
                        }
                        KeyCode::Home => app.jump_to_claim(0),
                        _ => {}
                    }
                }
            }
        }
    }
    Ok(())
}
