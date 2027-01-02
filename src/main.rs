mod app_manifest;
mod bundle;
mod cli;
mod desktop_cache;
mod dev;
mod help;
mod lsp;
mod mcp;
#[cfg(feature = "cranelift")]
mod native_link;
mod package;
mod project;
#[cfg(feature = "native-ui")]
mod setup;
mod skill;
mod standalone;
mod web_host;
mod web_imports;
mod website;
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
    let arguments: Option<Vec<_>> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.into_string().ok())
        .collect();
    let arguments = arguments.unwrap_or_default();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    if let Some(help) = help::requested(&arguments) {
        ubi_lang::terminal::detect();
        return cli::show_help(arguments.len() == 1, help);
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
    if let Some(name @ ("lsp" | "mcp")) = std::env::args_os()
        .nth(1)
        .as_deref()
        .and_then(|a| a.to_str())
    {
        if std::env::args_os().len() != 2 {
            eprintln!("ubi: {name} accepts no arguments");
            return ExitCode::from(2);
        }
        return match if name == "lsp" {
            lsp::run()
        } else {
            mcp::run()
        } {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ubi: {error}");
                ExitCode::from(2)
            }
        };
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("skill")) {
        return match skill::run(std::env::args_os().skip(2)) {
            Ok(report) => {
                print!("{report}");
                ExitCode::SUCCESS
            }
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
