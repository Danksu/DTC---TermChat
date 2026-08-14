use crate::app::App;
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Paragraph, Wrap},
    Terminal,
};
use std::{io, time::Duration};

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

pub fn run(mut app: App) -> anyhow::Result<()> {
    enable_raw_mode()?;
    let _guard = TerminalGuard;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let result = run_loop(&mut terminal, &mut app);
    let cursor_result = terminal.show_cursor();
    result?;
    cursor_result?;
    Ok(())
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> anyhow::Result<()> {
    loop {
        app.tick();
        terminal.draw(|frame| draw(frame, app))?;
        if event::poll(Duration::from_millis(100))? {
            match event::read()? {
                Event::Key(key) if handle_key(app, key) => break,
                Event::Resize(_, _) => {}
                _ => {}
            }
        }
    }
    Ok(())
}

fn handle_key(app: &mut App, key: KeyEvent) -> bool {
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return true;
    }
    match key.code {
        KeyCode::Enter => app.submit(),
        KeyCode::Backspace => {
            app.input.pop();
            app.history_cursor = None;
        }
        KeyCode::Char(character) => {
            app.input.push(character);
            app.history_cursor = None;
        }
        KeyCode::Tab => app.autocomplete(),
        KeyCode::Up => app.history_up(),
        KeyCode::Down => app.history_down(),
        KeyCode::PageUp => {
            app.execute(
                crate::parser::InputAction::Command(crate::parser::Command::Up),
                "!up".into(),
            );
        }
        KeyCode::PageDown => {
            app.execute(
                crate::parser::InputAction::Command(crate::parser::Command::Down),
                "!down".into(),
            );
        }
        KeyCode::Esc => {
            app.view_override = None;
            app.refresh_messages();
        }
        _ => {}
    }
    false
}

fn draw(frame: &mut ratatui::Frame, app: &App) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(2),
        ])
        .split(frame.area());
    let header = Paragraph::new(app.header())
        .style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .block(Block::default().borders(Borders::BOTTOM));
    frame.render_widget(header, layout[0]);

    let lines: Vec<Line> = app
        .body_lines()
        .into_iter()
        .map(|line| Line::from(Span::raw(line)))
        .collect();
    let body = Paragraph::new(Text::from(lines))
        .wrap(Wrap { trim: false })
        .block(Block::default().borders(Borders::NONE));
    frame.render_widget(body, layout[1]);

    let footer_lines: Vec<Line> = app
        .footer()
        .lines()
        .map(|line| Line::from(line.to_string()))
        .collect();
    let footer = Paragraph::new(Text::from(footer_lines))
        .style(Style::default().fg(Color::Gray))
        .block(Block::default().borders(Borders::TOP));
    frame.render_widget(footer, layout[2]);
}
