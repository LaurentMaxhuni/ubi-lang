mod cli;
mod dev;
mod lsp;
mod package;
mod project;
mod standalone;

use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("lsp")) {
        if std::env::args_os().len() != 2 {
            eprintln!("ubi: lsp accepts no arguments");
            return ExitCode::from(2);
        }
        return match lsp::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ubi: {error}");
                ExitCode::from(2)
            }
        };
    }
    let status = cli::run(
        std::env::args_os().skip(1),
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    );
    ExitCode::from(status)
}
