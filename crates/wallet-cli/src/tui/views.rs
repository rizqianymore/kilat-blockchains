use chain_core::{format_amount, COIN_TICKER};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Cell, Paragraph, Row, Table, Tabs, Wrap};
use ratatui::Frame;

use super::state::{SendField, Tab, TuiState};

pub fn draw_ui(f: &mut Frame, app: &TuiState) {
    let area = f.area();
    let is_narrow = area.width < 100;
    let is_short = area.height < 28;
    let bottom_height = if is_short { 8 } else { 11 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(3),
            Constraint::Length(bottom_height),
        ])
        .split(area);

    draw_header(f, app, chunks[0]);

    let mid = if is_narrow {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(chunks[1])
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(chunks[1])
    };

    draw_wallet_panel(f, app, mid[0]);
    draw_qr_panel(f, app, mid[1]);
    draw_tabs(f, app, chunks[2]);

    match app.tab {
        Tab::History => draw_history_tab(f, app, chunks[3]),
        Tab::Send => draw_send_tab(f, app, chunks[3]),
        Tab::Blocks => draw_blocks_tab(f, app, chunks[3]),
        Tab::Mining => draw_mining_tab(f, app, chunks[3]),
    }
}

fn draw_header(f: &mut Frame, app: &TuiState, area: Rect) {
    let status_pill = if app.status.is_some() {
        Span::styled(
            " ● ONLINE ",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            " ● OFFLINE ",
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        )
    };
    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " KILAT WALLET ",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
        status_pill,
        Span::styled(
            format!(" | {} ", app.message),
            Style::default().fg(Color::Gray),
        ),
    ]))
    .wrap(Wrap { trim: true })
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::DarkGray)),
    );
    f.render_widget(header, area);
}

fn draw_wallet_panel(f: &mut Frame, app: &TuiState, area: Rect) {
    let bal_str = app
        .balance
        .as_ref()
        .map(|b| format!("{} {COIN_TICKER}", format_amount(b.balance)))
        .unwrap_or_else(|| "unavailable".into());
    let nonce_str = app
        .balance
        .as_ref()
        .map(|b| b.nonce.to_string())
        .unwrap_or_else(|| "-".into());
    let (node_line, height_line) = match &app.status {
        Some(s) => (
            format!("Node    : {} ({})", s.node_id, s.chain_id),
            format!("Height  : {}  |  Mempool: {}", s.tip_height, s.mempool_size),
        ),
        None => ("Node    : offline".to_string(), "Height  : -".to_string()),
    };
    let (supply_line, reward_line) = match &app.supply {
        Some(s) => (
            format!(
                "Supply  : {} / {} {COIN_TICKER}",
                s.circulating_formatted,
                format_amount(s.max_supply)
            ),
            format!(
                "Reward  : {} {COIN_TICKER} / block",
                format_amount(s.next_block_reward)
            ),
        ),
        None => ("Supply  : -".to_string(), "Reward  : -".to_string()),
    };
    let mode_line = if app.keypair.is_some() {
        "Mode    : Unlocked (Send enabled)"
    } else {
        "Mode    : Read-only"
    };

    let info = Paragraph::new(vec![
        Line::from(vec![
            Span::styled("Address : ", Style::default().fg(Color::Cyan)),
            Span::raw(&app.address),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("Balance : ", Style::default().fg(Color::Cyan)),
            Span::styled(
                bal_str,
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("Nonce   : ", Style::default().fg(Color::Cyan)),
            Span::raw(nonce_str),
        ]),
        Line::from(""),
        Line::from(node_line),
        Line::from(height_line),
        Line::from(supply_line),
        Line::from(reward_line),
        Line::from(Span::styled(
            mode_line,
            Style::default().fg(if app.keypair.is_some() {
                Color::Green
            } else {
                Color::DarkGray
            }),
        )),
    ])
    .wrap(Wrap { trim: false })
    .block(
        Block::default()
            .title(" Wallet & Node ")
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::Cyan)),
    );
    f.render_widget(info, area);
}

fn draw_qr_panel(f: &mut Frame, app: &TuiState, area: Rect) {
    let qr_lines = app.qr_text.lines().count() as u16;
    let qr_cols = app
        .qr_text
        .lines()
        .next()
        .map(|l| l.chars().count() as u16)
        .unwrap_or(0);
    let qr_inner_h = area.height.saturating_sub(2);
    let qr_inner_w = area.width.saturating_sub(2);
    let qr_content = if qr_inner_h >= qr_lines && qr_inner_w >= qr_cols {
        app.qr_text.as_str()
    } else {
        "Window too small for full QR.\nMaximize terminal or run:\n\n  wallet-cli qr <address>"
    };
    let qr = Paragraph::new(qr_content).block(
        Block::default()
            .title(" Receive QR ")
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::Cyan)),
    );
    f.render_widget(qr, area);
}

fn draw_tabs(f: &mut Frame, app: &TuiState, area: Rect) {
    let tabs = Tabs::new(vec![" History ", " Send ", " Blocks ", " Mining "])
        .select(app.tab.index())
        .highlight_style(
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(Color::DarkGray))
                .title(" Tab: switch | m: mine block | r: refresh | q: quit "),
        );
    f.render_widget(tabs, area);
}

fn draw_history_tab(f: &mut Frame, app: &TuiState, area: Rect) {
    let rows: Vec<Row> = app
        .history
        .iter()
        .map(|e| {
            Row::new(vec![
                Cell::from(format!("#{}", e.block_height)),
                Cell::from(e.tx_hash[..12.min(e.tx_hash.len())].to_string()),
                Cell::from(e.transaction.to.as_str().to_string()),
                Cell::from(format!(
                    "{} {COIN_TICKER}",
                    format_amount(e.transaction.amount)
                )),
            ])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Length(8),
            Constraint::Length(14),
            Constraint::Min(20),
            Constraint::Length(20),
        ],
    )
    .header(
        Row::new(vec!["Block", "Tx Hash", "To", "Amount"])
            .style(Style::default().add_modifier(Modifier::BOLD)),
    )
    .block(
        Block::default()
            .title(" Recent Transactions ")
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded),
    );
    f.render_widget(table, area);
}

fn draw_send_tab(f: &mut Frame, app: &TuiState, area: Rect) {
    let marker = |f: SendField| if app.active_field == f { ">" } else { " " };
    let form = Paragraph::new(format!(
        "{} To     : {}\n{} Amount : {} {COIN_TICKER}\n{} Fee    : {} {COIN_TICKER}\n\n[Up/Down] field  |  [Enter] submit tx  |  [Esc] quit",
        marker(SendField::To),
        app.to_input,
        marker(SendField::Amount),
        app.amount_input,
        marker(SendField::Fee),
        app.fee_input
    ))
    .wrap(Wrap { trim: false })
    .block(
        Block::default()
            .title(" Send KLT ")
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded),
    );
    f.render_widget(form, area);
}

fn draw_blocks_tab(f: &mut Frame, app: &TuiState, area: Rect) {
    let rows: Vec<Row> = app
        .blocks
        .iter()
        .rev()
        .take(8)
        .map(|b| {
            Row::new(vec![
                Cell::from(format!("#{}", b.header.height)),
                Cell::from(b.hash[..12.min(b.hash.len())].to_string()),
                Cell::from(b.transactions.len().to_string()),
                Cell::from(b.header.proposer.as_str().to_string()),
            ])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Length(8),
            Constraint::Length(14),
            Constraint::Length(6),
            Constraint::Min(20),
        ],
    )
    .header(
        Row::new(vec!["Height", "Hash", "Txs", "Proposer"])
            .style(Style::default().add_modifier(Modifier::BOLD)),
    )
    .block(
        Block::default()
            .title(" Latest Blocks ")
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded),
    );
    f.render_widget(table, area);
}

fn draw_mining_tab(f: &mut Frame, app: &TuiState, area: Rect) {
    let validator = app
        .status
        .as_ref()
        .map(|s| s.validator_address.as_str())
        .unwrap_or("-");
    let next = app
        .status
        .as_ref()
        .map(|s| s.next_proposer.as_str())
        .unwrap_or("-");
    let reward = app
        .supply
        .as_ref()
        .map(|s| format!("{} {COIN_TICKER}", format_amount(s.next_block_reward)))
        .unwrap_or_else(|| "-".into());
    let height = app
        .status
        .as_ref()
        .map(|s| s.tip_height.to_string())
        .unwrap_or_else(|| "-".into());
    let mining_info = Paragraph::new(format!(
        "Consensus : PoA Round-Robin\nThis node : {validator}\nNext proposer : {next}\nHeight    : {height}\nReward    : {reward} per block (always paid to the proposer)\n\nPress [m] to ask this node to produce the next block. It only works\nwhen this node is the scheduled proposer and holds its validator key."
    ))
    .wrap(Wrap { trim: false })
    .block(
        Block::default()
            .title(" Mining / Block Production ")
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded),
    );
    f.render_widget(mining_info, area);
}
