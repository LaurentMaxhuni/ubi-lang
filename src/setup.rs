//! `ubi setup`: installs Ubi and the tools it can use.

#![allow(dead_code)] // Removed once every module is wired in.

mod detect;
mod fetch;
mod menu;
mod plan;
mod screen;

use std::ffi::OsString;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};

const BAD_ARGUMENTS: u8 = 2;
const CANCELLED: u8 = 130;

pub fn run(args: impl Iterator<Item = OsString>) -> ExitCode {
    let args: Vec<_> = args.map(|a| a.to_string_lossy().into_owned()).collect();
    if args == ["--probe"] {
        return ExitCode::SUCCESS;
    }
    if let Some(unknown) = args.first() {
        eprintln!("ubi setup: unknown argument `{unknown}`");
        return ExitCode::from(BAD_ARGUMENTS);
    }
    if !screen::available() {
        eprintln!("ubi setup: the menu needs a terminal. Use `ubi setup --yes` without one.");
        return ExitCode::from(BAD_ARGUMENTS);
    }
    let dir = std::path::PathBuf::from("target/setup-demo");
    let machine = detect::detect(&dir);
    let choices = plan::Choices {
        path: true,
        ..Default::default()
    };
    let menu = menu::Menu::new(machine, choices, None, dir);
    let picked =
        screen::Terminal::open().and_then(|mut terminal| screen::choose(&mut terminal, menu));
    match picked {
        Ok(menu::Outcome::Cancel) => ExitCode::from(CANCELLED),
        Ok(outcome) => {
            println!("{outcome:?}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ubi setup: {error}");
            ExitCode::FAILURE
        }
    }
}

static STOPPED: AtomicBool = AtomicBool::new(false);

/// Asks running work to give up at its next chance.
fn stop() {
    STOPPED.store(true, Ordering::Relaxed);
}

fn stopped() -> bool {
    STOPPED.load(Ordering::Relaxed)
}
