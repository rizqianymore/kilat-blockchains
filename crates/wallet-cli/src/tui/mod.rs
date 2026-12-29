mod state;
mod views;

use std::io;
use std::time::{Duration, Instant};

use chain_core::{format_amount, Keypair, COIN_TICKER};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::client::RpcClient;
use state::{SendField, Tab, TuiState, AUTO_REFRESH_SECS};

pub async fn run_tui(
    client: &RpcClient,
    address: String,
    keypair: Option<Keypair>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiState::new(address, keypair);
    app.refresh(client).await;

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = event_loop(&mut terminal, &mut app, client).await;

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    res
}

async fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut TuiState,
    client: &RpcClient,
) -> Result<(), Box<dyn std::error::Error>> {
    loop {
        if app.last_refresh.elapsed() >= Duration::from_secs(AUTO_REFRESH_SECS) {
            app.refresh(client).await;
        }
        terminal.draw(|f| views::draw_ui(f, app))?;

        if event::poll(Duration::from_millis(250))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                match key.code {
                    KeyCode::Esc => break,
                    KeyCode::Char('q') if app.tab != Tab::Send => break,
                    KeyCode::Tab => app.tab = app.tab.next(),
                    KeyCode::Char('r') if app.tab != Tab::Send => app.refresh(client).await,
                    KeyCode::Char('m') if app.tab != Tab::Send => {
                        let started = Instant::now();
                        match client.mine().await {
                            Ok(res) => {
                                let ms = started.elapsed().as_millis();
                                app.refresh(client).await;
                                app.message = format!(
                                    "Produced #{} in {ms}ms ({} tx, +{} {COIN_TICKER} to proposer)",
                                    res.height,
                                    res.tx_count,
                                    format_amount(res.reward)
                                );
                            }
                            Err(e) => app.message = format!("Mine failed: {e}"),
                        }
                    }
                    KeyCode::Up if app.tab == Tab::Send => {
                        app.active_field = match app.active_field {
                            SendField::To => SendField::Fee,
                            SendField::Amount => SendField::To,
                            SendField::Fee => SendField::Amount,
                        };
                    }
                    KeyCode::Down if app.tab == Tab::Send => {
                        app.active_field = match app.active_field {
                            SendField::To => SendField::Amount,
                            SendField::Amount => SendField::Fee,
                            SendField::Fee => SendField::To,
                        };
                    }
                    KeyCode::Backspace if app.tab == Tab::Send => {
                        let target = match app.active_field {
                            SendField::To => &mut app.to_input,
                            SendField::Amount => &mut app.amount_input,
                            SendField::Fee => &mut app.fee_input,
                        };
                        target.pop();
                    }
                    KeyCode::Char(c) if app.tab == Tab::Send => {
                        let target = match app.active_field {
                            SendField::To => &mut app.to_input,
                            SendField::Amount => &mut app.amount_input,
                            SendField::Fee => &mut app.fee_input,
                        };
                        target.push(c);
                    }
                    KeyCode::Enter if app.tab == Tab::Send => app.submit_send(client).await,
                    _ => {}
                }
            }
        }
    }
    Ok(())
}
