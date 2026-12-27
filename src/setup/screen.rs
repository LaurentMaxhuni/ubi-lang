//! The setup menu: terminal handling, state and drawing.

use std::io::{self, IsTerminal, Stdout};
use std::sync::Once;

use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::crossterm::{cursor, execute};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

/// Owns the screen. Dropping it gives the user their terminal back.
pub struct Terminal {
    inner: ratatui::Terminal<CrosstermBackend<Stdout>>,
}

pub fn available() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

fn enter() -> io::Result<()> {
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen, cursor::Hide)
}

fn leave() {
    let _ = execute!(io::stdout(), LeaveAlternateScreen, cursor::Show);
    let _ = disable_raw_mode();
}

impl Terminal {
    pub fn open() -> io::Result<Self> {
        static HOOK: Once = Once::new();
        HOOK.call_once(|| {
            let previous = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                leave();
                previous(info);
            }));
        });
        if let Err(error) = enter() {
            leave();
            return Err(error);
        }
        match ratatui::Terminal::new(CrosstermBackend::new(io::stdout())) {
            Ok(inner) => {
                let mut terminal = Self { inner };
                terminal.inner.clear()?;
                Ok(terminal)
            }
            Err(error) => {
                leave();
                Err(error)
            }
        }
    }

    /// Hands the terminal to another program, then takes it back.
    #[allow(dead_code)]
    pub fn suspend<T>(&mut self, run: impl FnOnce() -> T) -> io::Result<T> {
        leave();
        let result = run();
        enter()?;
        self.inner.clear()?;
        Ok(result)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        leave();
    }
}

pub fn spike(terminal: &mut Terminal) -> io::Result<Option<usize>> {
    let mut row = 0;
    loop {
        terminal.inner.draw(|frame| {
            let lines: Vec<Line> = (0..3)
                .map(|i| Line::raw(format!("{} row {i}", if i == row { ">" } else { " " })))
                .collect();
            frame.render_widget(Paragraph::new(lines), frame.area());
        })?;
        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Ok(None)
                }
                KeyCode::Esc => return Ok(None),
                KeyCode::Enter => return Ok(Some(row)),
                KeyCode::Up => row = row.saturating_sub(1),
                KeyCode::Down => row = (row + 1).min(2),
                _ => {}
            }
        }
    }
}
