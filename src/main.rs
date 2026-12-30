mod bundle;
mod cli;
mod desktop_cache;
mod dev;
mod lsp;
mod package;
mod project;
#[cfg(feature = "native-ui")]
mod setup;
mod standalone;
mod web_host;
mod web_imports;
#[cfg(test)]
mod website;
#[cfg(test)]
mod website_html;

use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    match bundle::embedded() {
        Ok(None) => {}
        app => {
            return match app.and_then(|app| app.map_or(Ok(0), bundle::run)) {
                Ok(code) => ExitCode::from(code),
                Err(error) => {
                    eprintln!("error: {error}");
                    ExitCode::from(1)
                }
            }
        }
    }
    if std::env::args_os().skip(1).eq(["--licenses"]) {
        print!("{}", bundle::licenses());
        return ExitCode::SUCCESS;
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("setup")) {
        #[cfg(feature = "native-ui")]
        return setup::run(std::env::args_os().skip(2));
        #[cfg(not(feature = "native-ui"))]
        {
            eprintln!("ubi: setup needs a release build of ubi");
            return ExitCode::from(2);
        }
    }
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
    ubi_lang::terminal::detect();
    let status = cli::run(
        std::env::args_os().skip(1),
        &mut io::stdout().lock(),
        &mut io::stderr(),
    );
    ExitCode::from(status)
}
