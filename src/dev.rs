use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::website::Website;
use ubi_lang::terminal;

// Check only compiler inputs, including unresolved imports. Keep unrelated trees
// (documentation, asset caches, etc.) out of native and embedded UI watches.
#[derive(Default)]
struct Inputs {
    files: BTreeMap<String, Input>,
    read_all: Option<Instant>,
}

struct Input {
    bytes: Option<Vec<u8>>,
    // Set once these bytes were compared with the file.
    stamp: Option<Stamp>,
}

/// Size and modified time, or none for a missing file.
type Stamp = Option<(u64, Option<SystemTime>)>;

/// Some tools keep the old modified time, so compare contents now and then.
const READ_ALL: Duration = Duration::from_secs(5);

impl Inputs {
    fn capture(compiler: &ubi_lang::Compiler, imports: &[ubi_lang::ImportRequest]) -> Self {
        let mut files = BTreeMap::new();
        for revision in compiler.source_revisions() {
            files.insert(
                revision.id.clone(),
                Input {
                    bytes: compiler.source_bytes(&revision.id).map(<[u8]>::to_vec),
                    stamp: None,
                },
            );
        }
        for id in imports.iter().filter_map(|i| i.target_id.as_ref()) {
            files.entry(id.clone()).or_insert(Input {
                bytes: None,
                stamp: None,
            });
        }
        Self {
            files,
            read_all: None,
        }
    }

    fn changed(&mut self, root: &Path) -> bool {
        let read_all = self.read_all.is_none_or(|last| last.elapsed() >= READ_ALL);
        if read_all {
            self.read_all = Some(Instant::now());
        }
        let mut budget = crate::cli::SourceBudget::default();
        self.files.is_empty()
            || self.files.iter_mut().any(|(id, known)| {
                // Taken before reading, so a later write always looks new.
                let stamp = fs::metadata(root.join(id))
                    .ok()
                    .map(|file| (file.len(), file.modified().ok()));
                if !read_all && known.stamp == Some(stamp) {
                    return false;
                }
                match crate::cli::load_source(root, id, false, &mut budget) {
                    Ok(next) if next == known.bytes => {
                        known.stamp = Some(stamp);
                        false
                    }
                    _ => true,
                }
            })
    }
}

// Watch the imported graph, including edits made while the host is starting.
pub(crate) fn changes(
    root: &Path,
    entry: &str,
    initial: &ubi_lang::Compiler,
) -> impl FnMut() -> Option<ubi_lang::Compiler> + Send + 'static {
    let (root, entry) = (root.to_owned(), entry.to_owned());
    let mut previous = Ok(initial.source_revisions());
    let mut inputs = Inputs::capture(initial, &[]);
    let parses = initial.parse_cache();
    move || {
        if !inputs.changed(&root) {
            return None;
        }
        let loaded = crate::cli::reload_compiler(&root, &entry, parses.clone());
        let next = loaded
            .as_ref()
            .map(ubi_lang::Compiler::source_revisions)
            .map_err(Clone::clone);
        if previous == next {
            return None;
        }
        previous = next;
        let compiler = loaded
            .map_err(|e| {
                inputs = Inputs::default();
                terminal::report_failed(&format!("ubi: {e}"), &e);
            })
            .ok()?;
        let checked = compiler.check();
        inputs = Inputs::capture(&compiler, &checked.imports);
        let mut valid = true;
        for d in checked.diagnostics {
            if d.severity == ubi_lang::Severity::Error {
                valid = false;
                if terminal::stderr().pretty() {
                    let _ = crate::cli::write_diagnostic(&mut std::io::stderr(), &d, &compiler);
                    continue;
                }
                eprintln!(
                    "{}:{} [{}] {}",
                    d.primary.source_id, d.primary.start, d.code, d.message
                );
            }
        }
        valid.then_some(compiler)
    }
}

enum WebsiteMode {
    Detect,
    Required,
    Off,
}

#[derive(Default)]
struct State {
    inputs: Inputs,
    entry: String,
    embedded: bool,
    website: Option<Website>,
    assets: u64,
    revision: u64,
    modules: BTreeMap<String, String>,
    errors: Vec<String>,
    parses: ubi_lang::ParseCache,
}

impl State {
    fn rebuild(
        &mut self,
        root: &Path,
        entry: &str,
        mode: WebsiteMode,
        stderr: &mut impl Write,
    ) -> Result<(), String> {
        self.revision += 1;
        self.modules.clear();
        self.errors.clear();
        // The caller shows a returned error in a terminal.
        let pretty = terminal::stderr().pretty();
        match crate::cli::reload_compiler(root, entry, self.parses.clone()) {
            Ok(compiler) => {
                let result = compiler.build();
                if self.embedded {
                    self.inputs = Inputs::capture(&compiler, &result.imports);
                }
                for (index, diagnostic) in result.diagnostics.into_iter().enumerate() {
                    if pretty && index != 0 {
                        let _ = writeln!(stderr);
                    }
                    let message = format!(
                        "{}:{}-{}: {:?}[{}]: {}",
                        diagnostic.primary.source_id,
                        diagnostic.primary.start,
                        diagnostic.primary.end,
                        diagnostic.severity,
                        diagnostic.code,
                        diagnostic.message
                    );
                    let _ = if pretty {
                        crate::cli::write_diagnostic(stderr, &diagnostic, &compiler)
                    } else {
                        writeln!(stderr, "{message}")
                    };
                    if diagnostic.severity == ubi_lang::Severity::Error {
                        self.errors.push(message);
                    }
                }
                if self.errors.is_empty() {
                    self.modules = result.javascript.unwrap_or_default();
                    if let Err(error) = self.check_host(root, entry, &compiler, mode) {
                        if !pretty {
                            let _ = writeln!(stderr, "{error}");
                        }
                        self.errors.push(error.clone());
                        return Err(error);
                    }
                }
            }
            Err(error) => {
                if !pretty {
                    let _ = writeln!(stderr, "ubi: {error}");
                }
                self.errors.push(error.clone());
                return Err(error);
            }
        }
        Ok(())
    }

    fn check_host(
        &mut self,
        root: &Path,
        entry: &str,
        compiler: &ubi_lang::Compiler,
        mode: WebsiteMode,
    ) -> Result<(), String> {
        if !matches!(mode, WebsiteMode::Off) {
            if let Some(mut site) = Website::load(compiler, entry)? {
                for module in self.modules.keys() {
                    site.check_asset(&format!("modules/{module}"))?;
                }
                let web = root.join("web");
                if web.try_exists().map_err(|e| e.to_string())? {
                    crate::package::visit_assets(root, &web, "", &mut |name, _| {
                        site.check_asset(&name)
                    })?;
                }
                self.website = Some(site);
                self.embedded = false;
                return Ok(());
            }
            if matches!(mode, WebsiteMode::Required) {
                return Err("website must still export site() Site from @ubi/web".into());
            }
        }
        if self.embedded {
            check_ui(compiler, entry)?;
        }
        Ok(())
    }
}

pub(crate) fn check_ui(compiler: &ubi_lang::Compiler, entry: &str) -> Result<(), String> {
    let inspection = compiler
        .inspect()
        .map_err(|_| "cannot inspect UI exports")?;
    let module = inspection
        .modules
        .iter()
        .find(|m| m.id == entry)
        .ok_or("missing UI module")?;
    for (name, count) in [("init", 0), ("view", 1), ("update", 2)] {
        if !module.exports.iter().any(|e| {
            e.name == name
                && matches!(&e.declaration,
            ubi_lang::DeclarationSummary::Function { parameters, asynchronous: false, effects, .. }
            if parameters.len() == count && effects.is_empty())
        }) {
            return Err(format!("Expected pure UI export {name} with {count} parameters. Custom web hosts need web/index.html."));
        }
    }
    Ok(())
}

/// The folder's name, which is what `ubi new` was given.
pub(crate) fn project_title(root: &Path) -> String {
    root.file_name()
        .map_or("Ubi app".into(), |name| name.to_string_lossy().into_owned())
}

pub(crate) fn serve(
    root: &Path,
    entry: &str,
    platform: &str,
    port: u16,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<u8, String> {
    let embedded = !root
        .join("web/index.html")
        .try_exists()
        .map_err(|e| e.to_string())?;
    let mut state = State {
        embedded,
        entry: format!("{}.mjs", entry.strip_suffix(".ubi").unwrap()),
        ..Default::default()
    };
    let started = Instant::now();
    let mode = if platform == "web" {
        WebsiteMode::Detect
    } else {
        WebsiteMode::Off
    };
    state.rebuild(root, entry, mode, stderr)?;
    if !state.errors.is_empty() {
        return Ok(1);
    }
    let embedded = state.embedded;
    let mut web = root.join("web");
    if !embedded && state.website.is_none() {
        web = fs::canonicalize(web).map_err(|e| e.to_string())?;
        if !web.starts_with(root) || asset(&web, "index.html", false).is_none() {
            return Err("web/index.html must be a public file within the project root".to_owned());
        }
    }
    let mut watched = if embedded {
        Snapshot::new()
    } else {
        snapshot(root)?
    };
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|error| format!("cannot start dev server: {error}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| error.to_string())?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    let url = format!("http://127.0.0.1:{port}/");
    let style = terminal::stdout();
    if style.pretty() {
        let text = style.banner(
            &project_title(root),
            &[
                ("Local", &url),
                ("Entry", entry),
                ("Target", platform),
                ("Ready", &format!("in {}", terminal::elapsed(started))),
            ],
            "Save a file to reload. Press Ctrl+C to stop.",
        );
        writeln!(stdout, "{text}")
    } else {
        writeln!(stdout, "{url}")
    }
    .and_then(|()| stdout.flush())
    .map_err(|error| error.to_string())?;
    let preview = open_preview(platform, port, stderr)?;
    let mut checked = Instant::now();
    let mut pause = ubi_lang::serve::watch_pause(Duration::ZERO);
    let mut watch_failed = false;
    let mut pending: Option<std::thread::JoinHandle<(State, Vec<u8>)>> = None;
    loop {
        if preview
            .as_ref()
            .is_some_and(|p| p.stopped.try_recv().is_ok())
        {
            return Ok(0);
        }
        if pending.as_ref().is_some_and(|task| task.is_finished()) {
            let (updated, diagnostics) = pending
                .take()
                .unwrap()
                .join()
                .map_err(|_| "dev compiler stopped")?;
            let _ = stderr.write_all(&diagnostics);
            if state.website.is_some() && !updated.errors.is_empty() {
                state.revision = updated.revision;
                state.errors = updated.errors;
            } else {
                state = updated;
            }
        }
        if pending.is_none() && checked.elapsed() >= pause {
            let started = Instant::now();
            let next = if embedded {
                Ok(Snapshot::new())
            } else {
                snapshot(root)
            };
            match next {
                Ok(next)
                    if next != watched
                        || watch_failed
                        || (embedded && state.inputs.changed(root)) =>
                {
                    let assets_changed = !embedded
                        && watched
                            .iter()
                            .filter(|(p, _)| p.starts_with(root.join("web")))
                            .ne(next.iter().filter(|(p, _)| p.starts_with(root.join("web"))));
                    watched = next;
                    watch_failed = false;
                    let mut candidate = State {
                        embedded,
                        entry: state.entry.clone(),
                        revision: state.revision,
                        assets: state.assets + u64::from(assets_changed),
                        parses: state.parses.clone(),
                        ..Default::default()
                    };
                    let (root, entry) = (root.to_owned(), entry.to_owned());
                    let mode = if state.website.is_some() {
                        WebsiteMode::Required
                    } else {
                        WebsiteMode::Off
                    };
                    pending = Some(std::thread::spawn(move || {
                        let mut diagnostics = Vec::new();
                        let started = Instant::now();
                        if terminal::stderr().pretty() {
                            diagnostics.push(b'\n');
                        }
                        let rebuilt = candidate.rebuild(&root, &entry, mode, &mut diagnostics);
                        let style = terminal::stderr();
                        if style.pretty() {
                            let _ = match rebuilt {
                                Err(error) => writeln!(diagnostics, "{}", style.failed(&error)),
                                Ok(()) if !candidate.errors.is_empty() => Ok(()),
                                Ok(()) => writeln!(
                                    diagnostics,
                                    "{}",
                                    style.done(&format!(
                                        "Rebuilt in {}",
                                        terminal::elapsed(started)
                                    ))
                                ),
                            };
                        }
                        (candidate, diagnostics)
                    }));
                }
                Ok(_) => {}
                Err(error) => {
                    watch_failed = true;
                    if state.errors != [error.clone()] {
                        state.revision += 1;
                        if state.website.is_none() {
                            state.modules.clear();
                        }
                        state.errors = vec![error.clone()];
                        let style = terminal::stderr();
                        let _ = if style.pretty() {
                            writeln!(stderr, "{}", style.failed(&error))
                        } else {
                            writeln!(stderr, "ubi: {error}")
                        };
                    }
                }
            }
            checked = Instant::now();
            pause = ubi_lang::serve::watch_pause(started.elapsed());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = respond(&mut stream, &web, port, &state);
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err(error) => return Err(format!("dev server connection error: {error}")),
        }
    }
}

#[path = "dev_target.rs"]
mod target;
#[cfg(feature = "native-ui")]
pub(crate) use target::android_sdk_dir;
use target::Target;

// Allocate a separate device port. Never replace a user's existing reverse rule.
struct AndroidPreview {
    target: Target,
    device_port: String,
    stopped: std::sync::mpsc::Receiver<()>,
}

impl Drop for AndroidPreview {
    fn drop(&mut self) {
        let _ = self
            .target
            .adb()
            .args(["reverse", "--remove", &self.device_port])
            .status();
    }
}

#[cfg(feature = "native-ui")]
#[path = "dev_mobile.rs"]
pub(crate) mod mobile;

fn reverse(port: u16, target: Target) -> Result<(u16, AndroidPreview), String> {
    let output = target
        .adb()
        .args(["reverse", "tcp:0", &format!("tcp:{port}")])
        .output()
        .map_err(|e| format!("cannot run adb reverse: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "adb reverse failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let device = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<u16>()
        .map_err(|_| "adb did not return a device port")?;
    let (tx, stopped) = std::sync::mpsc::channel();
    let preview = AndroidPreview {
        target,
        device_port: format!("tcp:{device}"),
        stopped,
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        let _ = runtime.block_on(tokio::signal::ctrl_c());
        let _ = tx.send(());
    });
    Ok((device, preview))
}

fn open_preview(
    platform: &str,
    port: u16,
    stderr: &mut impl Write,
) -> Result<Option<AndroidPreview>, String> {
    use std::process::Command;
    let mut preview = None;
    let mut launch = match platform {
        "android" => {
            let (device, guard) = reverse(port, Target::discover(platform)?)?;
            let mut command = guard.target.adb();
            preview = Some(guard);
            command.args([
                "shell",
                "am",
                "start",
                "-a",
                "android.intent.action.VIEW",
                "-d",
                &format!("http://127.0.0.1:{device}/"),
            ]);
            command
        }
        "ios" => {
            let target = Target::discover(platform)?;
            let mut command = Command::new(target.tool);
            command.args([
                "simctl",
                "openurl",
                &target.id,
                &format!("http://127.0.0.1:{port}/"),
            ]);
            command
        }
        _ => return Ok(None),
    };
    let opening = format!("Opening {platform} browser preview (web renderer)");
    let style = terminal::stderr();
    let _ = if style.pretty() {
        writeln!(stderr, "{}", style.dim(&opening))
    } else {
        writeln!(stderr, "{opening}")
    };
    if !launch
        .status()
        .map_err(|e| format!("cannot launch {platform} preview: {e}"))?
        .success()
    {
        return Err(format!(
            "cannot launch {platform} preview; check the connected device or booted simulator"
        ));
    }
    Ok(preview)
}

type Snapshot = BTreeMap<PathBuf, (u64, Option<SystemTime>)>;

fn snapshot(root: &Path) -> Result<Snapshot, String> {
    let mut files = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    let mut count = 0;
    while let Some(directory) = pending.pop() {
        for item in
            fs::read_dir(directory).map_err(|error| format!("cannot watch project: {error}"))?
        {
            let item = item.map_err(|error| error.to_string())?;
            let name = item.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || matches!(name.as_ref(), "target" | "node_modules") {
                continue;
            }
            count += 1;
            if count > 4096 {
                return Err("dev watch exceeds 4096-entry limit".to_owned());
            }
            let ty = item.file_type().map_err(|error| error.to_string())?;
            if ty.is_symlink() {
                continue;
            }
            let path = item.path();
            if ty.is_dir() {
                pending.push(path);
            } else if ty.is_file()
                && (path.extension().is_some_and(|ext| ext == "ubi")
                    || path.starts_with(root.join("web")))
            {
                let metadata = item.metadata().map_err(|error| error.to_string())?;
                files.insert(path, (metadata.len(), metadata.modified().ok()));
            }
        }
    }
    Ok(files)
}

fn decode_path(raw: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let raw = raw.as_bytes();
    let mut index = 0;
    while index < raw.len() {
        if raw[index] == b'%' {
            let hex = std::str::from_utf8(raw.get(index + 1..index + 3)?).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            bytes.push(raw[index]);
            index += 1;
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    if path.contains('\\')
        || path.contains(':')
        || path.chars().any(char::is_control)
        || path.split('/').any(|part| part.starts_with('.'))
    {
        return None;
    }
    Some(path)
}

fn asset(web: &Path, relative: &str, website: bool) -> Option<(Vec<u8>, &'static str)> {
    if relative
        .split('/')
        .any(|part| part.is_empty() || part.starts_with('.'))
    {
        return None;
    }
    let path = fs::canonicalize(web.join(relative)).ok()?;
    if !path.starts_with(web)
        || !path.is_file()
        || path
            .strip_prefix(web)
            .ok()?
            .components()
            .any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
    {
        return None;
    }
    let mime = match path.extension()?.to_str()? {
        "ubi" | "txt" if website => "text/plain; charset=utf-8",
        "xml" if website => "application/xml; charset=utf-8",
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "wasm" => "application/wasm",
        _ => return None,
    };
    if fs::metadata(&path).ok()?.len() > 8 * 1024 * 1024 {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 8 * 1024 * 1024 {
        return None;
    }
    Some((bytes, mime))
}

fn respond(stream: &mut TcpStream, web: &Path, port: u16, state: &State) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_millis(200)))?;
    stream.set_write_timeout(Some(Duration::from_millis(200)))?;
    let started = Instant::now();
    let mut request = Vec::new();
    let mut buffer = [0; 1024];
    while !request.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
        let remaining = Duration::from_millis(500).saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return response(stream, 408, "text/plain", b"Request timeout", false);
        }
        stream.set_read_timeout(Some(remaining.min(Duration::from_millis(200))))?;
        let count = match stream.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(count) => count,
            Err(_) => return response(stream, 408, "text/plain", b"Request timeout", false),
        };
        request.extend_from_slice(&buffer[..count]);
        if request.len() > 8192 {
            return Ok(());
        }
        if started.elapsed() > Duration::from_millis(500) {
            return response(stream, 408, "text/plain", b"Request timeout", false);
        }
    }
    let Ok(request) = std::str::from_utf8(&request) else {
        return response(stream, 400, "text/plain", b"Invalid request", false);
    };
    let mut lines = request.split("\r\n");
    let parts: Vec<_> = lines.next().unwrap_or("").split_whitespace().collect();
    if parts.len() != 3 || !matches!(parts[2], "HTTP/1.1" | "HTTP/1.0") {
        return response(stream, 400, "text/plain", b"Invalid request", false);
    }
    let head = parts[0] == "HEAD";
    if !matches!(parts[0], "GET" | "HEAD") {
        return response(stream, 405, "text/plain", b"GET or HEAD required", head);
    }
    let hosts: Vec<_> = lines
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("host"))
        .map(|(_, value)| value.trim())
        .collect();
    if hosts.len() != 1
        || (hosts[0] != format!("127.0.0.1:{port}") && hosts[0] != format!("localhost:{port}"))
    {
        return response(stream, 403, "text/plain", b"Loopback Host required", head);
    }
    let raw = parts[1].split('?').next().unwrap_or("");
    let Some(path) =
        decode_path(raw).filter(|path| path.starts_with('/') && !path.starts_with("//"))
    else {
        return response(stream, 400, "text/plain", b"Invalid path", head);
    };
    if path == "/__ubi/status" {
        let data = serde_json::json!({"revision": state.revision, "errors": state.errors,
                "entry": state.entry, "embedded": state.embedded, "assets": state.assets})
        .to_string();
        return response(stream, 200, "application/json", data.as_bytes(), head);
    }
    if path == "/__ubi/dev.js" {
        return response(stream, 200, "text/javascript", RELOAD.as_bytes(), head);
    }
    if state.embedded {
        if let Some((mime, bytes)) = embedded_asset(&path) {
            return response(stream, 200, mime, bytes.as_bytes(), head);
        }
    }
    // Version the directory, so all relative imports use the same generation.
    let versioned = path
        .strip_prefix("/__ubi/live/")
        .and_then(|s| s.split_once('/'));
    if let Some((rev, _)) = versioned {
        if rev != state.revision.to_string() {
            return response(stream, 409, "text/plain", b"Stale revision", head);
        }
    }
    if let Some(module) = path
        .strip_prefix("/__ubi/modules/")
        .or_else(|| versioned.map(|(_, name)| name))
    {
        if !state.errors.is_empty() && state.website.is_none() {
            return response(
                stream,
                503,
                "text/plain",
                b"Fix compilation errors before loading modules",
                head,
            );
        }
        return match state.modules.get(module) {
            Some(source) => response(
                stream,
                200,
                "text/javascript; charset=utf-8",
                source.as_bytes(),
                head,
            ),
            None => response(stream, 404, "text/plain", b"Module not found", head),
        };
    }
    if state.embedded {
        return response(stream, 404, "text/plain", b"Asset not found", head);
    }
    if let Some(site) = &state.website {
        match site.render(&path) {
            Ok(Some(mut html)) => {
                html.push_str(RELOAD_TAG);
                return response(
                    stream,
                    200,
                    "text/html; charset=utf-8",
                    html.as_bytes(),
                    head,
                );
            }
            Err(error) => {
                let message = crate::website_html::escaped(&error);
                let html = format!(
                    "<!doctype html><meta charset=\"utf-8\"><pre>{message}</pre>{RELOAD_TAG}"
                );
                return response(
                    stream,
                    500,
                    "text/html; charset=utf-8",
                    html.as_bytes(),
                    head,
                );
            }
            Ok(None) => {}
        }
    }
    let relative = if path == "/" {
        "index.html"
    } else {
        &path[1..]
    };
    match asset(web, relative, state.website.is_some()) {
        Some((mut bytes, mime)) => {
            if relative == "index.html" {
                bytes.extend_from_slice(RELOAD_TAG.as_bytes());
            }
            response(stream, 200, mime, &bytes, head)
        }
        None => {
            if let Some(bytes) = state
                .website
                .as_ref()
                .and_then(|site| site.metadata(relative))
            {
                let mime = if relative == "robots.txt" {
                    "text/plain; charset=utf-8"
                } else {
                    "application/xml; charset=utf-8"
                };
                return response(stream, 200, mime, bytes, head);
            }
            response(stream, 404, "text/plain", b"Public asset not found", head)
        }
    }
}

fn response(
    stream: &mut TcpStream,
    status: u16,
    mime: &str,
    bytes: &[u8],
    head: bool,
) -> std::io::Result<()> {
    write!(stream, "HTTP/1.1 {status} Response\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", bytes.len())?;
    if !head {
        stream.write_all(bytes)?;
    }
    Ok(())
}

const RELOAD: &str = include_str!("dev.js");
const RELOAD_TAG: &str = "\n<script type=\"module\" src=\"/__ubi/dev.js\"></script>";

fn embedded_asset(path: &str) -> Option<(&'static str, &'static str)> {
    if matches!(path, "/" | "/index.html") {
        return Some(("text/html; charset=utf-8", include_str!("dev.html")));
    }
    let name = path.strip_prefix("/__ubi/ui/")?;
    let mime = if name.ends_with(".css") {
        "text/css"
    } else {
        "text/javascript; charset=utf-8"
    };
    Some((mime, crate::web_host::runtime(name)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "release preview benchmark"]
    fn benchmark_preview_rebuild() {
        let root = std::env::temp_dir().join(format!("ubi-rebuild-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        crate::package::init(&root, "universal").unwrap();
        fs::write(root.join("main.ubi"), "export fn main() int = 1").unwrap();
        for (entry, embedded, from, to) in [
            ("main.ubi", false, "= 1", "= 2"),
            ("src/counter.ubi", true, "Count:", "Total:"),
        ] {
            let path = root.join(entry);
            let original = fs::read_to_string(&path).unwrap();
            let edited = original.replace(from, to);
            assert_ne!(original, edited);
            let mut samples = [Vec::new(), Vec::new()];
            for _ in 0..7 {
                let mut state = State {
                    embedded,
                    ..State::default()
                };
                let mut first = None;
                for (i, source) in [&original, &edited].into_iter().enumerate() {
                    fs::write(&path, source).unwrap();
                    let start = Instant::now();
                    state
                        .rebuild(&root, entry, WebsiteMode::Off, &mut std::io::sink())
                        .unwrap();
                    samples[i].push(start.elapsed());
                    assert!(state.errors.is_empty(), "{:?}", state.errors);
                    if let Some(old) = first.take() {
                        assert_ne!(state.modules, old);
                    } else {
                        first = Some(state.modules.clone());
                    }
                }
            }
            samples.iter_mut().for_each(|times| times.sort());
            println!(
                "{entry} median fresh {:?}, edit {:?}",
                samples[0][3], samples[1][3]
            );
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unchanged_files_are_compared_by_size_and_time_between_full_reads() {
        let root = std::env::temp_dir().join(format!("ubi-stamp-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let main = root.join("main.ubi");
        fs::write(&main, "export fn main() int = 1").unwrap();
        let compiler = crate::cli::load_compiler(&root, "main.ubi").unwrap();
        let mut inputs = Inputs::capture(&compiler, &[]);
        assert!(!inputs.changed(&root));

        // An edit that keeps the size and time waits for the next full read.
        let time = fs::metadata(&main).unwrap().modified().unwrap();
        fs::write(&main, "export fn main() int = 2").unwrap();
        let file = fs::File::options().write(true).open(&main).unwrap();
        file.set_modified(time).unwrap();
        drop(file);
        assert!(!inputs.changed(&root));
        inputs.read_all = None;
        assert!(inputs.changed(&root));

        // An ordinary edit is noticed at once.
        fs::write(&main, "export fn main() int = 1").unwrap();
        assert!(!inputs.changed(&root));
        fs::write(&main, "export fn main() int = 10").unwrap();
        assert!(inputs.changed(&root));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn watches_missing_modules_and_stops_watching_removed_imports() {
        let root = std::env::temp_dir().join(format!("ubi-watch-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let main = root.join("main.ubi");
        let lib = root.join("lib.ubi");
        fs::write(&main, "export fn main() int = 1").unwrap();
        let initial = crate::cli::load_compiler(&root, "main.ubi").unwrap();
        let mut changed = changes(&root, "main.ubi", &initial);
        assert!(changed().is_none());
        fs::write(
            &main,
            r#"import { value } from "./lib.ubi"; export fn main() int = value()"#,
        )
        .unwrap();
        assert!(changed().is_none());
        fs::write(&lib, "export fn value() int = 2").unwrap();
        assert!(changed().is_some());
        fs::write(&main, "export fn main() int = 3").unwrap();
        assert!(changed().is_some());
        fs::remove_file(lib).unwrap();
        assert!(changed().is_none());
        fs::remove_file(main).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn nonblocking_connection_waits_for_headers_within_read_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        // BSD/macOS can preserve the listener's nonblocking mode on accept.
        stream.set_nonblocking(true).unwrap();
        let (start, ready) = std::sync::mpsc::channel();
        let request = std::thread::spawn(move || {
            ready.recv().unwrap();
            std::thread::sleep(Duration::from_millis(50));
            write!(
                client,
                "GET /__ubi/status HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
            )
            .unwrap();
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            response
        });
        let state = State::default();
        start.send(()).unwrap();
        respond(&mut stream, Path::new("."), port, &state).unwrap();
        drop(stream);
        let response = request.join().unwrap();
        assert!(
            response.starts_with("HTTP/1.1 200 Response\r\n"),
            "{response}"
        );
    }

    #[test]
    fn idle_connection_receives_request_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_nonblocking(true).unwrap();
        let state = State::default();
        respond(&mut stream, Path::new("."), port, &state).unwrap();
        drop(stream);
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        assert!(
            response.starts_with("HTTP/1.1 408 Response\r\n"),
            "{response}"
        );
    }
}
