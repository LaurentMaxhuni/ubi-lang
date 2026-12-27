//! `ubi setup`: installs Ubi and the tools it can use.

#![allow(dead_code)] // Removed once every module is wired in.

mod detect;
mod plan;
mod screen;

use std::ffi::OsString;
use std::process::ExitCode;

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
    let picked = screen::Terminal::open().and_then(|mut terminal| screen::spike(&mut terminal));
    match picked {
        Ok(Some(row)) => {
            println!("picked {row}");
            ExitCode::SUCCESS
        }
        Ok(None) => ExitCode::from(CANCELLED),
        Err(error) => {
            eprintln!("ubi setup: {error}");
            ExitCode::FAILURE
        }
    }
}
