//! `ubi setup`: installs Ubi and the tools it can use.

mod apply;
mod detect;
mod fetch;
mod menu;
mod plan;
mod screen;
mod tools;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) use detect::{managed_gradle, managed_jdk};

use apply::State;
use menu::{Board, Installed, Menu, Outcome};
use plan::{Action, Choices};

const FAILED: u8 = 1;
const BAD_ARGUMENTS: u8 = 2;
const CANCELLED: u8 = 130;

static STOPPED: AtomicBool = AtomicBool::new(false);

/// Asks running work to give up at its next chance.
fn stop() {
    STOPPED.store(true, Ordering::Relaxed);
}

/// Set when PATH is off limits, for tools with installers of their own.
static KEEP_PATH: AtomicBool = AtomicBool::new(false);

fn keeps_path() -> bool {
    KEEP_PATH.load(Ordering::Relaxed)
}

fn stopped() -> bool {
    STOPPED.load(Ordering::Relaxed)
}

#[derive(Default)]
struct Options {
    dir: Option<PathBuf>,
    yes: bool,
    android: bool,
    rust: bool,
    vscode: bool,
    no_path: bool,
    dry_run: bool,
    uninstall: bool,
}

fn parse(args: impl Iterator<Item = OsString>) -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--yes") => options.yes = true,
            Some("--no-path") => options.no_path = true,
            Some("--dry-run") => options.dry_run = true,
            Some("--uninstall") => options.uninstall = true,
            Some("--dir") => {
                let dir = args.next().filter(|dir| !dir.is_empty());
                let dir = dir.ok_or("`--dir` needs a folder")?;
                options.dir = Some(std::path::absolute(dir).map_err(|e| e.to_string())?);
            }
            Some("--with") => {
                let list = args.next().ok_or("`--with` needs a list of extras")?;
                let list = list.to_string_lossy();
                for extra in list.split(',').map(str::trim).filter(|e| !e.is_empty()) {
                    match extra {
                        "android" => options.android = true,
                        "rust" => options.rust = true,
                        "vscode" => options.vscode = true,
                        _ => {
                            return Err(format!(
                                "unknown extra `{extra}`. Choose from android, rust, vscode"
                            ))
                        }
                    }
                }
            }
            _ => return Err(format!("unknown argument `{}`", arg.to_string_lossy())),
        }
    }
    Ok(options)
}

pub fn run(args: impl Iterator<Item = OsString>) -> ExitCode {
    let mut args = args.peekable();
    if args.peek().is_some_and(|arg| arg == "--probe") {
        return ExitCode::SUCCESS;
    }
    let options = match parse(args) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("ubi setup: {error}");
            return ExitCode::from(BAD_ARGUMENTS);
        }
    };
    KEEP_PATH.store(options.no_path, Ordering::Relaxed);
    let mut installed = installed(options.dir.clone());
    if options.uninstall && installed.is_none() {
        // The program may be gone while its tools and PATH entry remain.
        installed = State::load(options.dir.as_deref());
    }
    let dir = options
        .dir
        .clone()
        .or_else(|| Some(installed.as_ref()?.dir.clone()))
        .unwrap_or_else(apply::default_dir);
    let unattended = options.yes || options.dry_run;
    if !unattended && !screen::available() {
        eprintln!("ubi setup: the menu needs a terminal. Use `ubi setup --yes` without one.");
        return ExitCode::from(BAD_ARGUMENTS);
    }
    let code = if !unattended {
        with_menu(&options, installed, dir)
    } else if options.uninstall {
        Ok(remove(installed, options.dry_run))
    } else {
        Ok(without_menu(&options, dir))
    };
    code.map_or_else(
        |error| {
            eprintln!("ubi setup: {error}");
            ExitCode::from(FAILED)
        },
        ExitCode::from,
    )
}

/// The recorded installation, or one made by a script before setup existed.
fn installed(dir: Option<PathBuf>) -> Option<State> {
    let dir = dir
        .or_else(|| Some(State::load(None)?.dir))
        .unwrap_or_else(apply::default_dir);
    let output = Command::new(dir.join(detect::exe("ubi")))
        .arg("--version")
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let version = text.trim().strip_prefix("ubi ")?.to_owned();
    let mut state = State::of(&dir);
    state.version = version;
    Some(state)
}

fn with_menu(options: &Options, installed: Option<State>, dir: PathBuf) -> std::io::Result<u8> {
    // The network check shares the wait with the tools.
    let (mut machine, published) = std::thread::scope(|scope| {
        let published = scope.spawn(tools::extension_published);
        (detect::detect(&dir), published.join().unwrap_or(false))
    });
    machine.vsix_available = published;
    let defaults = Choices {
        android: options.android,
        rust: options.rust,
        path: !options.no_path && !machine.on_path,
        vscode: true,
        starter: None,
    };
    let known = installed.as_ref().map(|state| Installed {
        version: state.version.clone(),
        items: state.items(),
    });
    let mut menu = Menu::new(machine.clone(), defaults, known, dir.clone());
    if options.uninstall {
        if installed.is_none() {
            return Ok(remove(None, false));
        }
        menu = menu.uninstalling();
    }
    let mut terminal = screen::Terminal::open()?;
    let actions = match screen::choose(&mut terminal, menu)? {
        Outcome::Cancel => return Ok(CANCELLED),
        Outcome::Uninstall => {
            drop(terminal);
            return Ok(remove(installed, false));
        }
        Outcome::Update if runs_from(&dir) => vec![Action::UpdateUbi],
        // The install script already fetched this newer copy.
        Outcome::Update => vec![Action::InstallUbi],
        Outcome::Install(choices) => plan::plan(&machine, &choices),
    };
    let board = Board::new(actions.clone(), dir.clone());
    let board = screen::watch(&mut terminal, board, |stage| {
        apply::run(&actions, &dir, stage)
    })?;
    drop(terminal);
    Ok(report(&board, &dir))
}

fn runs_from(dir: &std::path::Path) -> bool {
    let real = |path: PathBuf| std::fs::canonicalize(path).ok();
    let this = std::env::current_exe().ok().and_then(real);
    this.is_some() && this == real(dir.join(detect::exe("ubi")))
}

fn without_menu(options: &Options, dir: PathBuf) -> u8 {
    let mut machine = detect::detect(&dir);
    machine.vsix_available = options.vscode && tools::extension_published();
    let choices = Choices {
        android: options.android,
        rust: options.rust,
        // Shell profiles are only edited when someone chose it in the menu.
        path: cfg!(windows) && !options.no_path,
        vscode: options.vscode,
        starter: None,
    };
    let actions = plan::plan(&machine, &choices);
    let board = Board::new(actions.clone(), dir.clone());
    if options.dry_run {
        for index in 0..actions.len() {
            println!("{}", board.title(index));
        }
        report_extension(options, &machine);
        return 0;
    }
    let board = screen::print(board, |stage| apply::run(&actions, &dir, stage));
    report_extension(options, &machine);
    let code = report(&board, &dir);
    if code == 0 && !cfg!(windows) && !machine.on_path {
        println!(
            "Add this line to your shell profile:\n  {}",
            apply::export_line(&dir)
        );
    }
    code
}

/// Says why an extension someone asked for is not among the actions.
fn report_extension(options: &Options, machine: &detect::Machine) {
    let name = Action::VsCode.title();
    if !options.vscode {
    } else if machine.vscode == detect::Found::Missing {
        eprintln!("{name}: VS Code was not found");
    } else if !machine.vsix_available {
        eprintln!("{name}: this release has none, or GitHub did not answer");
    }
}

/// Leaves the outcome in the terminal once the menu is gone.
fn report(board: &Board, dir: &std::path::Path) -> u8 {
    for failure in board.failures() {
        eprintln!("{failure}");
    }
    if board.ubi_installed() {
        let version = State::load(Some(dir))
            .map(|state| state.version)
            .unwrap_or_default();
        println!("Ubi {version} is installed in {}", dir.display());
        println!("Next: {}", board.next_command());
        println!("If `ubi` is not found, open a new terminal.");
        0
    } else if stopped() {
        CANCELLED
    } else {
        FAILED
    }
}

fn remove(installed: Option<State>, dry_run: bool) -> u8 {
    let Some(state) = installed else {
        eprintln!("ubi setup: Ubi is not installed there");
        return FAILED;
    };
    for item in state.items() {
        println!("Remove {item}");
    }
    if dry_run {
        return 0;
    }
    let problems = apply::uninstall(&state);
    for problem in &problems {
        eprintln!("{problem}");
    }
    if problems.is_empty() {
        println!("Ubi was removed. The Android SDK and Rust were left alone.");
        0
    } else {
        FAILED
    }
}
