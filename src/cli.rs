use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

use ubi_lang::{
    format_source, terminal, BuildResult, CheckResult, CliInvocationError, Compiler, Diagnostic,
    EditError, FunctionBodyEdit, ParseCache, RustTarget, Severity, SourceError, Span, MAX_MODULES,
    MAX_PROJECT_BYTES, MAX_SOURCE_BYTES,
};

#[cfg(test)]
#[path = "edit_transaction_tests.rs"]
mod edit_transaction_tests;
#[cfg(all(test, feature = "native-ui"))]
#[path = "ui_service_tests.rs"]
mod ui_service_tests;

#[path = "api_docs.rs"]
mod api_docs;
#[path = "deps.rs"]
mod deps;
pub(crate) use deps::desktop_starter;

#[path = "cli_files.rs"]
mod cli_files;
#[path = "program.rs"]
pub(crate) mod program;
#[path = "repl.rs"]
mod repl;
#[path = "screens.rs"]
mod screens;

#[path = "mobile/profile.rs"]
mod mobile_profile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Check,
    Test,
    Dependencies(&'static str),
    Inspect,
    Doc,
    Edit,
    Build,
    Run,
    Dev,
    Serve,
    Init,
    Package,
    Format,
    Version,
    Ui,
}

#[derive(Debug)]
struct Arguments {
    command: Command,
    operands: Vec<String>,
    entry: Option<String>,
    target: Option<String>,
    root: Option<PathBuf>,
    out_dir: Option<PathBuf>,
    rust_backend: Option<RustTarget>,
    compiled: bool,
    app: bool,
    mobile_ui: bool,
    native_preview: bool,
    state_key: Option<String>,
    services: bool,
    fast: bool,
    mobile_config: Option<mobile_profile::Profile>,
    branding: crate::standalone::Branding,
    json: bool,
    function: Option<String>,
    list_tests: bool,
    watch: bool,
    fail_fast: bool,
    filter: Option<String>,
    call_args: Option<String>,
    interpreter: bool,
    file_grants: BTreeMap<String, cli_files::Grant>,
    port: Option<u16>,
    database: Option<PathBuf>,
    origins: Vec<String>,
    limits: ubi_lang::serve::Limits,
    server_build: bool,
    shutdown_stdin: bool,
    #[cfg(feature = "native-ui")]
    timeout_ms: u64,
    format_check: bool,
    smoke: bool,
    style: Option<String>,
    capture: Option<PathBuf>,
    request: Option<PathBuf>,
    apply: bool,
    web: crate::package::WebOptions,
}

/// Help that someone asked for goes to stdout and succeeds.
pub(crate) fn show_help(all: bool, help: Result<String, String>) -> std::process::ExitCode {
    let style = terminal::stdout();
    match help {
        Ok(_) if all && style.pretty() => print!("{}", screens::help(style)),
        Ok(text) => print!("{text}"),
        Err(error) => {
            eprintln!("[error: Ubi CLI]\n{error}");
            return std::process::ExitCode::from(2);
        }
    }
    std::process::ExitCode::SUCCESS
}

pub(crate) fn run(
    arguments: impl IntoIterator<Item = OsString>,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> u8 {
    match run_inner(arguments, stdout, stderr) {
        Ok(status) => status,
        Err(message) => {
            let style = terminal::stderr();
            let _ = if style.pretty() {
                writeln!(stderr, "{}", style.failed(&message))
            } else {
                writeln!(stderr, "[error: Ubi CLI]\n{message}")
            };
            2
        }
    }
}

fn run_inner(
    arguments: impl IntoIterator<Item = OsString>,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<u8, String> {
    let mut args = arguments.into_iter().peekable();
    let started = Instant::now();
    if terminal::stderr().pretty() && args.peek().is_none() {
        write!(stderr, "{}", screens::help(terminal::stderr())).map_err(|e| e.to_string())?;
        return Ok(2);
    }
    if matches!(
        args.peek().and_then(|s| s.to_str()),
        Some("repl" | "script")
    ) {
        return repl::run(args, stdout, stderr).map_err(|e| e.to_string());
    }
    let mut arguments = parse_arguments(args)?;
    if arguments.command == Command::Dependencies("doctor") {
        if !arguments.operands.is_empty() {
            return Err("doctor accepts only --json".into());
        }
        let path = std::env::var_os("PATH").unwrap_or_default();
        let tools: BTreeMap<_, _> = [
            "node",
            "npm",
            "cargo",
            "rustc",
            "rustup",
            "git",
            "java",
            "adb",
            "xcodebuild",
        ]
        .into_iter()
        .map(|tool| {
            let found = std::env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .any(|dir| {
                    let file = dir.join(tool);
                    if cfg!(windows) {
                        ["exe", "cmd", "bat"]
                            .iter()
                            .any(|ext| file.with_extension(ext).is_file())
                    } else {
                        file.is_file()
                    }
                });
            (tool, found)
        })
        .collect();
        if arguments.json {
            writeln!(stdout,"{}",serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"os":std::env::consts::OS,"tools":tools})).map_err(|e|e.to_string())?;
        } else if terminal::stdout().pretty() {
            write!(stdout, "{}", screens::doctor(terminal::stdout(), tools))
                .map_err(|e| e.to_string())?;
        } else {
            writeln!(
                stdout,
                "Ubi {} on {}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS
            )
            .map_err(|e| e.to_string())?;
            for (tool, ok) in tools {
                writeln!(stdout, "{tool}: {}", if ok { "found" } else { "not found" })
                    .map_err(|e| e.to_string())?;
            }
        }
        return Ok(0);
    }
    if arguments.command == Command::Version {
        writeln!(stdout, "ubi {}", env!("CARGO_PKG_VERSION"))
            .map_err(|error| format!("cannot write version: {error}"))?;
        return Ok(0);
    }
    let working_directory = std::env::current_dir()
        .map_err(|error| format!("cannot read current working directory: {error}"))?;
    if arguments.command == Command::Init {
        let destination = working_directory.join(arguments.entry.as_deref().unwrap());
        let template = arguments
            .operands
            .first()
            .map_or("universal", String::as_str);
        crate::package::init(&destination, template)?;
        let steps = match template {
            "api" => "ubi serve --db tasks.sqlite",
            "universal" => "ubi dev --desktop\n  ubi dev --web\n  ubi dev --android --native\n  ubi dev --ios --native\nSee README.md for preview requirements.",
            "desktop" => "ubi dev\n  ubi dev --web\n  ubi package --target desktop --services",
            "library" => "ubi check lib.ubi\n  ubi build lib.ubi",
            "cli" => "ubi run src/main.ubi\n  ubi package --target cli",
            "mobile" => "ubi check --target mobile\n  ubi package --target mobile",
            _ => "ubi dev\n  ubi check --target web\n  ubi package --target cli",
        };
        let style = terminal::stdout();
        if style.pretty() {
            let folder = arguments.entry.as_deref().unwrap();
            write!(
                stdout,
                "{}",
                screens::created(style, folder, template, steps)
            )
            .map_err(|error| format!("cannot write project instructions: {error}"))?;
            return Ok(0);
        }
        writeln!(
            stdout,
            "Created Ubi project: {}\nFrom that directory:\n  ubi test\n  {steps}",
            destination.display()
        )
        .map_err(|error| format!("cannot write project instructions: {error}"))?;
        return Ok(0);
    }
    let root_argument = arguments.root.as_deref().unwrap_or(&working_directory);
    let root = fs::canonicalize(root_argument).map_err(|error| {
        format!(
            "cannot open project root `{}`: {error}",
            root_argument.display()
        )
    })?;
    if !root.is_dir() {
        return Err(format!(
            "project root is not a directory: {}",
            root.display()
        ));
    }
    if let Command::Dependencies(command) = arguments.command {
        let status = deps::run(&root, command, &arguments.operands, stdout)?;
        let name = arguments.operands.first().map_or("", String::as_str);
        let dry = arguments.operands.last().is_some_and(|s| s == "--dry-run");
        let text = match command {
            "add" => format!("Added {name}"),
            "remove" => format!("Removed {name}"),
            "install" => "Installed locked packages".into(),
            "generate" if !dry => "Generated the files above".into(),
            "verify" => "Packages match ubi.lock".into(),
            _ => return Ok(status),
        };
        finish(stderr, status, false, started, &text)?;
        return Ok(status);
    }
    let (entry, target) = match &arguments.entry {
        None if arguments.command == Command::Dev => {
            let selected = arguments.target.as_deref();
            if selected == Some("server")
                || (selected.is_none()
                    && !root
                        .join("ubi.json")
                        .try_exists()
                        .map_err(|e| e.to_string())?
                    && root.join("main.ubi").is_file())
            {
                ("main.ubi".to_owned(), Some("server".into()))
            } else {
                let (entry, platform) = crate::project::development(&root, selected)?;
                (entry, Some(platform))
            }
        }
        None if arguments.command == Command::Serve => ("main.ubi".to_owned(), None),
        None if arguments.command == Command::Package
            && arguments.target.as_deref() == Some("server") =>
        {
            ("main.ubi".to_owned(), arguments.target.clone())
        }
        None if arguments.command == Command::Test => ("tests/main.ubi".to_owned(), None),
        // API projects have no ubi.json. `dev`, `serve` and `package` use main.ubi too.
        None if matches!(
            arguments.command,
            Command::Check | Command::Inspect | Command::Format
        ) && arguments.target.is_none()
            && crate::project::missing(&root)?
            && root.join("main.ubi").is_file() =>
        {
            ("main.ubi".to_owned(), None)
        }
        Some(entry) => (
            entry.clone(),
            if matches!(arguments.command, Command::Package | Command::Dev) {
                arguments.target.clone()
            } else {
                None
            },
        ),
        None => {
            if arguments.command == Command::Format {
                (crate::project::entry(&root)?, None)
            } else {
                let (entry, target) = crate::project::select(&root, arguments.target.as_deref())?;
                (entry, Some(target))
            }
        }
    };
    if !valid_source_id(&entry) {
        return Err(format!(
            "entry must be a canonical root-relative .ubi source ID: {}",
            entry
        ));
    }

    let dev = arguments.command == Command::Dev;
    if dev {
        let platform = target.as_deref().unwrap_or("web");
        if arguments.native_preview {
            if !matches!(platform, "android" | "ios") || arguments.database.is_some() {
                return Err(
                    "dev --native requires --android or --ios and does not accept --db".into(),
                );
            }
            #[cfg(feature = "native-ui")]
            return crate::dev::mobile::run(&root, &entry, platform, arguments.port.unwrap_or(0));
            #[cfg(not(feature = "native-ui"))]
            return Err(
                "Native mobile preview requires a CLI built with --features native-ui".into(),
            );
        }
        if arguments.database.is_some() && platform != "server" {
            return Err("dev --db requires the server target".into());
        }
        if matches!(platform, "cli" | "desktop") && arguments.port.is_some() {
            return Err(format!("--port is not used by {platform}"));
        }
        match platform {
            "server" => arguments.command = Command::Serve,
            "desktop" => arguments.command = Command::Ui,
            "cli" => arguments.watch = true,
            _ => {
                return crate::dev::serve(
                    &root,
                    &entry,
                    platform,
                    arguments.port.unwrap_or(3000),
                    stdout,
                    stderr,
                )
            }
        }
    }
    if arguments.watch {
        let mut previous = None;
        loop {
            let loaded = load_compiler(&root, &entry);
            let snapshot = loaded
                .as_ref()
                .map(Compiler::source_revisions)
                .map_err(Clone::clone);
            if previous.as_ref() != Some(&snapshot) {
                previous = Some(snapshot);
                match loaded {
                    Ok(c) if dev => {
                        if let Err(error) = run_interpreter(
                            &c,
                            &entry,
                            &mut arguments,
                            &working_directory,
                            stdout,
                            stderr,
                        ) {
                            write_failure(stderr, &error)?;
                        }
                    }
                    Ok(c) => {
                        run_tests(&c, &entry, &arguments, stdout, stderr)?;
                    }
                    Err(error) => write_failure(stderr, &error)?,
                }
                stdout.flush().map_err(|e| e.to_string())?;
                let style = terminal::stderr();
                if style.pretty() {
                    let text = "Watching for changes. Press Ctrl+C to stop.";
                    writeln!(stderr, "\n{}", style.dim(text)).map_err(|e| e.to_string())?;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }
    let compiler = load_compiler(&root, &entry)?;

    if arguments.command == Command::Ui {
        #[cfg(feature = "native-ui")]
        {
            let runtime = compiler.runtime().map_err(|diagnostics| {
                diagnostics
                    .iter()
                    .map(|d| d.message.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            })?;
            if dev {
                crate::dev::check_ui(&compiler, &entry)?;
            }
            let files: Option<ubi_lang::ui::FileAdapter> = if arguments.file_grants.is_empty() {
                None
            } else {
                Some(Box::new(cli_files::adapter(
                    &working_directory,
                    arguments.file_grants,
                )?))
            };
            let mut app = ubi_lang::ui::NativeApplication::with_io(
                runtime,
                entry.clone(),
                arguments
                    .style
                    .as_deref()
                    .map(str::parse::<ubi_ui_platform::PreviewStyle>)
                    .transpose()
                    .map_err(|e| e.to_string())?,
                arguments.database.as_deref(),
                &arguments.origins,
                std::time::Duration::from_millis(arguments.timeout_ms),
                files,
            )
            .map_err(|e| e.to_string())?;
            if dev {
                let mut changes = crate::dev::changes(&root, &entry, &compiler);
                let (send, updates) = std::sync::mpsc::sync_channel(1);
                app.watch(entry.clone(), updates)
                    .map_err(|e| e.to_string())?;
                let style = terminal::stdout();
                if style.pretty() {
                    let text = style.banner(
                        &crate::dev::project_title(&root),
                        &[("Entry", &entry), ("Target", "desktop")],
                        "Save a file to reload. Close the window to stop.",
                    );
                    writeln!(stdout, "{text}").map_err(|e| e.to_string())?;
                }
                let mut pause = ubi_lang::serve::watch_pause(std::time::Duration::ZERO);
                std::thread::spawn(move || loop {
                    std::thread::sleep(pause);
                    let checked = Instant::now();
                    let update = changes();
                    pause = ubi_lang::serve::watch_pause(checked.elapsed());
                    if let Some(c) = update {
                        if let Err(e) = crate::dev::check_ui(&c, &entry) {
                            terminal::report_failed(
                                &format!("Reload rejected: {e}"),
                                &format!("{e}\n  Keeping the current screen."),
                            );
                            continue;
                        }
                        if let Ok(runtime) = c.runtime() {
                            if send.send(runtime).is_err() {
                                break;
                            }
                        }
                    }
                });
            }
            if let Some(path) = arguments.capture {
                let adapter = ubi_ui_platform::capture(&app, &path, 1100, 820, false)
                    .map_err(|e| e.to_string())?;
                writeln!(
                    stdout,
                    "Native capture: {} (GPU: {adapter})",
                    path.display()
                )
                .map_err(|e| e.to_string())?;
            } else {
                ubi_ui_platform::run(
                    app,
                    ubi_ui_platform::Options {
                        smoke: arguments.smoke,
                        ..Default::default()
                    },
                )
                .map_err(|e| e.to_string())?;
            }
            return Ok(0);
        }
        #[cfg(not(feature = "native-ui"))]
        {
            let _ = (arguments.smoke, arguments.capture, arguments.style);
            return Err("native UI requires building with `cargo run --features native-ui -- ui <entry.ubi> --root <root>`".into());
        }
    }

    match arguments.command {
        Command::Test => run_tests(&compiler, &entry, &arguments, stdout, stderr),
        Command::Run if arguments.interpreter => run_interpreter(
            &compiler,
            &entry,
            &mut arguments,
            &working_directory,
            stdout,
            stderr,
        ),
        Command::Edit => edit_project(&root, &entry, &compiler, &arguments, stdout, stderr),
        Command::Doc => match compiler.inspect() {
            Ok(s) => {
                stdout
                    .write_all(api_docs::render(&s).as_bytes())
                    .map_err(|e| e.to_string())?;
                Ok(0)
            }
            Err(d) => report(&compiler, &d, false, stdout, stderr),
        },
        Command::Inspect => match compiler.inspect() {
            Ok(summary) => {
                serde_json::to_writer(&mut *stdout, &summary)
                    .map_err(|error| format!("cannot write summary to stdout: {error}"))?;
                stdout
                    .write_all(b"\n")
                    .map_err(|error| format!("cannot write summary to stdout: {error}"))?;
                Ok(0)
            }
            Err(diagnostics) => report(&compiler, &diagnostics, arguments.json, stdout, stderr),
        },
        Command::Check => {
            let check = compiler.check();
            let status = report_check(&compiler, &check, arguments.json, stdout, stderr)?;
            let text = format!("Checked {}", sources_label(&compiler, &entry));
            finish(stderr, status, arguments.json, started, &text)?;
            Ok(status)
        }
        Command::Dev | Command::Ui => unreachable!(),
        Command::Init | Command::Version | Command::Dependencies(_) => unreachable!(),
        Command::Format => format_project(&root, &compiler, arguments.format_check, stdout, stderr),
        Command::Serve => {
            let check = compiler.check();
            if has_errors(&check.diagnostics) {
                return report_check(&compiler, &check, false, stdout, stderr);
            }
            if dev {
                return ubi_lang::serve::develop(
                    &compiler,
                    &entry,
                    arguments.port.unwrap_or(3000),
                    arguments.database,
                    crate::dev::changes(&root, &entry, &compiler),
                );
            }
            ubi_lang::serve::start(
                &compiler,
                &entry,
                arguments.port.unwrap_or(3000),
                arguments.database,
                arguments.origins,
                arguments.limits,
                arguments.shutdown_stdin,
            )
        }
        Command::Build | Command::Run | Command::Package => {
            let out_dir = match arguments.out_dir.as_deref() {
                Some(out_dir) if out_dir.is_absolute() => out_dir.to_path_buf(),
                Some(out_dir) => working_directory.join(out_dir),
                None => match &target {
                    Some(target) if arguments.command == Command::Package => {
                        let dist = root.join(".ubi-dist").join(target);
                        if arguments.rust_backend.is_some() || target == "server" {
                            dist.join("standalone")
                        } else {
                            dist
                        }
                    }
                    Some(target) => root.join(".ubi-build").join(target),
                    None => root.join(".ubi-build"),
                },
            };
            let place = screens::shown(&out_dir, &working_directory);
            let built = if arguments.command == Command::Package {
                format!("Packaged {entry} into {place}")
            } else {
                format!("Built {entry} into {place}")
            };
            if arguments.server_build {
                let check = compiler.check();
                if has_errors(&check.diagnostics) {
                    return report_check(&compiler, &check, arguments.json, stdout, stderr);
                }
                server_project(&compiler, &entry, &out_dir)?;
                let status = report_check(&compiler, &check, arguments.json, stdout, stderr)?;
                finish(stderr, status, arguments.json, started, &built)?;
                return Ok(status);
            }
            if arguments.command == Command::Package {
                if let Some(kind) = bundle_kind(target.as_deref(), &arguments)? {
                    let check = match kind {
                        // The compiled route's entry rules, without running rustc.
                        crate::bundle::Kind::Cli => {
                            compiler.rust_source(&entry, RustTarget::Native).0
                        }
                        _ => compiler.check(),
                    };
                    if !has_errors(&check.diagnostics) {
                        package_bundle(&compiler, &root, &entry, kind, &out_dir, &arguments)?;
                    }
                    let status = report_check(&compiler, &check, arguments.json, stdout, stderr)?;
                    finish(stderr, status, arguments.json, started, &built)?;
                    return Ok(status);
                }
            }
            if let Some(backend) = arguments.rust_backend {
                if target.as_deref().is_some_and(|t| match backend {
                    RustTarget::Desktop => t != "desktop",
                    RustTarget::Android | RustTarget::Ios => t != "mobile",
                    RustTarget::Wasm => !matches!(t, "cli" | "web"),
                    _ => t != "cli",
                }) {
                    return Err("Use an explicit entry or a matching project target".into());
                }
                #[cfg(feature = "cranelift")]
                let skipped = if arguments.fast && arguments.command == Command::Build {
                    match fast_build(&compiler, &entry, &out_dir) {
                        Ok(()) => {
                            let check = compiler.check();
                            let status =
                                report_check(&compiler, &check, arguments.json, stdout, stderr)?;
                            finish(stderr, status, arguments.json, started, &built)?;
                            return Ok(status);
                        }
                        Err(reason) => Some(reason),
                    }
                } else {
                    None
                };
                let emission = if arguments.mobile_ui {
                    RustTarget::Desktop
                } else {
                    backend
                };
                let (checked, source) = if arguments.services {
                    let checked = compiler.check();
                    let source = if has_errors(&checked.diagnostics) {
                        None
                    } else {
                        Some(desktop_services(
                            &compiler,
                            &entry,
                            arguments.branding.app(&root)?.as_deref(),
                        )?)
                    };
                    (checked, source)
                } else {
                    compiler.rust_source(&entry, emission)
                };
                if let Some(source) = source {
                    if arguments.command == Command::Package {
                        let dir = crate::package::output_directory(&out_dir)?;
                        compile_platform(&dir, backend, &source, &arguments)?;
                    } else if backend == RustTarget::Desktop {
                        desktop_project(
                            &out_dir,
                            &source,
                            None,
                            arguments.state_key.as_deref(),
                            arguments.services,
                        )?;
                    } else if backend == RustTarget::Library {
                        write_artifacts(&out_dir, &BTreeMap::from([("ubi.rs".into(), source)]))?;
                    } else {
                        compile_platform(&out_dir, backend, &source, &arguments)?;
                        #[cfg(feature = "cranelift")]
                        if let Some(reason) = skipped.filter(|_| !arguments.json) {
                            writeln!(stderr, "Compiled with Rust instead: {reason}")
                                .map_err(|e| e.to_string())?;
                        }
                    }
                }
                let status = report(
                    &compiler,
                    &checked.diagnostics,
                    arguments.json,
                    stdout,
                    stderr,
                )?;
                finish(stderr, status, arguments.json, started, &built)?;
                return Ok(status);
            }
            let build = compiler.build();
            if has_errors(&build.diagnostics) {
                return report_build(&compiler, &build, arguments.json, stdout, stderr);
            }
            let files = build
                .javascript
                .as_ref()
                .ok_or_else(|| "compiler produced no JavaScript output".to_owned())?;
            if arguments.command == Command::Package {
                crate::package::package(
                    &compiler,
                    &root,
                    &entry,
                    target.as_deref().unwrap(),
                    &out_dir,
                    files,
                    arguments.web,
                )?;
            } else {
                write_artifacts(&out_dir, files)?;
            }
            if arguments.command == Command::Run {
                report_build(&compiler, &build, false, stdout, stderr)?;
                let module = fs::canonicalize(
                    out_dir.join(entry.strip_suffix(".ubi").unwrap().to_owned() + ".mjs"),
                )
                .map_err(|error| format!("cannot open generated entry: {error}"))?;
                let function = arguments.function.as_deref().unwrap_or("main");
                let rejects = compiler
                    .runtime()
                    .is_ok_and(|runtime| runtime.rejects_input(&entry, function));
                let output = std::process::Command::new("node")
                    .arg("--eval")
                    .arg(NODE_RUNNER)
                    .arg("--")
                    .arg(module)
                    .arg(function)
                    .arg(arguments.call_args.as_deref().unwrap_or("[]"))
                    .arg(if rejects { "rejects" } else { "" })
                    .output()
                    .map_err(|error| format!("cannot launch Node.js; install Node.js or select `ubi run --engine interpreter`: {error}"))?;
                stdout
                    .write_all(&output.stdout)
                    .map_err(|error| format!("cannot write run output: {error}"))?;
                stderr
                    .write_all(&output.stderr)
                    .map_err(|error| format!("cannot write run errors: {error}"))?;
                return Ok(match output.status.code() {
                    Some(0) => 0,
                    Some(2) => 2,
                    Some(1) => 1,
                    _ => 2,
                });
            }
            let status = report_build(&compiler, &build, arguments.json, stdout, stderr)?;
            finish(stderr, status, arguments.json, started, &built)?;
            Ok(status)
        }
    }
}

/// Says that a quiet command worked. Pipes stay silent, as scripts expect.
fn finish(
    stderr: &mut impl Write,
    status: u8,
    json: bool,
    started: Instant,
    text: &str,
) -> Result<(), String> {
    let style = terminal::stderr();
    if status != 0 || json || !style.pretty() {
        return Ok(());
    }
    let time = style.dim(&format!("in {}", terminal::elapsed(started)));
    writeln!(stderr, "{} {time}", style.done(text)).map_err(|e| e.to_string())
}

fn write_failure(stderr: &mut impl Write, error: &str) -> Result<(), String> {
    let style = terminal::stderr();
    if style.pretty() {
        writeln!(stderr, "{}", style.failed(error))
    } else {
        writeln!(stderr, "{error}")
    }
    .map_err(|e| e.to_string())
}

/// The entry and how many files it brings in.
fn sources_label(compiler: &Compiler, entry: &str) -> String {
    match compiler.source_revisions().len() - 1 {
        0 => entry.to_owned(),
        1 => format!("{entry} and 1 import"),
        imports => format!("{entry} and {imports} imports"),
    }
}

fn parse_arguments(arguments: impl IntoIterator<Item = OsString>) -> Result<Arguments, String> {
    let mut args = arguments
        .into_iter()
        .map(|argument| {
            argument
                .into_string()
                .map_err(|_| "command-line arguments must be valid Unicode".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter();
    let command = match args.next().as_deref() {
        Some("doctor") => Command::Dependencies("doctor"),
        Some("check") => Command::Check,
        Some("test") => Command::Test,
        Some("generate") => Command::Dependencies("generate"),
        Some("publish") => Command::Dependencies("publish"),
        Some("search") => Command::Dependencies("search"),
        Some("add") => Command::Dependencies("add"),
        Some("outdated") => Command::Dependencies("outdated"),
        Some("update") => Command::Dependencies("update"),
        Some("info") => Command::Dependencies("info"),
        Some("tree") => Command::Dependencies("tree"),
        Some("verify") => Command::Dependencies("verify"),
        Some("list") => Command::Dependencies("list"),
        Some("remove") => Command::Dependencies("remove"),
        Some("install") => Command::Dependencies("install"),
        Some("build") => Command::Build,
        Some("run") => Command::Run,
        Some("doc") => Command::Doc,
        Some("inspect") => Command::Inspect,
        Some("edit") => Command::Edit,
        Some("dev") => Command::Dev,
        Some("serve") => Command::Serve,
        Some("new") | Some("init") => Command::Init,
        Some("package") => Command::Package,
        Some("fmt") => Command::Format,
        Some("ui") => Command::Ui,
        Some("--version") => Command::Version,
        _ => return Err(crate::help::unknown()),
    };

    let mut entry = None;
    let mut operands = Vec::new();
    let mut target = None;
    let mut root = None;
    let mut out_dir = None;
    let mut backend = None;
    let mut standalone = false;
    let mut compiled = false;
    let mut services = false;
    let mut fast = false;
    let mut app = false;
    let mut mobile_ui = false;
    let mut native_preview = false;
    let mut state_key = None;
    let mut mobile_config = None;
    let mut branding = crate::standalone::Branding::default();
    let mut json = false;
    let mut function = None;
    let mut list_tests = false;
    let mut watch = false;
    let mut fail_fast = false;
    let mut filter = None;
    let mut call_args = None;
    let mut engine = None;
    let mut file_grants = BTreeMap::new();
    let mut port = None;
    let mut database = None;
    let mut origins = Vec::new();
    let mut max_body = None;
    let mut max_steps = None;
    let mut server_build = false;
    let mut shutdown_stdin = false;
    let mut timeout_ms = None;
    let mut format_check = false;
    let mut smoke = false;
    let mut style = None;
    let mut capture = None;
    let mut request = None;
    let mut apply = false;
    let mut web = crate::package::WebOptions::default();
    while let Some(argument) = args.next() {
        if command == Command::Version {
            return Err("`--version` accepts no additional arguments".to_owned());
        }
        if command == Command::Init
            && argument == "--template"
            && entry.is_some()
            && operands.is_empty()
        {
            operands.push(args.next().ok_or("missing template name")?);
            continue;
        }
        if command == Command::Init && (argument.starts_with('-') || entry.is_some()) {
            return Err("expected `new <directory>` or `init <directory>`".to_owned());
        }
        match argument.as_str() {
            value
                if matches!(command, Command::Dependencies(_))
                    && value != "--root"
                    && !(command == Command::Dependencies("doctor") && value == "--json") =>
            {
                if value.starts_with('-')
                    && !(command == Command::Dependencies("add") && value == "--source")
                    && !(matches!(command, Command::Dependencies("generate" | "update"))
                        && value == "--dry-run")
                {
                    return Err(format!("unknown option: {value}"));
                }
                operands.push(argument);
            }
            "--request" if command == Command::Edit && request.is_none() => {
                request = Some(PathBuf::from(
                    args.next().ok_or("`--request` needs a JSON file path")?,
                ));
            }
            "--request" if command == Command::Edit => {
                return Err("`--request` may be specified only once".into())
            }
            "--apply" if command == Command::Edit && !apply => apply = true,
            "--apply" if command == Command::Edit => {
                return Err("`--apply` may be specified only once".into())
            }
            "--style" if command == Command::Ui && style.is_none() => {
                style = Some(args.next().ok_or("--style requires a style snapshot")?)
            }
            "--smoke" if command == Command::Ui && !smoke => smoke = true,
            "--capture" if command == Command::Ui && capture.is_none() => {
                capture = Some(PathBuf::from(
                    args.next().ok_or("`--capture` needs a new PNG path")?,
                ));
            }
            "--check" if command == Command::Format && !format_check => format_check = true,
            "--check" if command == Command::Format => {
                return Err("`--check` may be specified only once".to_owned())
            }
            "--timeout-ms" if command == Command::Ui && timeout_ms.is_none() => {
                timeout_ms = Some(
                    args.next()
                        .and_then(|s| s.parse::<u64>().ok())
                        .filter(|ms| (1..=600000).contains(ms))
                        .ok_or("--timeout-ms expects 1 to 600000")?,
                );
            }
            "--max-body" if command == Command::Serve && max_body.is_none() => {
                max_body = Some(
                    args.next()
                        .and_then(|v| v.parse::<usize>().ok())
                        .filter(|n| *n <= 4194304)
                        .ok_or("--max-body expects 0 to 4194304 bytes")?,
                );
            }
            "--max-steps" if command == Command::Serve && max_steps.is_none() => {
                max_steps = Some(ubi_lang::serve::Limits::parse_steps(
                    args.next().as_deref(),
                )?);
            }
            "--allow-origin" if matches!(command, Command::Ui | Command::Serve) => {
                let origin = args
                    .next()
                    .ok_or("--allow-origin needs an HTTP(S) origin")?;
                if !origin.starts_with("https://") && !origin.starts_with("http://") {
                    return Err("--allow-origin needs an HTTP(S) origin".into());
                }
                origins.push(origin);
            }
            "--db"
                if matches!(command, Command::Serve | Command::Ui | Command::Dev)
                    && database.is_none() =>
            {
                let path = args.next().ok_or("`--db` needs a SQLite file path")?;
                if path.is_empty() || path.starts_with('-') {
                    return Err("`--db` needs a SQLite file path".into());
                }
                database = Some(PathBuf::from(path));
            }
            "--port" if matches!(command, Command::Dev | Command::Serve) => {
                if port.is_some() {
                    return Err("`--port` may be specified only once".to_owned());
                }
                port = Some(
                    args.next()
                        .ok_or("`--port` needs a number")?
                        .parse::<u16>()
                        .map_err(|_| "`--port` must be between 0 and 65535")?,
                );
            }

            "--engine" if command == Command::Run => {
                if engine.is_some() {
                    return Err("`--engine` may be specified only once".into());
                }
                engine = Some(match args.next().as_deref() {
                    Some("node") => false,
                    Some("interpreter") => true,
                    _ => return Err("`--engine` expects node or interpreter".into()),
                });
            }
            "--read-file" | "--create-file" if matches!(command, Command::Run | Command::Ui) => {
                let pair = args
                    .next()
                    .ok_or_else(|| format!("`{argument}` needs key=path"))?;
                let (key, path) = pair
                    .split_once('=')
                    .ok_or_else(|| format!("`{argument}` needs key=path"))?;
                cli_files::insert_grant(&mut file_grants, key, path, argument == "--create-file")?;
            }
            "--function" | "--args"
                if command == Command::Run
                    || (command == Command::Test && argument == "--function") =>
            {
                let slot = if argument == "--function" {
                    &mut function
                } else {
                    &mut call_args
                };
                if slot.is_some() {
                    return Err(format!("`{argument}` may be specified only once"));
                }
                let value = args
                    .next()
                    .ok_or_else(|| format!("`{argument}` needs a value"))?;
                if argument == "--args" {
                    let parsed: serde_json::Value = serde_json::from_str(&value)
                        .map_err(|error| format!("invalid --args JSON array: {error}"))?;
                    if !parsed.is_array() {
                        return Err("`--args` must be a JSON array".to_owned());
                    }
                } else if value.is_empty() {
                    return Err("`--function` needs a nonempty name".to_owned());
                }
                *slot = Some(value);
            }
            "--function" => return Err("`--function` requires `run` or `test`".into()),
            "--args" => return Err("`--args` is valid only for `run`".into()),
            "--watch" if command == Command::Test && !watch => watch = true,
            "--list" if command == Command::Test && !list_tests => list_tests = true,
            "--fail-fast" if command == Command::Test && !fail_fast => fail_fast = true,
            "--filter" if command == Command::Test && filter.is_none() => {
                let value = args.next().ok_or("--filter requires a name fragment")?;
                if value.is_empty() || value.starts_with('-') {
                    return Err("--filter requires a nonempty name fragment".into());
                }
                filter = Some(value);
            }
            "--json" if !json => json = true,
            "--json" => return Err("`--json` may be specified only once".to_owned()),
            "--app-name" if command == Command::Package && branding.name.is_none() => {
                branding.name = Some(args.next().ok_or("--app-name requires a name")?)
            }
            "--app-version" if command == Command::Package && branding.version.is_none() => {
                branding.version = Some(args.next().ok_or("--app-version requires a version")?)
            }
            "--publisher" if command == Command::Package && branding.publisher.is_none() => {
                branding.publisher = Some(args.next().ok_or("--publisher requires a name")?)
            }
            "--icon" if command == Command::Package && branding.icon.is_none() => {
                branding.icon = Some(PathBuf::from(
                    args.next().ok_or("--icon requires an ICO path")?,
                ))
            }
            "--msi" if command == Command::Package && !branding.msi => branding.msi = true,
            "--static" if command == Command::Package && !web.html_only => web.html_only = true,
            "--check-links" if command == Command::Package && !web.check_links => {
                web.check_links = true
            }
            "--services" if matches!(command, Command::Package | Command::Build) && !services => {
                services = true
            }
            "--fast" if matches!(command, Command::Package | Command::Build) && !fast => {
                fast = true
            }
            "--standalone" if command == Command::Package => {
                if standalone {
                    return Err("`--standalone` may be specified only once".into());
                }
                standalone = true;
            }
            "--app" if command == Command::Build && !app => app = true,
            "--ui" if command == Command::Build && !mobile_ui => mobile_ui = true,
            "--mobile-config" if command == Command::Build && mobile_config.is_none() => {
                mobile_config = Some(mobile_profile::Profile::read(
                    &args.next().ok_or("--mobile-config requires a JSON file")?,
                )?);
            }
            "--state-key" if command == Command::Build && state_key.is_none() => {
                let key = args.next().ok_or("--state-key requires a name")?;
                if key.is_empty()
                    || key.len() > 64
                    || !key
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                {
                    return Err("--state-key requires 1-64 ASCII letters, digits, dots, underscores or hyphens".into());
                }
                state_key = Some(key);
            }
            "--shutdown-stdin" if command == Command::Serve && !shutdown_stdin => {
                shutdown_stdin = true
            }
            "--backend" if command == Command::Build => {
                if backend.is_some() {
                    return Err("`--backend` may be specified only once".into());
                }
                backend = Some(match args.next().as_deref() {
                    Some("server") => {server_build=true;None},
                    Some("rust") => Some(RustTarget::Library),
                    Some("native") => Some(RustTarget::Native),
                    Some("desktop") => Some(RustTarget::Desktop),
                    Some("android") => Some(RustTarget::Android),
                    Some("ios") => Some(RustTarget::Ios),
                    Some("wasm") => Some(RustTarget::Wasm),
                    Some("javascript") => None,
                    _ => {
                        return Err(
                            "`--backend` expects javascript, rust, native, desktop, android, ios, server or wasm".into(),
                        )
                    }
                });
            }
            "--backend" if command == Command::Package && !compiled => {
                if args.next().as_deref() != Some("native") {
                    return Err("package accepts only `--backend native`".into());
                }
                compiled = true;
            }
            "--native" if command == Command::Dev && !native_preview => native_preview = true,
            "--web" | "--desktop" | "--android" | "--ios" | "--cli" | "--server"
                if command == Command::Dev =>
            {
                if target.replace(argument[2..].to_owned()).is_some() {
                    return Err("select only one development target".into());
                }
            }
            "--target" => {
                if command == Command::Serve {
                    return Err("`serve` uses native HTTP; omit --target".into());
                }
                if command == Command::Test {
                    return Err("`test` uses the native interpreter; omit --target".into());
                }
                if command == Command::Ui {
                    return Err("`ui` uses the native desktop backend; omit --target".into());
                }
                if command == Command::Format {
                    return Err("`--target` is not supported by `fmt`".to_owned());
                }
                if target.is_some() {
                    return Err("`--target` may be specified only once".to_owned());
                }
                let platform = args
                    .next()
                    .ok_or_else(|| "`--target` needs a target".to_owned())?;
                if !crate::project::valid_target(&platform)
                    && !(command == Command::Package && platform == "server")
                    && !(command == Command::Dev
                        && matches!(platform.as_str(), "android" | "ios" | "server"))
                {
                    let expected = if command == Command::Dev {
                        "web, desktop, mobile, android, ios, cli, or server"
                    } else {
                        "web, mobile, desktop, or cli"
                    };
                    return Err(format!("unknown target: {platform}; expected {expected}"));
                }
                target = Some(platform);
            }
            "--root" => {
                if root.is_some() {
                    return Err("`--root` may be specified only once".to_owned());
                }
                root = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| "`--root` needs a directory".to_owned())?,
                ));
            }
            "--out-dir" if matches!(command, Command::Build | Command::Package) => {
                if out_dir.is_some() {
                    return Err("`--out-dir` may be specified only once".to_owned());
                }
                out_dir = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| "`--out-dir` needs a directory".to_owned())?,
                ));
            }
            "--out-dir" => {
                return Err("`--out-dir` is valid only for `build` and `package`".to_owned())
            }
            option if option.starts_with('-') => return Err(format!("unknown option: {option}")),
            value if entry.is_none() => entry = Some(value.to_owned()),
            _ => return Err("expected exactly one entry source ID".to_owned()),
        }
    }

    if command == Command::Init && entry.is_none() {
        return Err("expected `new <directory>` or `init <directory>`".to_owned());
    }
    if command == Command::Edit && request.is_none() {
        return Err("expected `edit [entry.ubi] --request <request.json> [--apply]`".into());
    }
    if command == Command::Package && target.is_none() {
        return Err("expected `package [entry] --target <target>`".to_owned());
    }
    if (web.html_only || web.check_links) && target.as_deref() != Some("web") {
        return Err("--static and --check-links require --target web".into());
    }
    // Desktop packages are always native executables.
    standalone |= command == Command::Package && target.as_deref() == Some("desktop");
    branding.validate(standalone)?;
    if compiled && !(standalone && target.as_deref() == Some("cli")) {
        return Err("package --backend native requires --target cli --standalone".into());
    }
    if list_tests && fail_fast {
        return Err("--list cannot be combined with --fail-fast".into());
    }
    if filter.is_some() && function.is_some() {
        return Err("Choose either --filter or --function".into());
    }
    if mobile_config.is_some() && !mobile_ui {
        return Err("--mobile-config requires --ui".into());
    }
    if mobile_config.as_ref().is_some_and(|p| p.scheduled()) && state_key.is_none() {
        return Err("restoreAuto requires --state-key".into());
    }
    if state_key.is_some() && !mobile_ui && backend != Some(Some(RustTarget::Desktop)) {
        return Err("--state-key requires --ui or --backend desktop".into());
    }
    if mobile_ui && !app {
        return Err("--ui requires --app with --backend android or ios".into());
    }
    if app && !matches!(backend, Some(Some(RustTarget::Android | RustTarget::Ios))) {
        return Err("--app requires --backend android or ios".into());
    }
    let server_package = command == Command::Package && target.as_deref() == Some("server");
    if server_package {
        if !standalone {
            return Err("--target server requires --standalone".into());
        }
        if branding.icon.is_some() || branding.msi || services {
            return Err("--target server does not support --icon, --msi or --services".into());
        }
    } else if standalone {
        backend = Some(Some(match target.as_deref() {
            Some("cli") => RustTarget::Native,
            Some("desktop") => RustTarget::Desktop,
            _ => return Err("--standalone requires --target cli, desktop or server".into()),
        }));
    }
    if services && (backend != Some(Some(RustTarget::Desktop)) || state_key.is_some()) {
        return Err("--services requires a desktop build without --state-key".into());
    }
    if fast && command == Command::Build {
        if backend != Some(Some(RustTarget::Native)) {
            return Err("build --fast requires --backend native".into());
        }
        if !cfg!(feature = "cranelift") {
            return Err(
                "build --fast needs a ubi built with `cargo build --features cranelift`".into(),
            );
        }
    } else if fast && (backend != Some(Some(RustTarget::Desktop)) || branding.msi) {
        return Err("--fast requires a desktop package without --msi".into());
    }
    if command == Command::Ui && (entry.is_none() || (smoke && capture.is_some())) {
        return Err(
            "expected `ui <entry.ubi> [--root <directory>] [--style <snapshot>] [--allow-origin <origin>] [--db <file>] [--smoke | --capture <new.png>]`".into(),
        );
    }

    if !matches!(command, Command::Package | Command::Dev) && entry.is_some() && target.is_some() {
        return Err("`--target` requires project config mode; omit the entry source ID".to_owned());
    }
    if !matches!(
        command,
        Command::Check
            | Command::Dependencies("doctor")
            | Command::Test
            | Command::Inspect
            | Command::Edit
            | Command::Build
            | Command::Package
    ) && json
    {
        return Err(
            "`--json` is supported only by `check`, `test`, `inspect`, `edit`, `build`, and `package`"
                .to_owned(),
        );
    }

    let interpreter = engine.unwrap_or(false);
    if !interpreter && command != Command::Ui && !file_grants.is_empty() {
        return Err("file grants require `run --engine interpreter`".into());
    }
    let limits = ubi_lang::serve::Limits::default();
    Ok(Arguments {
        server_build,
        shutdown_stdin,
        command,
        operands,
        entry,
        target,
        root,
        out_dir,
        rust_backend: backend.flatten(),
        compiled,
        app,
        mobile_ui,
        native_preview,
        state_key,
        services,
        fast,
        mobile_config,
        branding,
        json,
        function,
        list_tests,
        watch,
        fail_fast,
        filter,
        call_args,
        interpreter,
        file_grants,
        port,
        database,
        origins,
        limits: ubi_lang::serve::Limits {
            max_body: max_body.unwrap_or(limits.max_body),
            max_steps: max_steps.unwrap_or(limits.max_steps),
        },
        #[cfg(feature = "native-ui")]
        timeout_ms: timeout_ms.unwrap_or(10000),
        format_check,
        smoke,
        style,
        capture,
        request,
        apply,
        web,
    })
}

fn run_interpreter(
    compiler: &Compiler,
    entry: &str,
    arguments: &mut Arguments,
    cwd: &Path,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<u8, String> {
    let runtime = match compiler.runtime() {
        Ok(runtime) => runtime,
        Err(diagnostics) => return report(compiler, &diagnostics, false, stdout, stderr),
    };
    let values: Vec<serde_json::Value> =
        serde_json::from_str(arguments.call_args.as_deref().unwrap_or("[]"))
            .map_err(|error| format!("invalid --args JSON array: {error}"))?;
    let storage = if arguments.file_grants.is_empty() {
        None
    } else {
        Some(cli_files::adapter(
            cwd,
            std::mem::take(&mut arguments.file_grants),
        )?)
    };
    let function = arguments.function.as_deref().unwrap_or("main");
    match runtime.invoke_cli(entry, function, &values, storage) {
        Ok(serde_json::Value::Null) => Ok(0),
        Ok(value) if runtime.rejects_input(entry, function) => {
            let text = value["values"][0].as_str().unwrap_or_default();
            if value["tag"] == "Ok" {
                writeln!(stdout, "{text}")
                    .map_err(|error| format!("cannot write run output: {error}"))?;
                Ok(0)
            } else {
                writeln!(stderr, "{text}")
                    .map_err(|error| format!("cannot write run errors: {error}"))?;
                Ok(2)
            }
        }
        Ok(value) => {
            let output = runtime.run_output(entry, function, &value);
            writeln!(stdout, "{output}")
                .map_err(|error| format!("cannot write run output: {error}"))?;
            Ok(0)
        }
        Err(CliInvocationError::ProgramFault {
            code,
            message,
            span,
        }) => {
            write_terminal_problem(
                stderr,
                "error",
                code,
                &message,
                span.as_deref(),
                Some(compiler),
            )
            .map_err(|error| format!("cannot write run errors: {error}"))?;
            Ok(1)
        }
        Err(CliInvocationError::Fault(error)) => {
            let style = terminal::stderr();
            if style.pretty() {
                writeln!(stderr, "{}", style.failed(&error.to_string()))
            } else {
                writeln!(stderr, "[error: Ubi runtime]\n{error}")
            }
            .map_err(|error| format!("cannot write run errors: {error}"))?;
            Ok(1)
        }
        Err(CliInvocationError::Invalid(error)) => Err(error),
    }
}

#[test]
fn watch_only_for_tests() {
    let parse = |cmd: &str| parse_arguments([OsString::from(cmd), OsString::from("--watch")]);
    assert!(parse("test").unwrap().watch);
    assert!(parse("run").is_err());
}

fn run_tests(
    compiler: &Compiler,
    entry: &str,
    args: &Arguments,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<u8, String> {
    use ubi_lang::DeclarationSummary;
    let json = args.json;
    let selected = args.function.as_deref();
    let summary = match compiler.inspect() {
        Ok(summary) => summary,
        Err(errors) => return report(compiler, &errors, json, stdout, stderr),
    };
    let mut tests = summary
        .modules
        .into_iter()
        .find(|m| m.id == entry)
        .ok_or("missing test module")?
        .exports;
    tests.retain(|item| {
        item.name.starts_with("test_")
            && selected.is_none_or(|name| name == item.name)
            && args
                .filter
                .as_ref()
                .is_none_or(|part| item.name.contains(part))
            && matches!(item.declaration, DeclarationSummary::Function { .. })
    });
    tests.sort_by_key(|item| item.span.start);
    if args.list_tests {
        if json {
            let names: Vec<_> = tests.iter().map(|t| &t.name).collect();
            writeln!(stdout, "{}", serde_json::json!({"tests":names}))
                .map_err(|e| e.to_string())?;
        } else {
            for test in &tests {
                writeln!(stdout, "{}", test.name).map_err(|e| e.to_string())?;
            }
        }
        return Ok(u8::from(tests.is_empty()));
    }
    let runtime = compiler
        .runtime()
        .map_err(|_| "cannot prepare checked test module")?;
    let style = terminal::stdout();
    let started = Instant::now();
    if style.pretty() && !json {
        writeln!(stdout, "\n  {} {entry}\n", style.bold("Testing")).map_err(|e| e.to_string())?;
    }
    let mut total = 0;
    let mut outcomes = Vec::new();
    let mut passed = 0;
    for test in tests {
        total += 1;
        let error = match test.declaration {
            DeclarationSummary::Function {
                parameters,
                return_type,
                asynchronous: false,
                effects,
            } if parameters.is_empty()
                && effects.is_empty()
                && test.type_parameters.is_empty()
                && return_type == "bool" =>
            {
                match runtime.invoke(entry, &test.name, &[]) {
                    Ok(serde_json::Value::Bool(true)) => None,
                    Ok(_) => Some("returned false".to_owned()),
                    Err(fault) => Some(fault.to_string()),
                }
            }
            // A fresh store for each test, so none can see another's data.
            DeclarationSummary::Function {
                parameters,
                return_type,
                asynchronous: false,
                effects,
            } if matches!(&parameters[..], [store] if store.ty == "Storage")
                && effects == ["storage"]
                && test.type_parameters.is_empty()
                && return_type == "bool" =>
            {
                let store = ubi_lang::serve::memory_storage()?;
                match runtime.invoke_cli(entry, &test.name, &[], Some(store)) {
                    Ok(serde_json::Value::Bool(true)) => None,
                    Ok(_) => Some("returned false".to_owned()),
                    Err(
                        CliInvocationError::Invalid(text)
                        | CliInvocationError::Fault(text)
                        | CliInvocationError::ProgramFault { message: text, .. },
                    ) => Some(text),
                }
            }
            _ => Some("expected a synchronous test: () -> bool, or (store: Storage) -> bool effects(storage)".to_owned()),
        };
        passed += usize::from(error.is_none());
        if json {
            outcomes
                .push(serde_json::json!({"name":test.name,"passed":error.is_none(),"error":error}));
        } else if style.pretty() {
            let line = screens::test_line(style, &test.name, error.as_deref());
            writeln!(stdout, "{line}").map_err(|e| e.to_string())?;
        } else {
            match error {
                Some(reason) => writeln!(stdout, "FAIL {} — {reason}", test.name),
                None => writeln!(stdout, "PASS {}", test.name),
            }
            .map_err(|e| e.to_string())?;
        }
        if args.fail_fast && passed < total {
            break;
        }
    }
    let failed = total - passed;
    let empty = total == 0;
    if json {
        writeln!(
            stdout,
            "{}",
            serde_json::json!({"passed":passed,"failed":failed,"tests":outcomes})
        )
    } else if empty {
        match selected {
            None if args.filter.is_some() => writeln!(stdout, "No matching tests in {entry}"),
            Some(name) => writeln!(stdout, "No exported test named {name} in {entry}"),
            None => writeln!(stdout, "No exported test_ functions found in {entry}"),
        }
    } else if style.pretty() {
        let time = terminal::elapsed(started);
        let summary = screens::test_summary(style, passed, failed, &time);
        writeln!(stdout, "{summary}")
    } else {
        writeln!(stdout, "{passed} passed, {failed} failed")
    }
    .map_err(|e| e.to_string())?;
    Ok(u8::from(empty || failed > 0))
}

fn edit_project(
    root: &Path,
    entry: &str,
    compiler: &Compiler,
    arguments: &Arguments,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<u8, String> {
    let request_path = arguments.request.as_ref().expect("required edit request");
    let file = fs::File::open(request_path).map_err(|error| {
        format!(
            "cannot open edit request `{}`: {error}",
            request_path.display()
        )
    })?;
    if !file
        .metadata()
        .map_err(|error| format!("cannot inspect edit request: {error}"))?
        .is_file()
    {
        return Err("edit request must be a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_SOURCE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read edit request: {error}"))?;
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err("UBI0090: edit request exceeds 1048576 bytes".into());
    }
    let request: FunctionBodyEdit =
        serde_json::from_slice(&bytes).map_err(|error| format!("invalid edit request: {error}"))?;
    let revisions = compiler.source_revisions();
    let paths: Vec<_> = revisions
        .iter()
        .map(|source| {
            let path = fs::canonicalize(root.join(&source.id))
                .map_err(|error| format!("cannot resolve source `{}`: {error}", source.id))?;
            if !path.starts_with(root) {
                return Err(format!(
                    "source escapes canonical project root: {}",
                    source.id
                ));
            }
            Ok((source.id.clone(), path))
        })
        .collect::<Result<_, String>>()?;
    let prepared = match compiler.prepare_function_body_edit(&request) {
        Ok(prepared) => prepared,
        Err(EditError::Request(message)) => return Err(message),
        Err(EditError::Diagnostics {
            sources,
            diagnostics,
        }) => {
            return report_sources(&sources, None, &diagnostics, arguments.json, stdout, stderr);
        }
    };
    let path = &paths
        .iter()
        .find(|(id, _)| id == &prepared.source_id)
        .expect("prepared source is loaded")
        .1;
    if paths
        .iter()
        .any(|(id, other)| id != &prepared.source_id && other == path)
    {
        return Err("edit target aliases another loaded module".into());
    }
    if arguments.apply {
        let guard = || recheck_edit_sources(root, entry, &revisions, &paths);
        if prepared.original_source() == prepared.updated_source() {
            guard()?;
        } else {
            replace_sources(
                &mut [FormatChange {
                    path: path.clone(),
                    original: prepared.original_source().as_bytes().to_vec(),
                    formatted: prepared.updated_source().to_owned(),
                    staged: None,
                    backup: None,
                }],
                guard,
            )?;
        }
    }
    if arguments.json {
        let output =
            serde_json::json!({"schemaVersion": 1, "applied": arguments.apply, "edit": prepared});
        serde_json::to_writer(&mut *stdout, &output)
            .map_err(|error| format!("cannot write edit result: {error}"))?;
        stdout
            .write_all(b"\n")
            .map_err(|error| format!("cannot write edit result: {error}"))?;
    } else {
        if arguments.apply {
            writeln!(
                stdout,
                "Applied {}::{}",
                prepared.source_id, prepared.function
            )
            .map_err(|error| format!("cannot write edit result: {error}"))?;
        }
        let diff = if prepared.diff.is_empty() {
            "No changes.\n"
        } else {
            &prepared.diff
        };
        stdout
            .write_all(diff.as_bytes())
            .map_err(|error| format!("cannot write edit diff: {error}"))?;
    }
    Ok(0)
}

pub(crate) fn load_compiler(root: &Path, entry: &str) -> Result<Compiler, String> {
    reload_compiler(root, entry, ParseCache::default())
}

/// Load a project again without parsing files that have not changed.
pub(crate) fn reload_compiler(
    root: &Path,
    entry: &str,
    parses: ParseCache,
) -> Result<Compiler, String> {
    let mut budget = SourceBudget::default();
    let bytes = load_source(root, entry, true, &mut budget)?
        .ok_or_else(|| format!("entry source not found within project root: {entry}"))?;
    load_from(Compiler::with_parse_cache(parses), root, entry, bytes)
}

pub(crate) fn compiler_from_entry(
    root: &Path,
    entry: &str,
    bytes: Vec<u8>,
) -> Result<Compiler, String> {
    load_from(Compiler::new(), root, entry, bytes)
}

fn load_from(
    mut compiler: Compiler,
    root: &Path,
    entry: &str,
    bytes: Vec<u8>,
) -> Result<Compiler, String> {
    let mut budget = SourceBudget {
        bytes: bytes.len(),
        modules: 1,
    };
    add_source(&mut compiler, entry, bytes)?;
    load_import_graph(root, &mut compiler, &mut budget)?;
    Ok(compiler)
}

fn recheck_edit_sources(
    root: &Path,
    entry: &str,
    revisions: &[ubi_lang::SourceRevision],
    paths: &[(String, PathBuf)],
) -> Result<(), String> {
    for (id, expected) in paths {
        let current = fs::canonicalize(root.join(id))
            .map_err(|error| format!("source changed before edit `{id}`: {error}"))?;
        if &current != expected {
            return Err(format!("source path changed before edit: {id}"));
        }
    }
    let current = load_compiler(root, entry)?;
    if current.source_revisions() != revisions {
        return Err("source graph changed before edit; retry with current sources".into());
    }
    Ok(())
}

fn format_project(
    root: &Path,
    compiler: &Compiler,
    check_only: bool,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<u8, String> {
    let started = Instant::now();
    let check = compiler.check();
    let mut diagnostics: Vec<_> = check
        .diagnostics
        .into_iter()
        .filter(|diagnostic| diagnostic.code.starts_with("UBI000") || diagnostic.code == "UBI0090")
        .collect();
    if has_errors(&diagnostics) {
        return report(compiler, &diagnostics, false, stdout, stderr);
    }
    for import in check.imports {
        if !import
            .target_id
            .as_deref()
            .is_some_and(|id| compiler.contains_source(id))
        {
            return Err(format!(
                "cannot format unresolved import `{}` in `{}`",
                import.path, import.importer_id
            ));
        }
    }

    let mut budget = SourceBudget::default();
    let mut snapshot = Compiler::new();
    let mut changes = BTreeMap::new();
    let mut formatted_bytes = 0;
    for source in compiler.source_revisions() {
        let bytes = load_source(root, &source.id, true, &mut budget)?
            .ok_or_else(|| format!("source disappeared before formatting: {}", source.id))?;
        add_source(&mut snapshot, &source.id, bytes.clone())?;
        // Installed packages must keep the bytes recorded in the lock file.
        if source.id.starts_with("ubi_modules/") {
            formatted_bytes += bytes.len();
            continue;
        }
        let text = std::str::from_utf8(&bytes).map_err(|error| {
            format!(
                "source changed to invalid UTF-8 before formatting: {}: {error}",
                source.id
            )
        })?;
        match format_source(text) {
            Ok(formatted) if formatted.as_bytes() != bytes => {
                formatted_bytes += formatted.len();
                let path = fs::canonicalize(root.join(&source.id))
                    .map_err(|error| format!("cannot resolve source `{}`: {error}", source.id))?;
                if !path.starts_with(root) {
                    return Err(format!(
                        "source escapes canonical project root: {}",
                        source.id
                    ));
                }
                changes.insert(
                    path.clone(),
                    FormatChange {
                        path,
                        original: bytes,
                        formatted,
                        staged: None,
                        backup: None,
                    },
                );
            }
            Ok(formatted) => formatted_bytes += formatted.len(),
            Err(mut diagnostic) => {
                diagnostic.primary.source_id = source.id;
                diagnostics.push(diagnostic);
            }
        }
    }
    if snapshot.source_revisions() != compiler.source_revisions() {
        return Err("source changed while preparing formatting; retry the command".to_owned());
    }
    if has_errors(&diagnostics) {
        return report(compiler, &diagnostics, false, stdout, stderr);
    }
    if formatted_bytes > MAX_PROJECT_BYTES {
        return Err("UBI0090: formatted project exceeds the project byte limit".to_owned());
    }
    let style = terminal::stderr();
    if check_only {
        if style.pretty() && !changes.is_empty() {
            const SHOWN: usize = 10;
            for path in changes.keys().take(SHOWN) {
                let path = screens::shown(path, root);
                writeln!(
                    stderr,
                    "{}",
                    style.notice(&format!("{path} needs formatting"))
                )
                .map_err(|e| e.to_string())?;
            }
            if changes.len() > SHOWN {
                let more = format!("  and {} more", changes.len() - SHOWN);
                writeln!(stderr, "{}", style.dim(&more)).map_err(|e| e.to_string())?;
            }
        } else {
            finish(stderr, 0, false, started, "Formatting is clean")?;
        }
        return Ok(u8::from(!changes.is_empty()));
    }
    let text = match changes.len() {
        0 => "Already formatted".to_owned(),
        1 => "Formatted 1 file".to_owned(),
        count => format!("Formatted {count} files"),
    };
    replace_sources(&mut changes.into_values().collect::<Vec<_>>(), || Ok(()))?;
    finish(stderr, 0, false, started, &text)?;
    Ok(0)
}

struct FormatChange {
    path: PathBuf,
    original: Vec<u8>,
    formatted: String,
    staged: Option<PathBuf>,
    backup: Option<PathBuf>,
}

fn format_temp(path: &Path, suffix: &str) -> Result<(PathBuf, fs::File), String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().unwrap();
    loop {
        let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        let temporary = parent.join(format!(".ubi-fmt-{}-{serial}.{suffix}", std::process::id()));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!(
                    "cannot stage formatting for `{}`: {error}",
                    path.display()
                ))
            }
        }
    }
}

fn replace_sources(
    changes: &mut [FormatChange],
    before_replace: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let operation = (|| {
        for change in changes.iter_mut() {
            let metadata = fs::metadata(&change.path).map_err(|error| {
                format!("cannot inspect source `{}`: {error}", change.path.display())
            })?;
            if metadata.permissions().readonly() {
                return Err(format!("source is read-only: {}", change.path.display()));
            }
            // Opening without truncation catches read-only sources before any replacement.
            fs::OpenOptions::new()
                .write(true)
                .open(&change.path)
                .map_err(|error| {
                    format!("cannot replace source `{}`: {error}", change.path.display())
                })?;
            let (path, mut file) = format_temp(&change.path, "stage")?;
            change.staged = Some(path);
            file.write_all(change.formatted.as_bytes())
                .and_then(|()| file.sync_all())
                .map_err(|error| {
                    format!("cannot stage source `{}`: {error}", change.path.display())
                })?;
            file.set_permissions(metadata.permissions())
                .map_err(|error| {
                    format!(
                        "cannot preserve source permissions `{}`: {error}",
                        change.path.display()
                    )
                })?;
        }
        before_replace()?;
        for change in changes.iter() {
            if !source_unchanged(&change.path, &change.original)? {
                return Err(format!(
                    "source changed before formatting: {}",
                    change.path.display()
                ));
            }
        }
        for change in changes.iter_mut() {
            let (backup, file) = format_temp(&change.path, "backup")?;
            drop(file);
            fs::remove_file(&backup).map_err(|error| {
                format!(
                    "cannot prepare source backup `{}`: {error}",
                    backup.display()
                )
            })?;
            fs::rename(&change.path, &backup).map_err(|error| {
                format!("cannot back up source `{}`: {error}", change.path.display())
            })?;
            change.backup = Some(backup);
        }
        for change in changes.iter() {
            if !source_unchanged(change.backup.as_ref().unwrap(), &change.original)? {
                return Err(format!(
                    "source changed before formatting: {}",
                    change.path.display()
                ));
            }
        }
        for change in changes.iter_mut() {
            fs::rename(change.staged.as_ref().unwrap(), &change.path).map_err(|error| {
                format!("cannot replace source `{}`: {error}", change.path.display())
            })?;
            change.staged = None;
        }
        Ok(())
    })();
    if let Err(mut message) = operation {
        for change in changes.iter_mut().rev() {
            if let Some(backup) = change.backup.take() {
                let restored = if change.staged.is_none() {
                    fs::remove_file(&change.path).and_then(|()| fs::rename(&backup, &change.path))
                } else {
                    fs::rename(&backup, &change.path)
                };
                if let Err(error) = restored {
                    message.push_str(&format!(
                        "; restoration failed: {error}; original preserved at `{}`",
                        backup.display()
                    ));
                }
            }
        }
        for change in changes.iter_mut() {
            if let Some(path) = change.staged.take() {
                let _ = fs::remove_file(path);
            }
        }
        return Err(message);
    }
    for change in changes.iter_mut() {
        if let Some(path) = change.backup.take() {
            let _ = fs::remove_file(path);
        }
    }
    Ok(())
}

fn source_unchanged(path: &Path, original: &[u8]) -> Result<bool, String> {
    let mut current = Vec::with_capacity(original.len());
    fs::File::open(path)
        .and_then(|file| {
            file.take(original.len() as u64 + 1)
                .read_to_end(&mut current)
        })
        .map_err(|error| format!("cannot recheck source `{}`: {error}", path.display()))?;
    Ok(current == original)
}

const NODE_RUNNER: &str = r#"
(async () => {
  const [file, name, text, rejects] = process.argv.slice(1);
  try {
    // A program may export `then`, and awaiting its module directly would call it.
    const url = JSON.stringify(require('node:url').pathToFileURL(file).href);
    const { module } = await import('data:text/javascript,' +
      encodeURIComponent('import * as module from ' + url + '; export { module };'));
    if (!Object.prototype.hasOwnProperty.call(module, name) || typeof module[name] !== 'function') {
      console.error('[error: Ubi CLI]');
      console.error('Exported function ' + JSON.stringify(name) + ' not found; use export fn main() or --function <name>');
      process.exitCode = 2;
      return;
    }
    const args = JSON.parse(text).map(value => value === null ? undefined : value);
    const value = await module[name](...args);
    if (rejects) {
      const result = typeof value === 'string' ? JSON.parse(value) : value;
      if (result.tag === 'Ok') console.log(result.values[0]);
      else {
        console.error(result.values[0]);
        process.exitCode = 2;
      }
      return;
    }
    if (value !== undefined) {
      console.log(typeof value === 'string' ? value : JSON.stringify(value, (_, item) => {
        if (item === undefined) return null;
        if (typeof item === 'number') {
          if (Number.isNaN(item)) return 'NaN';
          if (item === Infinity) return '+Infinity';
          if (item === -Infinity) return '-Infinity';
          if (Object.is(item, -0)) return '-0';
        }
        return item;
      }));
    }
  } catch (error) {
    const fault = error && typeof error.code === 'string' && error.code.startsWith('UBI-R');
    console.error(fault ? '[error ' + error.code + ': Runtime fault]' : '[error: Node runner]');
    console.error(error && error.message ? error.message : String(error));
    process.exitCode = fault ? 1 : 2;
  }
})();
"#;

pub(crate) fn valid_source_id(id: &str) -> bool {
    id.ends_with(".ubi")
        && !id.starts_with('/')
        && !id.contains('\\')
        && !id.chars().any(char::is_control)
        && id.split('/').all(|segment| {
            !segment.is_empty() && segment != "." && segment != ".." && !segment.contains(':')
        })
}

fn add_source(compiler: &mut Compiler, id: &str, bytes: Vec<u8>) -> Result<(), String> {
    compiler.add_source(id, bytes).map_err(|error| match error {
        SourceError::InvalidId(id) => format!("invalid source ID: {id}"),
        SourceError::DuplicateId(id) => format!("duplicate source ID: {id}"),
        SourceError::Diagnostic(diagnostic) => format!(
            "source resource limit at {}:{}-{}: {}",
            diagnostic.primary.source_id,
            diagnostic.primary.start,
            diagnostic.primary.end,
            diagnostic.message
        ),
    })
}

#[derive(Default)]
pub(crate) struct SourceBudget {
    bytes: usize,
    modules: usize,
}

fn load_import_graph(
    root: &Path,
    compiler: &mut Compiler,
    budget: &mut SourceBudget,
) -> Result<(), String> {
    let mut attempted = BTreeSet::new();
    loop {
        let imports = compiler.check().imports;
        let mut loaded_any = false;
        for request in imports {
            let Some(target_id) = request.target_id else {
                continue;
            };
            if compiler.contains_source(&target_id) || !attempted.insert(target_id.clone()) {
                continue;
            }
            if let Some(bytes) = load_source(root, &target_id, false, budget)? {
                add_source(compiler, &target_id, bytes)?;
                loaded_any = true;
            }
        }
        if !loaded_any {
            return Ok(());
        }
    }
}

pub(crate) fn load_source(
    root: &Path,
    id: &str,
    required: bool,
    budget: &mut SourceBudget,
) -> Result<Option<Vec<u8>>, String> {
    if !valid_source_id(id) {
        return Ok(None);
    }
    let path = root.join(id);
    let canonical = match fs::canonicalize(&path) {
        Ok(canonical) => canonical,
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidInput
            ) =>
        {
            return Ok(None)
        }
        Err(error) => return Err(format!("cannot resolve source `{id}`: {error}")),
    };
    if !canonical.starts_with(root) {
        return Ok(None);
    }
    let metadata = fs::metadata(&canonical)
        .map_err(|error| format!("cannot inspect source `{id}`: {error}"))?;
    if !metadata.is_file() {
        return if required {
            Err(format!("entry source is not a regular file: {id}"))
        } else {
            Ok(None)
        };
    }
    if metadata.len() > MAX_SOURCE_BYTES as u64 {
        return Err(format!(
            "UBI0090: source `{id}` exceeds the {MAX_SOURCE_BYTES}-byte limit"
        ));
    }
    if budget.modules >= MAX_MODULES || budget.bytes + metadata.len() as usize > MAX_PROJECT_BYTES {
        return Err(format!(
            "UBI0090: project source resource limit exceeded at `{id}`"
        ));
    }

    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    fs::File::open(canonical)
        .map_err(|error| format!("cannot open source `{id}`: {error}"))?
        .take(MAX_SOURCE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read source `{id}`: {error}"))?;
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err(format!(
            "UBI0090: source `{id}` exceeds the {MAX_SOURCE_BYTES}-byte limit"
        ));
    }
    if budget.bytes + bytes.len() > MAX_PROJECT_BYTES {
        return Err(format!(
            "UBI0090: project source byte limit exceeded at `{id}`"
        ));
    }
    budget.bytes += bytes.len();
    budget.modules += 1;
    Ok(Some(bytes))
}

fn has_errors(diagnostics: &[Diagnostic]) -> bool {
    diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
}

fn report_check(
    compiler: &Compiler,
    check: &CheckResult,
    json: bool,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<u8, String> {
    report(compiler, &check.diagnostics, json, stdout, stderr)
}

fn report_build(
    compiler: &Compiler,
    build: &BuildResult,
    json: bool,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<u8, String> {
    report(compiler, &build.diagnostics, json, stdout, stderr)
}

fn report(
    compiler: &Compiler,
    diagnostics: &[Diagnostic],
    json: bool,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<u8, String> {
    report_sources(
        &compiler.source_revisions(),
        Some(compiler),
        diagnostics,
        json,
        stdout,
        stderr,
    )
}

fn report_sources(
    sources: &[ubi_lang::SourceRevision],
    compiler: Option<&Compiler>,
    diagnostics: &[Diagnostic],
    json: bool,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<u8, String> {
    if json {
        let output = diagnostic_json(sources, diagnostics);
        stdout
            .write_all(output.as_bytes())
            .and_then(|()| stdout.write_all(b"\n"))
            .map_err(|error| format!("cannot write diagnostics to stdout: {error}"))?;
    } else {
        for (index, diagnostic) in diagnostics.iter().enumerate() {
            let result = (|| {
                if index != 0 {
                    writeln!(stderr)?;
                }
                write_diagnostic_from(stderr, diagnostic, compiler)
            })();
            result.map_err(|error| format!("cannot write diagnostics to stderr: {error}"))?;
        }
    }
    Ok(if has_errors(diagnostics) { 1 } else { 0 })
}

pub(crate) fn write_diagnostic(
    stderr: &mut impl Write,
    diagnostic: &Diagnostic,
    compiler: &Compiler,
) -> std::io::Result<()> {
    write_diagnostic_from(stderr, diagnostic, Some(compiler))
}

fn write_diagnostic_from(
    stderr: &mut impl Write,
    diagnostic: &Diagnostic,
    compiler: Option<&Compiler>,
) -> std::io::Result<()> {
    write_terminal_problem(
        stderr,
        diagnostic.severity.as_str(),
        &diagnostic.code,
        &diagnostic.message,
        Some(&diagnostic.primary),
        compiler,
    )?;
    for related in &diagnostic.related {
        writeln!(stderr, "  note: {}", related.message)?;
        write_terminal_location(stderr, &related.span, compiler)?;
    }
    Ok(())
}

fn terminal_error_name(code: &str) -> &'static str {
    match code {
        "UBI0001" => "Invalid source text",
        "UBI0002" => "Syntax error",
        "UBI0003" | "UBI0091" => "Unsupported feature",
        "UBI0004" => "Numeric literal out of range",
        "UBI0010" => "Unknown name",
        "UBI0011" => "Duplicate name",
        "UBI0012" => "Import error",
        "UBI0013" => "Private type in public signature",
        "UBI0020" => "Type error",
        "UBI0021" => "Missing return type",
        "UBI0022" => "Immutable assignment",
        "UBI0023" => "Incorrect argument count",
        "UBI0030" => "Record field error",
        "UBI0031" => "Pattern error",
        "UBI0032" => "Non-exhaustive match",
        "UBI0033" => "Invalid error propagation",
        "UBI0040" => "Capability error",
        "UBI0090" => "Compiler limit",
        "UBI-R0001" => "Integer overflow",
        "UBI-R0002" => "Division by zero",
        "UBI-R0003" => "Invalid runtime value",
        "UBI-R0004" => "Host error",
        "UBI-R0005" => "Execution limit",
        _ => "Ubi diagnostic",
    }
}

fn write_terminal_problem(
    stderr: &mut impl Write,
    severity: &str,
    code: &str,
    message: &str,
    span: Option<&Span>,
    compiler: Option<&Compiler>,
) -> std::io::Result<()> {
    let name = terminal_error_name(code);
    let style = terminal::stderr();
    if style.pretty() {
        let heading = if severity == "error" {
            style.bad("✗ error:")
        } else {
            style.warn(&format!("! {severity}:"))
        };
        let code = style.dim(&format!("({code})"));
        writeln!(stderr, "{heading} {} {code}", style.bold(name))?;
        for line in message.lines() {
            writeln!(stderr, "  {line}")?;
        }
    } else {
        writeln!(stderr, "[{severity} {code}: {name}]")?;
        writeln!(stderr, "{message}")?;
    }
    if let Some(span) = span {
        write_terminal_location(stderr, span, compiler)?;
    }
    Ok(())
}

fn write_terminal_location(
    stderr: &mut impl Write,
    span: &Span,
    compiler: Option<&Compiler>,
) -> std::io::Result<()> {
    if let Some(bytes) = compiler.and_then(|compiler| compiler.source_bytes(&span.source_id)) {
        if let Some(before) = bytes.get(..span.start) {
            let line = 1 + before.iter().filter(|&&byte| byte == b'\n').count();
            let column_start = before
                .iter()
                .rposition(|&byte| byte == b'\n')
                .map_or(0, |index| index + 1);
            let column = 1 + String::from_utf8_lossy(&before[column_start..])
                .chars()
                .count();
            let style = terminal::stderr();
            writeln!(
                stderr,
                "  {} {}:{line}:{column}",
                style.accent("-->"),
                span.source_id
            )?;
            if style.pretty() {
                if let Some(text) = terminal::excerpt(style, bytes, span.start, span.end) {
                    write!(stderr, "\n{text}")?;
                }
            }
            return Ok(());
        }
    }
    // A rejected edit may have been checked against an unsaved candidate. Do
    // not use different source bytes to invent a line/column for its span.
    writeln!(
        stderr,
        "  --> {} (bytes {}..{})",
        span.source_id, span.start, span.end
    )
}

fn diagnostic_json(sources: &[ubi_lang::SourceRevision], diagnostics: &[Diagnostic]) -> String {
    let mut output =
        String::from("{\"schemaVersion\":1,\"offsetUnit\":\"utf8-byte\",\"sources\":[");
    for (index, source) in sources.iter().enumerate() {
        if index != 0 {
            output.push(',');
        }
        output.push_str("{\"id\":");
        json_string(&mut output, &source.id);
        output.push_str(",\"revision\":");
        json_string(&mut output, &source.revision);
        output.push('}');
    }
    output.push_str("],\"diagnostics\":[");
    for (index, diagnostic) in diagnostics.iter().enumerate() {
        if index != 0 {
            output.push(',');
        }
        output.push_str("{\"code\":");
        json_string(&mut output, &diagnostic.code);
        output.push_str(",\"severity\":");
        json_string(&mut output, diagnostic.severity.as_str());
        output.push_str(",\"message\":");
        json_string(&mut output, &diagnostic.message);
        output.push_str(",\"primary\":{\"sourceId\":");
        json_string(&mut output, &diagnostic.primary.source_id);
        output.push_str(&format!(
            ",\"start\":{},\"end\":{}}},\"related\":[",
            diagnostic.primary.start, diagnostic.primary.end
        ));
        for (related_index, related) in diagnostic.related.iter().enumerate() {
            if related_index != 0 {
                output.push(',');
            }
            output.push_str("{\"span\":{\"sourceId\":");
            json_string(&mut output, &related.span.source_id);
            output.push_str(&format!(
                ",\"start\":{},\"end\":{}}},\"message\":",
                related.span.start, related.span.end
            ));
            json_string(&mut output, &related.message);
            output.push('}');
        }
        output.push_str("]}");
    }
    output.push_str("]}");
    output
}

fn json_string(output: &mut String, value: &str) {
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\u{0008}' => output.push_str("\\b"),
            '\u{000c}' => output.push_str("\\f"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character <= '\u{001f}' => {
                output.push_str(&format!("\\u{:04x}", character as u32));
            }
            character => output.push(character),
        }
    }
    output.push('"');
}

/// Decide whether a package embeds sources in a copy of this CLI. Other desktop
/// packages compile through Cargo, which needs the checkout this CLI came from.
fn bundle_kind(
    target: Option<&str>,
    arguments: &Arguments,
) -> Result<Option<crate::bundle::Kind>, String> {
    if target == Some("server") {
        return Ok(Some(crate::bundle::Kind::Server));
    }
    if target == Some("cli")
        && arguments.rust_backend == Some(RustTarget::Native)
        && !arguments.compiled
        && arguments.branding.icon.is_none()
    {
        return Ok(Some(crate::bundle::Kind::Cli));
    }
    if arguments.rust_backend != Some(RustTarget::Desktop) {
        return Ok(None);
    }
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("Cargo.toml")
        .is_file();
    if arguments.branding.icon.is_none()
        && crate::bundle::DESKTOP
        && (arguments.services || !checkout)
    {
        return Ok(Some(crate::bundle::Kind::Desktop));
    }
    if checkout {
        return Ok(None);
    }
    Err(if arguments.branding.icon.is_some() {
        "--icon requires a CLI built from a local Ubi checkout"
    } else {
        "desktop packages require a Ubi build with native UI"
    }
    .into())
}

fn package_bundle(
    compiler: &Compiler,
    root: &Path,
    entry: &str,
    kind: crate::bundle::Kind,
    out_dir: &Path,
    arguments: &Arguments,
) -> Result<(), String> {
    let name = arguments.branding.name.as_deref();
    match kind {
        crate::bundle::Kind::Desktop => {
            desktop_services(compiler, entry, None)?;
        }
        crate::bundle::Kind::Server => ubi_lang::serve::validate(compiler, entry)?,
        crate::bundle::Kind::Cli => {}
    }
    let app = arguments.branding.app(root)?;
    let bytes = crate::bundle::executable(compiler, entry, kind, app.as_deref())?;
    let out_dir = crate::package::output_directory(out_dir)?;
    fs::create_dir_all(&out_dir).map_err(|e| format!("cannot create output directory: {e}"))?;
    let default = match kind {
        crate::bundle::Kind::Desktop | crate::bundle::Kind::Cli => "ubi-app",
        crate::bundle::Kind::Server => "ubi-server",
    };
    let output = out_dir.join(format!(
        "{}{}",
        name.unwrap_or(default),
        std::env::consts::EXE_SUFFIX
    ));
    replace_output(&output, Contents::Program(&bytes))?;
    if arguments.branding.msi {
        let dir = std::env::temp_dir().join(format!("ubi-msi-{}", std::process::id()));
        fs::create_dir(&dir).map_err(|e| format!("cannot stage installer: {e}"))?;
        let msi = arguments.branding.installer(&dir, &output);
        let cleanup = fs::remove_dir_all(&dir);
        if let Some(msi) = msi? {
            replace_artifact(&out_dir.join(format!("{}.msi", name.unwrap())), &msi)?;
        }
        cleanup.map_err(|e| format!("cannot clean installer staging directory: {e}"))?;
    }
    Ok(())
}

fn server_project(compiler: &Compiler, entry: &str, output: &Path) -> Result<(), String> {
    let checkout = env!("CARGO_MANIFEST_DIR");
    let manifest = format!(
        r#"[package]
name = "ubi-server"
version = "0.1.0"
edition = "2021"
[workspace]
[dependencies]
ubi-lang = {{ path = {checkout:?} }}
"#
    );
    let mut source = embedded_sources(compiler, entry)?;
    source.push_str(include_str!("rust_backend/server.rs.in"));
    let lock =
        fs::read_to_string(Path::new(checkout).join("Cargo.lock")).map_err(|e| e.to_string())?;
    let project = output.join("server");
    fs::create_dir_all(output).map_err(|e| e.to_string())?;
    fs::create_dir(&project).map_err(|e| format!("expected fresh server output: {e}"))?;
    write_artifacts(
        &project,
        &BTreeMap::from([
            ("Cargo.toml".into(), manifest),
            ("Cargo.lock".into(), lock),
            ("src/main.rs".into(), source),
        ]),
    )
}

fn desktop_services(compiler: &Compiler, entry: &str, app: Option<&str>) -> Result<String, String> {
    let info = compiler.inspect().map_err(|_| "cannot inspect UI")?;
    let main = info
        .modules
        .iter()
        .find(|m| m.id == entry)
        .ok_or("missing desktop entry")?;
    for name in ["init", "update", "view"] {
        if !main.exports.iter().any(|e| {
            e.name == name && matches!(e.declaration, ubi_lang::DeclarationSummary::Function { .. })
        }) {
            return Err(format!("desktop requires an exported {name} function"));
        }
    }
    let sources = embedded_sources(compiler, entry)?;
    Ok(format!("pub const APP: Option<&str> = {app:?};\n{sources}"))
}

fn embedded_sources(compiler: &Compiler, entry: &str) -> Result<String, String> {
    let mut source =
        format!("pub const ENTRY: &str = {entry:?};\npub const SOURCES: &[(&str,&str)] = &[\n");
    for module in compiler.source_revisions() {
        let bytes = compiler
            .source_bytes(&module.id)
            .ok_or("missing Ubi source")?;
        let text = std::str::from_utf8(bytes).map_err(|_| "invalid UTF-8")?;
        source.push_str(&format!("({:?},{text:?}),\n", module.id));
    }
    source.push_str("];\n");
    Ok(source)
}

fn desktop_project(
    out_dir: &Path,
    source: &str,
    title: Option<&str>,
    state_key: Option<&str>,
    services: bool,
) -> Result<(), String> {
    let files = desktop_files(source, title, state_key, services)?;
    let dir = out_dir.join("desktop");
    fs::create_dir_all(out_dir).map_err(|e| format!("cannot create output directory: {e}"))?;
    fs::create_dir(&dir)
        .map_err(|e| format!("cannot create a new project in {}: {e}", dir.display()))?;
    write_artifacts(&dir, &files)
}

fn desktop_files(
    source: &str,
    title: Option<&str>,
    state_key: Option<&str>,
    services: bool,
) -> Result<BTreeMap<String, String>, String> {
    let checkout = env!("CARGO_MANIFEST_DIR");
    if !Path::new(checkout)
        .join("ubi-ui/crates/ubi-ui-platform/Cargo.toml")
        .is_file()
    {
        return Err("Build the desktop preview CLI from a local Ubi checkout".into());
    }
    let manifest = format!(
        r#"[package]
name = "ubi-desktop-app"
version = "0.1.0"
edition = "2021"

[workspace]

[dependencies]
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
ubi-lang = {{ path = {checkout:?}, features = ["native-ui"] }}
"#
    );
    let lock = fs::read_to_string(Path::new(checkout).join("Cargo.lock"))
        .map_err(|e| format!("cannot read native UI dependency versions: {e}"))?;
    Ok(BTreeMap::from([
        ("Cargo.toml".into(), manifest),
        ("Cargo.lock".into(), lock),
        (
            "build.rs".into(),
            include_str!("rust_backend/desktop_build.rs.in").into(),
        ),
        (
            "src/main.rs".into(),
            (if services {
                include_str!("rust_backend/services.rs.in")
            } else {
                include_str!("rust_backend/desktop.rs.in")
            })
            .replace("__UBI_STATE_KEY__", state_key.unwrap_or(""))
            .replace("UBI_APP_TITLE", &format!("{:?}", title.unwrap_or("Ubi UI"))),
        ),
        ("src/ubi.rs".into(), source.to_owned()),
        (
            "src/single.rs".into(),
            include_str!("rust_backend/single.rs.in").into(),
        ),
    ]))
}

const MOBILE_HEADER: &[u8] = br#"#pragma once
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
// Signed UTF-8 byte count. Negative indicates a fault code.
int32_t ubi_run(void);
// Read from the same thread before the next ubi_run().
uint8_t ubi_byte(uint32_t index);
#ifdef __cplusplus
}
#endif
"#;

/// Skips optimizing the app crate. Its dependencies stay optimized. Without
/// optimization rustc turns on debug checks, which would change behavior.
const FAST_APP: &[&str] = &[
    "-Copt-level=0",
    "-Cdebug-assertions=off",
    "-Coverflow-checks=off",
];

/// Explains how to get Rust, which only some builds need.
fn rust_missing(tool: &str, error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::NotFound {
        format!("{tool} was not found. This build compiles Rust code. Run `ubi setup` and choose Rust, or install it from https://rustup.rs")
    } else {
        format!("cannot launch {tool}: {error}")
    }
}

fn compile_mobile_ui(dir: &Path, source: &str, triple: &str) -> Result<PathBuf, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let core = root.join("ubi-ui/crates/ubi-ui-core");
    let manifest = format!(
        r#"[package]
name = "ubi-mobile"
version = "0.1.0"
edition = "2021"
[workspace]
[lib]
crate-type = ["staticlib"]
[dependencies]
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
ubi-ui-core = {{ path = {core:?} }}
"#
    );
    let lock = fs::read_to_string(root.join("Cargo.lock"))
        .map_err(|e| format!("mobile UI requires a local Ubi checkout: {e}"))?;
    write_artifacts(
        dir,
        &BTreeMap::from([
            ("Cargo.toml".into(), manifest),
            ("Cargo.lock".into(), lock),
            (
                "src/lib.rs".into(),
                include_str!("mobile/runtime.rs.in").into(),
            ),
            (
                "src/screen.rs".into(),
                include_str!("mobile/screen.rs").into(),
            ),
            (
                "src/single.rs".into(),
                include_str!("rust_backend/single.rs.in").into(),
            ),
            ("src/ubi.rs".into(), source.to_owned()),
        ]),
    )?;
    let output = std::process::Command::new("cargo")
        .current_dir(dir)
        .args([
            "build",
            "--release",
            "--target",
            triple,
            "--target-dir",
            "target",
        ])
        .output()
        .map_err(|e| rust_missing("cargo", &e))?;
    if !output.status.success() {
        return Err(format!(
            "mobile UI build failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(dir
        .join("target")
        .join(triple)
        .join("release/libubi_mobile.a"))
}

fn mobile_project(
    out_dir: &Path,
    target: RustTarget,
    name: &str,
    archive: &[u8],
    arguments: &Arguments,
) -> Result<(), String> {
    let ui = arguments.mobile_ui;
    let (platform, files): (&str, &[(&str, &str)]) = match target {
        RustTarget::Ios => (
            "ios",
            &[
                (
                    "UbiApp.xcodeproj/project.pbxproj",
                    include_str!("mobile/ios/project.pbxproj"),
                ),
                (
                    "UbiApp.swift",
                    if ui {
                        include_str!("mobile/ios/UbiUI.swift")
                    } else {
                        include_str!("mobile/ios/UbiApp.swift")
                    },
                ),
                ("App.xcconfig", include_str!("mobile/ios/App.xcconfig")),
            ],
        ),
        RustTarget::Android => (
            "android",
            &[
                (
                    "settings.gradle",
                    include_str!("mobile/android/settings.gradle"),
                ),
                ("build.gradle", include_str!("mobile/android/build.gradle")),
                (
                    "CMakeLists.txt",
                    include_str!("mobile/android/CMakeLists.txt"),
                ),
                (
                    "bridge.c",
                    if ui {
                        include_str!("mobile/android/ui.c")
                    } else {
                        include_str!("mobile/android/bridge.c")
                    },
                ),
                (
                    "src/main/AndroidManifest.xml",
                    include_str!("mobile/android/AndroidManifest.xml"),
                ),
                (
                    "src/main/java/dev/ubi/app/MainActivity.java",
                    if ui {
                        include_str!("mobile/android/UiActivity.java")
                    } else {
                        include_str!("mobile/android/MainActivity.java")
                    },
                ),
            ],
        ),
        _ => unreachable!(),
    };
    let dir = out_dir.join(platform);
    fs::create_dir_all(out_dir).map_err(|e| format!("cannot create output directory: {e}"))?;
    fs::create_dir(&dir)
        .map_err(|e| format!("cannot create fresh project in {}: {e}", dir.display()))?;
    let mut artifacts: BTreeMap<String, String> = files
        .iter()
        .map(|&(path, text)| {
            let source = match &arguments.mobile_config {
                Some(profile) => profile.configure(path, text.to_owned()),
                None => text.to_owned(),
            };
            (
                path.into(),
                source.replace(
                    "__UBI_STATE_KEY__",
                    arguments.state_key.as_deref().unwrap_or(""),
                ),
            )
        })
        .collect();
    if platform == "ios" {
        if let Some(profile) = &arguments.mobile_config {
            artifacts.insert("Info.plist".into(), profile.plist());
        }
    }
    write_artifacts(&dir, &artifacts)?;
    replace_artifact(
        &dir.join("ubi.h"),
        if ui {
            include_bytes!("mobile/ui.h")
        } else {
            MOBILE_HEADER
        },
    )?;
    replace_artifact(&dir.join(name), archive)
}

/// Builds an executable without rustc, or says why it could not.
#[cfg(feature = "cranelift")]
fn fast_build(compiler: &Compiler, entry: &str, out_dir: &Path) -> Result<(), String> {
    let object = compiler.native_object(entry)?;
    let cache = crate::project::home().join("cache/native");
    let name = format!("ubi-app{}", std::env::consts::EXE_SUFFIX);
    crate::native_link::link(&object, &cache, &name, |program| {
        fs::create_dir_all(out_dir).map_err(|e| format!("cannot create output directory: {e}"))?;
        replace_output(&out_dir.join(&name), Contents::Built(program))
    })
}

fn compile_platform(
    out_dir: &Path,
    target: RustTarget,
    source: &str,
    arguments: &Arguments,
) -> Result<(), String> {
    let branding = &arguments.branding;
    let (name, flags): (&str, &[&str]) = match target {
        RustTarget::Wasm => (
            "ubi.wasm",
            &[
                "--target",
                "wasm32-unknown-unknown",
                "--crate-type=cdylib",
                "-Clink-arg=-zstack-size=8388608",
            ],
        ),
        RustTarget::Android => (
            "libubi_android.a",
            &[
                "--target",
                "aarch64-linux-android",
                "--crate-type=staticlib",
            ],
        ),
        RustTarget::Ios => (
            "libubi_ios.a",
            &["--target", "aarch64-apple-ios", "--crate-type=staticlib"],
        ),
        RustTarget::Native | RustTarget::Desktop => (
            if cfg!(windows) {
                "ubi-app.exe"
            } else {
                "ubi-app"
            },
            &[],
        ),
        _ => unreachable!(),
    };
    let dir = std::env::temp_dir().join(format!("ubi-rustc-{}", std::process::id()));
    let mut builder = fs::DirBuilder::new();
    let builder = builder.recursive(false);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(builder, 0o700);
    builder
        .create(&dir)
        .map_err(|e| format!("cannot stage Rust compilation: {e}"))?;
    let compile = || -> Result<(), String> {
        let icon = branding.icon_flag(&dir)?;
        // Holds the lock on Cargo's executable until it is copied.
        let cache;
        let artifact = if arguments.mobile_ui {
            let triple = match target {
                RustTarget::Android => "aarch64-linux-android",
                RustTarget::Ios => "aarch64-apple-ios",
                _ => unreachable!(),
            };
            compile_mobile_ui(&dir, source, triple)?
        } else if target == RustTarget::Desktop {
            cache =
                crate::desktop_cache::Cache::open(&crate::project::home().join("cache/desktop"))?;
            cache.sync(desktop_files(
                source,
                branding.name.as_deref(),
                arguments.state_key.as_deref(),
                arguments.services,
            )?)?;
            let mut cmd = std::process::Command::new("cargo");
            cmd.current_dir(cache.project()).args([
                "rustc",
                "--release",
                "--message-format=json-render-diagnostics",
            ]);
            if std::env::var_os("CARGO_TARGET_DIR").is_none() {
                cmd.arg("--target-dir").arg(cache.target());
            }
            // Only the app itself changes between packages, so only it is incremental.
            cmd.arg("--")
                .arg(format!(
                    "-Cincremental={}",
                    cache.incremental(arguments.fast).display()
                ))
                .args(if arguments.fast { FAST_APP } else { &[] })
                .args(cache.manifest_flag()?)
                .args(icon);
            let result = cmd.output().map_err(|e| rust_missing("cargo", &e))?;
            if !result.status.success() {
                return Err(format!(
                    "desktop build failed: {}",
                    String::from_utf8_lossy(&result.stderr)
                ));
            }
            String::from_utf8_lossy(&result.stdout)
                .lines()
                .find_map(|line| {
                    let msg: serde_json::Value = serde_json::from_str(line).ok()?;
                    if msg["reason"] == "compiler-artifact"
                        && msg["target"]["name"] == "ubi-desktop-app"
                    {
                        msg["executable"].as_str().map(PathBuf::from)
                    } else {
                        None
                    }
                })
                .ok_or("cargo did not produce a desktop executable")?
        } else {
            fs::write(dir.join("app.rs"), source)
                .map_err(|e| format!("cannot stage Rust source: {e}"))?;
            let mut cmd = std::process::Command::new("rustc");
            cmd.current_dir(&dir)
                .args(["--edition=2021", "-O", "app.rs", "-o", name]);
            cmd.args(flags).args(icon);
            let result = cmd.output().map_err(|e| rust_missing("rustc", &e))?;
            if !result.status.success() {
                return Err(format!(
                    "rustc failed: {}",
                    String::from_utf8_lossy(&result.stderr)
                ));
            }
            dir.join(name)
        };
        let msi = branding.installer(&dir, &artifact)?;
        let output = branding
            .name
            .as_ref()
            .map(|n| format!("{n}{}", std::env::consts::EXE_SUFFIX))
            .unwrap_or_else(|| name.to_owned());
        if arguments.app {
            let bytes =
                fs::read(artifact).map_err(|e| format!("cannot read compiled artifact: {e}"))?;
            return mobile_project(out_dir, target, name, &bytes, arguments);
        }
        fs::create_dir_all(out_dir).map_err(|e| format!("cannot create output directory: {e}"))?;
        if matches!(target, RustTarget::Android | RustTarget::Ios) {
            replace_artifact(&out_dir.join("ubi.h"), MOBILE_HEADER)?;
        }
        replace_output(&out_dir.join(output), Contents::Built(&artifact))?;
        if let Some(msi) = msi {
            replace_artifact(
                &out_dir.join(format!("{}.msi", branding.name.as_deref().unwrap())),
                &msi,
            )?;
        }
        Ok(())
    };
    let result = compile();
    let cleanup = fs::remove_dir_all(&dir);
    result.and(cleanup.map_err(|e| format!("cannot clean Rust staging directory: {e}")))
}

pub(crate) fn write_artifacts(
    out_dir: &Path,
    files: &std::collections::BTreeMap<String, String>,
) -> Result<(), String> {
    fs::create_dir_all(out_dir).map_err(|error| {
        format!(
            "cannot create output directory `{}`: {error}",
            out_dir.display()
        )
    })?;
    let output_root = fs::canonicalize(out_dir).map_err(|error| {
        format!(
            "cannot resolve output directory `{}`: {error}",
            out_dir.display()
        )
    })?;

    for (id, contents) in files {
        let relative = Path::new(id);
        if !relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
        {
            return Err(format!("invalid generated output path: {id}"));
        }
        let file_name = relative
            .file_name()
            .ok_or_else(|| format!("invalid generated output path: {id}"))?;
        let parent = relative.parent().unwrap_or_else(|| Path::new(""));
        let parent = ensure_output_directory(&output_root, parent)?;
        let path = parent.join(file_name);
        replace_artifact(&path, contents.as_bytes())?;
    }
    Ok(())
}

/// Replace the output directory entry without truncating any existing inode.
pub(crate) fn replace_artifact(path: &Path, contents: &[u8]) -> Result<(), String> {
    replace_output(path, Contents::Data(contents))
}

enum Contents<'a> {
    Data(&'a [u8]),
    /// An executable made in memory.
    Program(&'a [u8]),
    /// A file a compiler wrote. The system copies it, and virus scanners recognize
    /// the copy. Writing the same bytes from here made them scan it a second time.
    Built(&'a Path),
}

fn replace_output(path: &Path, contents: Contents) -> Result<(), String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let inspect = || {
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(format!(
                    "refusing to overwrite output symlink: {}",
                    path.display()
                ))
            }
            Ok(metadata) if !metadata.is_file() => {
                return Err(format!("output path is not a file: {}", path.display()))
            }
            Ok(metadata) if metadata.permissions().readonly() => {
                return Err(format!("output path is read-only: {}", path.display()))
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!(
                    "cannot inspect output `{}`: {error}",
                    path.display()
                ))
            }
        }
        Ok(())
    };
    inspect()?;
    let (temporary, mut file) = loop {
        let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        let temporary = path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(format!(".ubi-artifact-{}-{serial}.tmp", std::process::id()));
        let mut options = fs::OpenOptions::new();
        #[cfg(unix)]
        if matches!(contents, Contents::Program(_)) {
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o755);
        }
        match options.write(true).create_new(true).open(&temporary) {
            Ok(file) => break (temporary, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("cannot stage output `{}`: {error}", path.display())),
        }
    };
    let operation = (|| {
        match contents {
            Contents::Data(bytes) | Contents::Program(bytes) => file
                .write_all(bytes)
                .and_then(|()| file.flush())
                .and_then(|()| file.sync_all()),
            Contents::Built(built) => fs::copy(built, &temporary).and_then(|_| file.sync_all()),
        }
        .map_err(|error| format!("cannot write output `{}`: {error}", path.display()))?;
        drop(file);
        inspect()?;
        fs::rename(&temporary, path)
            .map_err(|error| format!("cannot replace output `{}`: {error}", path.display()))
    })();
    if operation.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    operation
}

fn ensure_output_directory(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let mut current = root.to_path_buf();
    for component in relative.components() {
        let Component::Normal(segment) = component else {
            return Err(format!(
                "invalid generated output directory: {}",
                relative.display()
            ));
        };
        let path = current.join(segment);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => {}
            Ok(metadata) if !metadata.is_dir() => {
                return Err(format!(
                    "output parent is not a directory: {}",
                    path.display()
                ))
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&path).map_err(|error| {
                    format!(
                        "cannot create output directory `{}`: {error}",
                        path.display()
                    )
                })?;
            }
            Err(error) => {
                return Err(format!(
                    "cannot inspect output directory `{}`: {error}",
                    path.display()
                ))
            }
        }
        let canonical = fs::canonicalize(&path).map_err(|error| {
            format!(
                "cannot resolve output directory `{}`: {error}",
                path.display()
            )
        })?;
        if !canonical.starts_with(root) {
            return Err(format!(
                "output directory escapes canonical output root: {}",
                path.display()
            ));
        }
        if !canonical.is_dir() {
            return Err(format!(
                "output parent is not a directory: {}",
                path.display()
            ));
        }
        current = canonical;
    }
    Ok(current)
}

#[test]
fn a_compiled_file_replaces_the_output_without_leftovers() {
    let dir = std::env::temp_dir().join(format!("ubi-built-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("out")).unwrap();
    let (built, output) = (dir.join("built"), dir.join("out/app"));
    fs::write(&output, "an older and longer program").unwrap();

    fs::write(&built, "new program").unwrap();
    replace_output(&output, Contents::Built(&built)).unwrap();
    assert_eq!(fs::read(&output).unwrap(), b"new program");
    assert!(built.is_file(), "the build cache keeps its file");

    // A failed copy keeps the previous program.
    assert!(replace_output(&output, Contents::Built(&dir.join("missing"))).is_err());
    assert_eq!(fs::read(&output).unwrap(), b"new program");
    assert_eq!(fs::read_dir(dir.join("out")).unwrap().count(), 1);
    fs::remove_dir_all(&dir).unwrap();
}
