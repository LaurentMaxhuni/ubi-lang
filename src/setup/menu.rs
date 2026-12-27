//! What the menu shows and how keys change it. Knows nothing about terminals.

use std::path::PathBuf;

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

use super::detect::{user_home, Found, Machine};
use super::plan::{plan, Action, Choices};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const STARTER: &str = "my-counter";

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Install(Choices),
    Update,
    Uninstall,
    Cancel,
}

/// An earlier installation, and what uninstalling it would remove.
#[derive(Clone, Debug)]
pub struct Installed {
    pub version: String,
    pub items: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Jobs,
    Choose,
    Folder,
    Confirm,
    Uninstall,
}

#[derive(Clone, Copy, PartialEq)]
enum Row {
    Core,
    Android,
    Iphone,
    Rust,
    Path,
    VsCode,
    Starter,
}

pub struct Menu {
    machine: Machine,
    choices: Choices,
    installed: Option<Installed>,
    dir: PathBuf,
    page: Page,
    job: usize,
    row: usize,
    folder: String,
    hint: Option<&'static str>,
}

const JOBS: [(&str, &str); 3] = [
    ("Update", "get the newest release"),
    ("Add tools", "Android, Rust, VS Code, a starter project"),
    ("Uninstall", "remove what setup installed"),
];

/// Shells replace `~` with the home folder, so people expect it here too.
fn expand_home(folder: &str) -> PathBuf {
    let rest = match folder.strip_prefix('~') {
        Some("") => Some(""),
        Some(rest) => rest
            .strip_prefix('/')
            .or_else(|| rest.strip_prefix('\\').filter(|_| cfg!(windows))),
        None => None,
    };
    rest.and_then(|rest| Some(user_home()?.join(rest)))
        .unwrap_or_else(|| folder.into())
}

impl Menu {
    pub fn new(
        machine: Machine,
        choices: Choices,
        installed: Option<Installed>,
        dir: PathBuf,
    ) -> Self {
        Self {
            page: if installed.is_some() {
                Page::Jobs
            } else {
                Page::Choose
            },
            folder: STARTER.to_owned(),
            machine,
            choices,
            installed,
            dir,
            job: 0,
            row: 0,
            hint: None,
        }
    }

    /// Opens on the uninstall page.
    pub fn uninstalling(mut self) -> Self {
        self.page = Page::Uninstall;
        self
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = vec![Row::Core, Row::Android, Row::Rust];
        if cfg!(target_os = "macos") {
            rows.push(Row::Iphone);
        }
        rows.extend([Row::Path, Row::VsCode, Row::Starter]);
        rows
    }

    /// The label, whether it is on, whether it can change, and a note.
    fn describe(&self, row: Row) -> (&'static str, bool, bool, String) {
        let ready = |found: &Found| *found != Found::Missing;
        let m = &self.machine;
        match row {
            Row::Core => ("Web, desktop, APIs, CLI", true, false, "ready to go".into()),
            Row::Android => {
                let missing: Vec<_> = [("JDK", &m.jdk), ("Gradle", &m.gradle), ("SDK", &m.sdk)]
                    .into_iter()
                    .filter(|(_, found)| !ready(found))
                    .map(|(name, _)| name)
                    .collect();
                if missing.is_empty() {
                    ("Android apps", true, false, "ready to go".into())
                } else {
                    let note = format!("needs {}", missing.join(", "));
                    ("Android apps", self.choices.android, true, note)
                }
            }
            Row::Iphone if ready(&m.xcode) => ("iPhone apps", true, false, "ready to go".into()),
            Row::Iphone => (
                "iPhone apps",
                false,
                false,
                "get Xcode from the App Store".into(),
            ),
            Row::Rust if ready(&m.rust) => ("Compiled builds", true, false, "ready to go".into()),
            Row::Rust => (
                "Compiled builds",
                self.choices.rust,
                true,
                "needs Rust".into(),
            ),
            Row::Path if m.on_path => ("Add ubi to PATH", true, false, "already there".into()),
            Row::Path => ("Add ubi to PATH", self.choices.path, true, String::new()),
            Row::VsCode => {
                let label = "VS Code extension";
                if !ready(&m.vscode) {
                    (label, false, false, "VS Code not found".into())
                } else if !m.vsix_available {
                    (label, false, false, "not in this release".into())
                } else {
                    (label, self.choices.vscode, true, "VS Code found".into())
                }
            }
            Row::Starter => {
                let note = self
                    .choices
                    .starter
                    .as_ref()
                    .map(|p| p.display().to_string());
                let on = note.is_some();
                (
                    "Create a starter project",
                    on,
                    true,
                    note.unwrap_or_default(),
                )
            }
        }
    }

    pub fn key(&mut self, key: KeyCode) -> Option<Outcome> {
        self.hint = None;
        match self.page {
            Page::Jobs => match key {
                KeyCode::Up => self.job = self.job.saturating_sub(1),
                KeyCode::Down => self.job = (self.job + 1).min(JOBS.len() - 1),
                KeyCode::Enter if self.job == 0 => return Some(Outcome::Update),
                KeyCode::Enter if self.job == 1 => self.page = Page::Choose,
                KeyCode::Enter => self.page = Page::Uninstall,
                KeyCode::Esc => return Some(Outcome::Cancel),
                _ => {}
            },
            Page::Choose => match key {
                KeyCode::Up => self.row = self.row.saturating_sub(1),
                KeyCode::Down => self.row = (self.row + 1).min(self.rows().len() - 1),
                KeyCode::Char(' ') => self.toggle(),
                KeyCode::Enter => self.page = Page::Confirm,
                KeyCode::Esc if self.installed.is_some() => self.page = Page::Jobs,
                KeyCode::Esc => return Some(Outcome::Cancel),
                _ => {}
            },
            Page::Folder => match key {
                KeyCode::Char(c) => self.folder.push(c),
                KeyCode::Backspace => {
                    self.folder.pop();
                }
                KeyCode::Enter if self.folder.trim().is_empty() => {
                    self.hint = Some("Type a folder name, or press esc to skip.");
                }
                KeyCode::Enter => {
                    self.choices.starter = Some(expand_home(self.folder.trim()));
                    self.page = Page::Choose;
                }
                KeyCode::Esc => self.page = Page::Choose,
                _ => {}
            },
            Page::Confirm => match key {
                KeyCode::Enter => return Some(Outcome::Install(self.choices.clone())),
                KeyCode::Esc => self.page = Page::Choose,
                _ => {}
            },
            Page::Uninstall => match key {
                KeyCode::Enter => return Some(Outcome::Uninstall),
                KeyCode::Esc => self.page = Page::Jobs,
                _ => {}
            },
        }
        None
    }

    fn toggle(&mut self) {
        let row = self.rows()[self.row];
        if !self.describe(row).2 {
            return;
        }
        match row {
            Row::Android => self.choices.android ^= true,
            Row::Rust => self.choices.rust ^= true,
            Row::Path => self.choices.path ^= true,
            Row::VsCode => self.choices.vscode ^= true,
            Row::Starter if self.choices.starter.is_some() => self.choices.starter = None,
            Row::Starter => self.page = Page::Folder,
            Row::Core | Row::Iphone => {}
        }
    }

    pub fn draw(&self, frame: &mut Frame) {
        let (lines, keys) = match self.page {
            Page::Jobs => (self.jobs(), "↑↓ move   enter choose   esc quit"),
            Page::Choose => (
                self.choose(),
                "↑↓ move   space toggle   enter continue   esc quit",
            ),
            Page::Folder => (self.ask_folder(), "enter use this folder   esc skip"),
            Page::Confirm => (self.confirm(), "enter install   esc back"),
            Page::Uninstall => (self.uninstall(), "enter uninstall   esc back"),
        };
        page(frame, lines, keys);
    }

    fn jobs(&self) -> Vec<Line<'static>> {
        let version = self.installed.as_ref().map_or("", |i| i.version.as_str());
        let mut lines = vec![
            heading(format!("Ubi {version} is already installed")),
            Line::raw(""),
        ];
        for (index, (label, note)) in JOBS.into_iter().enumerate() {
            let here = index == self.job;
            lines.push(Line::from(vec![
                pointer(here),
                Span::styled(format!("{label:<14}"), focus(here)),
                Span::styled(note, dim()),
            ]));
        }
        lines
    }

    fn choose(&self) -> Vec<Line<'static>> {
        let mut lines = vec![heading("What do you want to build?"), Line::raw("")];
        for (index, row) in self.rows().into_iter().enumerate() {
            if row == Row::Path {
                lines.extend([Line::raw(""), heading("Extras"), Line::raw("")]);
            }
            let here = index == self.row;
            let (label, on, open, note) = self.describe(row);
            let mark = if on { "[x] " } else { "[ ] " };
            lines.push(Line::from(vec![
                pointer(here),
                Span::styled(mark, if on { accent() } else { dim() }),
                Span::styled(
                    format!("{label:<27}"),
                    if open || on { focus(here) } else { dim() },
                ),
                Span::styled(note, dim()),
            ]));
        }
        lines
    }

    fn ask_folder(&self) -> Vec<Line<'static>> {
        vec![
            heading("Where should the starter project go?"),
            Line::raw(""),
            Line::from(vec![
                Span::styled("  > ", accent()),
                Span::raw(self.folder.clone()),
                Span::styled("█", accent()),
            ]),
            Line::raw(""),
            Line::styled(
                format!(
                    "  {}",
                    self.hint.unwrap_or(
                        "A counter for web, desktop and mobile. Relative to this folder."
                    )
                ),
                dim(),
            ),
        ]
    }

    fn confirm(&self) -> Vec<Line<'static>> {
        let mut lines = vec![heading("Ready to install"), Line::raw("")];
        let actions = plan(&self.machine, &self.choices);
        for action in &actions {
            lines.push(entry("+", accent(), action, &action.target(&self.dir)));
        }
        lines.push(Line::raw(""));
        if actions.contains(&Action::AndroidSdk) {
            lines.push(Line::styled(
                "  You will be asked to read and accept Google's license.",
                dim(),
            ));
        }
        if actions.contains(&Action::Rust) {
            lines.push(Line::styled(
                "  Rust's own installer will ask what to do.",
                dim(),
            ));
        }
        if self.choices.android {
            lines.push(Line::styled(
                "  Android previews also need a phone or emulator.",
                dim(),
            ));
        }
        lines
    }

    fn uninstall(&self) -> Vec<Line<'static>> {
        let mut lines = vec![heading("This will be removed"), Line::raw("")];
        for item in self.installed.iter().flat_map(|i| &i.items) {
            lines.push(Line::from(vec![
                Span::styled("  - ", bad()),
                Span::raw(item.clone()),
            ]));
        }
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            "  The Android SDK and Rust stay. Other programs may use them.",
            dim(),
        ));
        lines
    }
}

pub enum Progress {
    Started(usize),
    Bytes(usize, u64, Option<u64>),
    Finished(usize, Result<(), String>),
}

#[derive(Clone)]
enum State {
    Waiting,
    Running,
    Loading(u64, Option<u64>),
    Done,
    Failed(String),
}

/// The progress list, which becomes the finish screen.
pub struct Board {
    actions: Vec<Action>,
    states: Vec<State>,
    dir: PathBuf,
    pub tick: usize,
}

impl Board {
    pub fn new(actions: Vec<Action>, dir: PathBuf) -> Self {
        Self {
            states: vec![State::Waiting; actions.len()],
            actions,
            dir,
            tick: 0,
        }
    }

    pub fn apply(&mut self, progress: Progress) {
        let (index, state) = match progress {
            Progress::Started(index) => (index, State::Running),
            Progress::Bytes(index, done, total) => (index, State::Loading(done, total)),
            Progress::Finished(index, Ok(())) => (index, State::Done),
            Progress::Finished(index, Err(message)) => (index, State::Failed(message)),
        };
        self.states[index] = state;
    }

    pub fn title(&self, index: usize) -> String {
        format!(
            "{}  {}",
            self.actions[index].title(),
            self.actions[index].target(&self.dir)
        )
    }

    pub fn ubi_installed(&self) -> bool {
        self.actions
            .iter()
            .zip(&self.states)
            .any(|(action, state)| {
                matches!(action, Action::InstallUbi | Action::UpdateUbi)
                    && matches!(state, State::Done)
            })
    }

    /// What went wrong, as `title: reason`.
    pub fn failures(&self) -> Vec<String> {
        let failed = |(action, state): (&Action, &State)| match state {
            State::Failed(message) => Some(format!("{}: {message}", action.title())),
            _ => None,
        };
        self.actions
            .iter()
            .zip(&self.states)
            .filter_map(failed)
            .collect()
    }

    /// The command to type next.
    pub fn next_command(&self) -> String {
        for (action, state) in self.actions.iter().zip(&self.states) {
            if let (Action::Starter(folder), State::Done) = (action, state) {
                // One command, because shells disagree on how to join two.
                return format!("ubi dev --web --root \"{}\"", folder.display());
            }
        }
        format!("ubi new {STARTER} --template universal")
    }

    pub fn draw(&self, frame: &mut Frame, finished: bool) {
        const SPIN: [&str; 8] = ["⣾", "⣽", "⣻", "⢿", "⡿", "⣟", "⣯", "⣷"];
        let title = match (finished, self.ubi_installed()) {
            (false, _) => "Installing",
            (true, true) => "Ubi is installed",
            (true, false) => "Ubi could not be set up",
        };
        let mut lines = vec![heading(title), Line::raw("")];
        for (action, state) in self.actions.iter().zip(&self.states) {
            let spin = SPIN[self.tick % SPIN.len()];
            let target = action.target(&self.dir);
            lines.push(match state {
                State::Waiting => entry("·", dim(), action, ""),
                State::Running => entry(spin, accent(), action, &target),
                State::Loading(done, total) => entry(spin, accent(), action, &bar(*done, *total)),
                State::Done => entry("✓", good(), action, &target),
                State::Failed(_) => entry("✗", bad(), action, "failed"),
            });
        }
        lines.push(Line::raw(""));
        if finished {
            for failure in self.failures() {
                lines.push(Line::styled(format!("  {failure}"), bad()));
            }
            if self.ubi_installed() {
                if !self.failures().is_empty() {
                    lines.push(Line::raw("  Run ubi setup to try again."));
                }
                // One span, so a long command wraps instead of being shortened.
                lines.push(Line::styled(
                    format!("  Next: {}", self.next_command()),
                    accent(),
                ));
            }
        }
        page(
            frame,
            lines,
            if finished {
                "enter close"
            } else {
                "ctrl+c stop"
            },
        );
    }
}

fn bar(done: u64, total: Option<u64>) -> String {
    let mb = done / 1_000_000;
    let Some(total) = total.filter(|total| *total > 0) else {
        return format!("{mb} MB");
    };
    let percent = (done.min(total) * 100 / total) as usize;
    let full = percent / 5;
    format!(
        "{}{} {percent:>3}%  {mb} MB",
        "█".repeat(full),
        "░".repeat(20 - full)
    )
}

fn entry(mark: &str, style: Style, action: &Action, note: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {mark} "), style),
        Span::raw(format!("{:<20}", action.title())),
        Span::styled(note.to_owned(), dim()),
    ])
}

fn system() -> String {
    let os = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    let cpu = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    };
    format!("{os} {cpu}")
}

fn page(frame: &mut Frame, lines: Vec<Line>, keys: &str) {
    let area = frame.area();
    if area.width < 60 || area.height < 20 {
        let text = "Make this window at least 60x20, or press esc.";
        frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }), area);
        return;
    }
    let inner = Rect {
        x: 1,
        width: area.width.min(100) - 2,
        ..area
    };
    let [_, head, _, body, foot, _] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let [left, right] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(16)]).areas(head);
    let brand = Line::from(vec![
        Span::styled("  ▲ ubi", accent().add_modifier(Modifier::BOLD)),
        Span::styled(format!("  v{VERSION}"), dim()),
    ]);
    frame.render_widget(brand, left);
    frame.render_widget(Line::styled(system(), dim()).right_aligned(), right);
    let lines: Vec<_> = lines
        .into_iter()
        .map(|line| fit(line, body.width.into()))
        .collect();
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body);
    frame.render_widget(Line::styled(format!("  {keys}"), dim()), foot);
}

/// Shortens the note at the end of a row, keeping both of its ends. Plain
/// messages have one span and wrap instead.
fn fit(mut line: Line, width: usize) -> Line {
    let over = line.width().saturating_sub(width);
    if over == 0 || line.spans.len() < 2 {
        return line;
    }
    if let Some(note) = line.spans.last_mut() {
        let text: Vec<char> = note.content.chars().collect();
        let keep = text.len().saturating_sub(over + 1);
        let start = keep / 3;
        let end = text.len() - (keep - start);
        let short = text[..start].iter().chain(&['…']).chain(&text[end..]);
        note.content = short.collect::<String>().into();
    }
    line
}

fn heading(text: impl Into<String>) -> Line<'static> {
    Line::styled(
        format!("  {}", text.into()),
        Style::new().add_modifier(Modifier::BOLD),
    )
}

fn pointer(here: bool) -> Span<'static> {
    Span::styled(if here { "▸ " } else { "  " }, accent())
}

fn focus(here: bool) -> Style {
    if here {
        Style::new().add_modifier(Modifier::BOLD)
    } else {
        Style::new()
    }
}

fn color(color: Color) -> Style {
    let plain = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
    if plain {
        Style::new()
    } else {
        Style::new().fg(color)
    }
}

// The website's blue, lightened enough to read on black and on white.
fn accent() -> Style {
    color(Color::Rgb(76, 130, 255))
}

fn dim() -> Style {
    color(Color::Gray).add_modifier(Modifier::DIM)
}

fn good() -> Style {
    color(Color::Green)
}

fn bad() -> Style {
    color(Color::Red)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::detect::Found;
    use ratatui::{backend::TestBackend, Terminal};
    use KeyCode::{Char, Down, Enter, Esc, Up};

    fn show(width: u16, height: u16, draw: impl Fn(&mut Frame)) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame)).unwrap();
        let buffer = terminal.backend().buffer();
        let text = (0..height)
            .map(|y| {
                let row: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
                row.trim_end().to_owned() + "\n"
            })
            .collect::<String>();
        println!("{text}");
        text
    }

    fn ready() -> Found {
        Found::Ready("tool".into())
    }

    fn menu(machine: Machine) -> Menu {
        Menu::new(machine, Choices::default(), None, "ubi-bin".into())
    }

    fn screen(menu: &Menu) -> String {
        show(80, 24, |frame| menu.draw(frame))
    }

    fn press(menu: &mut Menu, keys: &[KeyCode]) -> Option<Outcome> {
        keys.iter().fold(None, |_, key| menu.key(*key))
    }

    fn line<'a>(text: &'a str, with: &str) -> &'a str {
        text.lines()
            .find(|l| l.contains(with))
            .unwrap_or_else(|| panic!("no {with}"))
    }

    #[test]
    fn first_screen_lists_what_is_missing() {
        let text = screen(&menu(Machine::default()));
        assert!(text.contains("What do you want to build?"));
        assert!(line(&text, "Android").contains("needs JDK, Gradle, SDK"));
        assert!(line(&text, "Compiled").contains("needs Rust"));
        assert!(line(&text, "VS Code").contains("VS Code not found"));
        assert!(text.contains("space toggle"));
        assert!(text.contains(concat!("v", env!("CARGO_PKG_VERSION"))));
    }

    #[test]
    fn only_missing_tools_are_named() {
        let machine = Machine {
            jdk: ready(),
            ..Machine::default()
        };
        assert!(line(&screen(&menu(machine)), "Android").contains("needs Gradle, SDK"));
    }

    #[test]
    fn complete_android_tools_read_ready() {
        let machine = Machine {
            jdk: ready(),
            gradle: ready(),
            sdk: ready(),
            ..Machine::default()
        };
        assert!(line(&screen(&menu(machine)), "Android").contains("ready to go"));
    }

    #[test]
    fn space_toggles_every_row_except_the_first() {
        let mut menu = menu(Machine::default());
        press(&mut menu, &[Char(' ')]);
        assert!(line(&screen(&menu), "Web, desktop").contains("[x]"));
        assert!(line(&screen(&menu), "Android").contains("[ ]"));
        press(&mut menu, &[Down, Char(' ')]);
        assert!(line(&screen(&menu), "Android").contains("[x]"));
        press(&mut menu, &[Char(' ')]);
        assert!(line(&screen(&menu), "Android").contains("[ ]"));
        press(&mut menu, &[Up, Up, Up]);
        assert!(line(&screen(&menu), "Web, desktop").contains("▸"));
    }

    #[test]
    fn an_editor_that_is_missing_cannot_be_chosen() {
        let mut menu = menu(Machine::default());
        while !line(&screen(&menu), "VS Code").contains("▸") {
            press(&mut menu, &[Down]);
        }
        press(&mut menu, &[Char(' ')]);
        assert!(line(&screen(&menu), "VS Code").contains("[ ]"));
    }

    #[test]
    fn a_release_without_the_extension_says_so() {
        let machine = Machine {
            vscode: ready(),
            ..Machine::default()
        };
        assert!(line(&screen(&menu(machine)), "VS Code").contains("not in this release"));
    }

    #[test]
    fn confirm_shows_every_action_and_goes_back_with_choices_kept() {
        let mut menu = menu(Machine::default());
        assert_eq!(press(&mut menu, &[Down, Char(' '), Enter]), None);
        let text = screen(&menu);
        for wanted in [
            "ubi-bin",
            "JDK 21",
            "Gradle 9.7.1",
            "Android SDK",
            "license",
            "phone or emulator",
        ] {
            assert!(text.contains(wanted), "{wanted}");
        }
        press(&mut menu, &[Esc]);
        assert!(line(&screen(&menu), "Android").contains("[x]"));
        let expected = Choices {
            android: true,
            ..Choices::default()
        };
        assert_eq!(
            press(&mut menu, &[Enter, Enter]),
            Some(Outcome::Install(expected))
        );
    }

    #[test]
    fn escape_on_the_first_screen_cancels() {
        assert_eq!(menu(Machine::default()).key(Esc), Some(Outcome::Cancel));
    }

    #[test]
    fn a_tilde_means_the_home_folder() {
        let home = user_home().unwrap();
        assert_eq!(expand_home("~/my app"), home.join("my app"));
        assert_eq!(expand_home("~"), home);
        assert_eq!(expand_home("a~/b"), PathBuf::from("a~/b"));
    }

    #[test]
    fn the_next_command_works_in_every_shell() {
        let mut board = Board::new(vec![Action::Starter("a b".into())], "bin".into());
        board.apply(Progress::Finished(0, Ok(())));
        assert_eq!(board.next_command(), "ubi dev --web --root \"a b\"");
    }

    #[test]
    fn starter_asks_for_a_folder() {
        let mut menu = menu(Machine::default());
        while !line(&screen(&menu), "starter").contains("▸") {
            press(&mut menu, &[Down]);
        }
        press(&mut menu, &[Char(' ')]);
        assert!(screen(&menu).contains("my-counter"));
        for _ in "my-counter".chars() {
            press(&mut menu, &[KeyCode::Backspace]);
        }
        press(&mut menu, &[Enter]);
        assert!(screen(&menu).contains("Type a folder name"));
        press(&mut menu, &[Char('a'), Char(' '), Char('é'), Enter]);
        assert!(line(&screen(&menu), "starter").contains("a é"));
        let Some(Outcome::Install(choices)) = press(&mut menu, &[Enter, Enter]) else {
            panic!("not installed");
        };
        assert!(choices.starter.unwrap().ends_with("a é"));
    }

    #[test]
    fn an_existing_installation_offers_three_jobs() {
        let installed = Installed {
            version: "0.0.9".into(),
            items: vec!["C:/ubi/ubi.exe".into()],
        };
        let open = || {
            Menu::new(
                Machine::default(),
                Choices::default(),
                Some(installed.clone()),
                "d".into(),
            )
        };
        let mut menu = open();
        let text = screen(&menu);
        for wanted in ["0.0.9", "Update", "Add tools", "Uninstall"] {
            assert!(text.contains(wanted), "{wanted}");
        }
        assert_eq!(menu.key(Enter), Some(Outcome::Update));
        menu = open();
        press(&mut menu, &[Down, Enter]);
        assert!(screen(&menu).contains("What do you want to build?"));
        press(&mut menu, &[Esc]);
        assert!(screen(&menu).contains("Add tools"));
        assert_eq!(press(&mut menu, &[Down, Enter]), None);
        assert!(screen(&menu).contains("C:/ubi/ubi.exe"));
        assert_eq!(menu.key(Enter), Some(Outcome::Uninstall));
    }

    #[test]
    fn a_small_window_asks_for_space() {
        let menu = menu(Machine::default());
        assert!(show(50, 15, |frame| menu.draw(frame)).contains("60x20"));
        assert!(!show(60, 20, |frame| menu.draw(frame)).contains("60x20"));
    }

    #[test]
    fn everything_fits_the_smallest_window() {
        let machine = Machine {
            vscode: ready(),
            vsix_available: true,
            ..Machine::default()
        };
        let all = Choices {
            android: true,
            rust: true,
            path: true,
            vscode: true,
            starter: Some("demo".into()),
        };
        let mut menu = Menu::new(machine, all, None, "ubi-bin".into());
        press(&mut menu, &[Enter]);
        let text = show(60, 20, |frame| menu.draw(frame));
        assert!(text.contains("Starter") && text.contains("enter"));
    }

    #[test]
    fn a_long_folder_stays_on_one_line_and_keeps_its_end() {
        let dir = format!("C:/{}/the-end", "long/".repeat(30));
        let mut menu = Menu::new(Machine::default(), Choices::default(), None, dir.into());
        press(&mut menu, &[Enter]);
        let text = show(60, 20, |frame| menu.draw(frame));
        let row = line(&text, "+ Ubi");
        assert!(
            row.contains("C:/") && row.contains('…') && row.ends_with("the-end"),
            "{row}"
        );
    }

    fn board() -> Board {
        Board::new(
            vec![Action::InstallUbi, Action::Gradle, Action::Rust],
            "ubi-bin".into(),
        )
    }

    #[test]
    fn progress_shows_downloads() {
        let mut board = board();
        board.apply(Progress::Started(0));
        board.apply(Progress::Finished(0, Ok(())));
        board.apply(Progress::Started(1));
        board.apply(Progress::Bytes(1, 50_000_000, Some(100_000_000)));
        let text = show(80, 24, |frame| board.draw(frame, false));
        assert!(line(&text, "Ubi").contains("✓"));
        assert!(line(&text, "Gradle").contains("50%"));
        assert!(line(&text, "Rust").contains("·"));
    }

    #[test]
    fn a_failed_extra_does_not_hide_that_ubi_works() {
        let mut board = board();
        board.apply(Progress::Finished(0, Ok(())));
        board.apply(Progress::Finished(
            1,
            Err("no connection to gradle.org".into()),
        ));
        board.apply(Progress::Finished(2, Ok(())));
        let text = show(80, 24, |frame| board.draw(frame, true));
        assert!(text.contains("Ubi is installed"));
        assert!(text.contains("no connection to gradle.org"));
        assert!(text.contains("ubi setup"));
    }

    #[test]
    fn a_failed_ubi_is_not_called_installed() {
        let mut board = board();
        board.apply(Progress::Finished(0, Err("disk full".into())));
        let text = show(80, 24, |frame| board.draw(frame, true));
        assert!(!text.contains("Ubi is installed") && text.contains("disk full"));
    }
}
