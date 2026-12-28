//! Runs a packaged command-line program with the interpreter. Entry shapes,
//! output and exit codes match `ubi build --backend native`.
use super::cli_files::{adapter, insert_grant};
use std::collections::BTreeMap;
use std::io::Write;
use ubi_lang::{Compiler, ProgramHost, ProgramInput, ProgramOutput};

const USAGE: &str = "Usage: <program> TITLE [--read-file key=path] [--create-file key=path]";

/// Returns the exit code. Everything the user should see is already printed.
pub(crate) fn run(compiler: &Compiler, entry: &str) -> u8 {
    match execute(compiler, entry) {
        Ok(ProgramOutput::Done) => 0,
        Ok(ProgramOutput::Print(text)) => match write_line(&text) {
            Ok(()) => 0,
            Err(error) => fail(1, &error),
        },
        Ok(ProgramOutput::Rejected(text)) => fail(2, &text),
        Ok(ProgramOutput::Failed(text)) => fail(1, &text),
        Err((code, message)) => fail(code, &message),
    }
}

fn fail(code: u8, message: &str) -> u8 {
    let _ = writeln!(std::io::stderr(), "{message}");
    code
}

fn write_line(text: &str) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{text}")
        .and_then(|()| out.flush())
        .map_err(|error| error.to_string())
}

fn execute(compiler: &Compiler, entry: &str) -> Result<ProgramOutput, (u8, String)> {
    let args = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| (2, "Arguments must be UTF-8".to_owned()))?;
    let runtime = compiler
        .runtime()
        .map_err(|_| (1, "This program did not pass its checks".to_owned()))?;
    let mut host = ProgramHost {
        console: Box::new(write_line),
        storage: None,
    };
    let values = match runtime.program_input(entry) {
        ProgramInput::Nothing => vec![],
        ProgramInput::Arguments => vec![serde_json::json!(args)],
        ProgramInput::TitleAndFiles => {
            let (title, files) = files(args).map_err(|error| (2, error))?;
            host.storage = Some(files);
            vec![title.into()]
        }
    };
    runtime
        .run_program(entry, &values, host)
        .map_err(|fault| (1, fault.to_string()))
}

fn files(args: Vec<String>) -> Result<(String, ubi_lang::StorageHost), String> {
    let mut args = args.into_iter();
    let title = args.next().ok_or(USAGE)?;
    let mut grants = BTreeMap::new();
    while let Some(flag) = args.next() {
        let create = match flag.as_str() {
            "--read-file" => false,
            "--create-file" => true,
            _ => return Err(USAGE.into()),
        };
        let spec = args.next().ok_or("Expected key=path after a file grant")?;
        let (key, path) = spec.split_once('=').ok_or("File grant must be key=path")?;
        insert_grant(&mut grants, key, path, create)?;
    }
    let cwd = std::env::current_dir()
        .map_err(|error| format!("Cannot resolve working directory: {error}"))?;
    Ok((title, Box::new(adapter(&cwd, grants)?)))
}
