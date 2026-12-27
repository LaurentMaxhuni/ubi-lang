//! Runs the menu in a real terminal and gives the terminal back afterwards.

use std::io::{self, IsTerminal, Stdout};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Once;
use std::time::Duration;

use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::crossterm::{cursor, execute};

use super::menu::{Board, Menu, Outcome, Progress};

/// Owns the screen. Dropping it gives the user their terminal back.
pub struct Terminal {
    inner: ratatui::Terminal<CrosstermBackend<Stdout>>,
}

pub fn available() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

fn enter() -> io::Result<()> {
    enable_raw_mode()?;
    execute!(
        io::stdout(),
        EnterAlternateScreen,
        Clear(ClearType::All),
        cursor::Hide
    )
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
            Ok(inner) => Ok(Self { inner }),
            Err(error) => {
                leave();
                Err(error)
            }
        }
    }

    /// Hands the terminal to another program, then takes it back.
    pub fn suspend<T>(&mut self, run: impl FnOnce() -> T) -> io::Result<T> {
        leave();
        let result = run();
        enter()?;
        // A new one draws everything again. Its own clear() would ask the
        // terminal for the cursor position, which not every terminal answers.
        self.inner = ratatui::Terminal::new(CrosstermBackend::new(io::stdout()))?;
        Ok(result)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        leave();
    }
}

fn is_stop(key: &KeyEvent) -> bool {
    key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)
}

/// The next key press within `wait`. Windows also reports releases.
fn next_key(wait: Duration) -> io::Result<Option<KeyEvent>> {
    if !event::poll(wait)? {
        return Ok(None);
    }
    Ok(match event::read()? {
        Event::Key(key) if key.kind != KeyEventKind::Release => Some(key),
        _ => None,
    })
}

pub fn choose(terminal: &mut Terminal, mut menu: Menu) -> io::Result<Outcome> {
    loop {
        terminal.inner.draw(|frame| menu.draw(frame))?;
        let Some(key) = next_key(Duration::from_secs(60))? else {
            continue;
        };
        if is_stop(&key) {
            return Ok(Outcome::Cancel);
        }
        if let Some(outcome) = menu.key(key.code) {
            return Ok(outcome);
        }
    }
}

enum Message {
    Progress(Progress),
    /// Leave the screen, reply, and wait until the other end is dropped.
    Aside(Sender<()>, Receiver<()>),
}

/// How running actions report back, with or without a menu.
#[derive(Clone)]
pub struct Stage {
    sender: Sender<Message>,
    /// Whether someone is there to answer another program's questions.
    pub interactive: bool,
}

impl Stage {
    pub fn report(&self, progress: Progress) {
        let _ = self.sender.send(Message::Progress(progress));
    }

    /// Runs something that needs the terminal for itself.
    pub fn aside<T>(&self, run: impl FnOnce() -> T) -> T {
        let (left, ready) = mpsc::channel();
        let (_back, done) = mpsc::channel();
        if self.sender.send(Message::Aside(left, done)).is_ok() {
            let _ = ready.recv();
        }
        run()
    }
}

/// Runs `work` on another thread while the board shows its progress, then
/// waits on the finish screen.
pub fn watch(
    terminal: &mut Terminal,
    mut board: Board,
    work: impl FnOnce(&Stage) + Send,
) -> io::Result<Board> {
    let (sender, messages) = mpsc::channel();
    let stage = Stage {
        sender,
        interactive: true,
    };
    std::thread::scope(|scope| {
        scope.spawn(move || work(&stage));
        let result = follow(terminal, &mut board, &messages);
        if result.is_err() {
            super::stop();
        }
        result
    })?;
    loop {
        terminal.inner.draw(|frame| board.draw(frame, true))?;
        if let Some(key) = next_key(Duration::from_secs(60))? {
            if is_stop(&key) || matches!(key.code, KeyCode::Enter | KeyCode::Esc) {
                return Ok(board);
            }
        }
    }
}

fn follow(
    terminal: &mut Terminal,
    board: &mut Board,
    messages: &Receiver<Message>,
) -> io::Result<()> {
    loop {
        terminal.inner.draw(|frame| board.draw(frame, false))?;
        match messages.recv_timeout(Duration::from_millis(80)) {
            Ok(Message::Progress(progress)) => {
                board.apply(progress);
                while let Ok(message) = messages.try_recv() {
                    match message {
                        Message::Progress(progress) => board.apply(progress),
                        Message::Aside(left, done) => step_aside(terminal, &left, &done)?,
                    }
                }
            }
            Ok(Message::Aside(left, done)) => step_aside(terminal, &left, &done)?,
            Err(RecvTimeoutError::Timeout) => board.tick += 1,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        if next_key(Duration::ZERO)?.is_some_and(|key| is_stop(&key)) {
            super::stop();
        }
    }
}

fn step_aside(terminal: &mut Terminal, left: &Sender<()>, done: &Receiver<()>) -> io::Result<()> {
    terminal.suspend(|| {
        let _ = left.send(());
        let _ = done.recv();
    })
}

/// Runs `work` without a menu, printing one line per step.
pub fn print(mut board: Board, work: impl FnOnce(&Stage) + Send) -> Board {
    let (sender, messages) = mpsc::channel();
    let stage = Stage {
        sender,
        interactive: false,
    };
    std::thread::scope(|scope| {
        scope.spawn(move || work(&stage));
        for message in messages {
            match message {
                Message::Progress(progress) => {
                    if let Progress::Started(index) = progress {
                        println!("{}", board.title(index));
                    }
                    board.apply(progress);
                }
                Message::Aside(left, done) => {
                    let _ = left.send(());
                    let _ = done.recv();
                }
            }
        }
    });
    board
}
