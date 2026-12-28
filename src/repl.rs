use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use ubi_lang::{editor_tokens, terminal, Compiler, MAX_SOURCE_BYTES};

const HELP: &str = "Enter Ubi expressions or statements. :cancel discards input, :reset clears the session, :quit exits.";
const PREFIX: &str = "fn snippet() {\n";
const SUFFIX: &str = "\n}\nexport fn main() -> Option<string> { jsonEncode(snippet()) }";
const LIMIT: usize = MAX_SOURCE_BYTES - PREFIX.len() - SUFFIX.len();

pub(super) fn run(
    mut args: impl Iterator<Item = OsString>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<u8> {
    let stdin = io::stdin();
    match (
        args.next().as_deref().and_then(|s| s.to_str()),
        args.next(),
        args.next(),
    ) {
        (Some("script"), Some(path), None) => {
            let input: Box<dyn Read> = if path == "-" {
                Box::new(stdin.lock())
            } else {
                Box::new(File::open(&path).map_err(|e| {
                    io::Error::new(e.kind(), format!("{}: {e}", path.to_string_lossy()))
                })?)
            };
            let mut body = String::new();
            input.take(LIMIT as u64 + 1).read_to_string(&mut body)?;
            Ok(u8::from(
                evaluate(&path.to_string_lossy(), &body, out, err)? == Outcome::Rejected,
            ))
        }
        (Some("repl"), None, None) => session(stdin.lock(), stdin.is_terminal(), out, err),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: ubi repl | ubi script <file|->",
        )),
    }
}

#[derive(PartialEq)]
enum Outcome {
    Rejected,
    Unit,
    Value,
}

fn session(
    mut input: impl BufRead,
    interactive: bool,
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<u8> {
    let mut history = String::new();
    let mut entry = String::new();
    let mut delimiters = Vec::new();
    let mut statement_end = 0;
    let mut returns = false;
    let style = terminal::stderr();
    if interactive {
        if style.pretty() {
            write!(err, "{}", style.banner("Try expressions", &[], HELP))?;
            writeln!(err)?;
        } else {
            writeln!(err, "{HELP}")?;
        }
    }
    loop {
        if interactive {
            let prompt = if entry.is_empty() { "ubi>" } else { "..." };
            write!(err, "{} ", style.accent(prompt))?;
            err.flush()?;
        }
        let start = entry.len();
        if input
            .by_ref()
            .take((LIMIT + 1 - start) as u64)
            .read_line(&mut entry)?
            == 0
        {
            if entry.is_empty() {
                return Ok(0);
            }
            writeln!(err, "Incomplete input at end of session")?;
            return Ok(1);
        }
        if entry.len() > LIMIT {
            writeln!(err, "Input exceeds the Ubi source limit")?;
            return Ok(1);
        }
        match entry[start..].trim() {
            ":quit" => return Ok(0),
            ":reset" => history.clear(),
            ":help" => writeln!(err, "{HELP}")?,
            ":cancel" => {}
            _ => {
                let line = &entry[start..];
                let tokens = editor_tokens(line);
                for span in &tokens {
                    match &line[span.start..span.end] {
                        "(" => delimiters.push(")"),
                        "[" => delimiters.push("]"),
                        "{" => delimiters.push("}"),
                        close @ (")" | "]" | "}") => {
                            if delimiters.pop() != Some(close) {
                                delimiters.clear();
                                break;
                            }
                        }
                        ";" if delimiters.is_empty() => statement_end = start + span.end,
                        "return" if delimiters.is_empty() => returns = true,
                        _ => {}
                    }
                }
                if !delimiters.is_empty() {
                    continue;
                }
                if !entry.trim().is_empty() {
                    let checkpoint = history.len();
                    history.push_str(&entry);
                    let outcome = evaluate("repl", &history, out, err)?;
                    history.truncate(checkpoint);
                    let keep = match outcome {
                        Outcome::Rejected => 0,
                        Outcome::Value => statement_end,
                        Outcome::Unit => tokens.last().map_or(0, |last| start + last.end),
                    };
                    if !returns && keep > 0 {
                        // A subsequent "(" or "[" must not extend this initializer.
                        history.push_str(&entry[..keep]);
                        if keep != statement_end {
                            history.push(';');
                        }
                        history.push('\n');
                    }
                }
            }
        }
        entry.clear();
        delimiters.clear();
        statement_end = 0;
        returns = false;
    }
}

// Use ordinary private-function inference and the checked JSON boundary.
fn evaluate(
    label: &str,
    body: &str,
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<Outcome> {
    if body.len() > LIMIT {
        writeln!(
            err,
            "Source limit exceeded. Use :reset to clear the session."
        )?;
        return Ok(Outcome::Rejected);
    }
    let mut compiler = Compiler::new();
    compiler
        .add_source("script.ubi", format!("{PREFIX}{body}{SUFFIX}"))
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("{e:?}")))?;
    let runtime = match compiler.runtime() {
        Ok(runtime) => runtime,
        Err(diagnostics) => {
            for d in diagnostics {
                let offset = d.primary.start.saturating_sub(PREFIX.len()).min(body.len());
                let before = &body[..offset];
                let line = before.bytes().filter(|b| *b == b'\n').count() + 1;
                let column = before.rsplit('\n').next().unwrap().chars().count() + 1;
                let style = terminal::stderr();
                if style.pretty() {
                    let code = style.dim(&format!("({})", d.code));
                    writeln!(err, "{} {code}", style.failed(&d.message))?;
                    let end = d.primary.end.saturating_sub(PREFIX.len());
                    if let Some(text) = terminal::excerpt(style, body.as_bytes(), offset, end) {
                        write!(err, "{text}")?;
                    }
                    continue;
                }
                writeln!(err, "{label}:{line}:{column}: {} {}", d.code, d.message)?;
            }
            return Ok(Outcome::Rejected);
        }
    };
    let result = match runtime
        .with_step_limit(1_000_000)
        .invoke("script.ubi", "main", &[])
    {
        Ok(value) => value,
        Err(e) => {
            let style = terminal::stderr();
            if style.pretty() {
                writeln!(err, "{}", style.failed(&e.to_string()))?;
            } else {
                writeln!(err, "{e}")?;
            }
            return Ok(Outcome::Rejected);
        }
    };
    match result["value"].as_str() {
        Some("null") => Ok(Outcome::Unit),
        Some(text) => {
            writeln!(out, "{text}")?;
            Ok(Outcome::Value)
        }
        None => {
            writeln!(err, "Result exceeds JSON limits")?;
            Ok(Outcome::Rejected)
        }
    }
}
