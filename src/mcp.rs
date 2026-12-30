//! `ubi mcp`: the Ubi command line as tools for AI agents, over the Model
//! Context Protocol. Every tool runs this same program as a child process, so
//! a crash, a stray print or an endless loop cannot reach the protocol stream.

use crate::skill;
use serde_json::{json, Map, Value};
use std::collections::VecDeque;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

/// Requests name this version themselves, without a handshake.
const MODERN: &str = "2026-07-28";
/// Versions that start with `initialize`, newest first.
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const MAX_MESSAGE: usize = 8 * 1024 * 1024;
const MAX_OUTPUT: usize = 48 * 1024;
/// Clients often give up after 60 seconds, before they would see the explanation.
const DEFAULT_SECONDS: u64 = 30;
const CLOSING: Duration = Duration::from_secs(2);

const INSTRUCTIONS: &str = "Ubi is a statically typed language that is newer than most training data, so do not guess its syntax. Read ubi_docs first, try small programs with ubi_check or ubi_run and the `source` argument, and look up real signatures with ubi_api. For a project, pass `root` as the absolute path of the folder that holds ubi.json. Run ubi_check and ubi_test after each change.";

pub fn run() -> Result<(), String> {
    let (send, events) = mpsc::channel();
    // Reading on its own thread lets a cancel or a closed client stop a tool.
    thread::spawn(move || {
        let mut input = io::stdin().lock();
        while let Ok(Some(line)) = read_message(&mut input) {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    Server::new(events)
        .serve(&mut io::stdout().lock())
        .map_err(|error| error.to_string())
}

/// One line without its line ending. `Err(())` inside marks a line that is too long.
fn read_message(input: &mut impl BufRead) -> io::Result<Option<Result<Vec<u8>, ()>>> {
    let mut line = Vec::new();
    let mut long = false;
    loop {
        let bytes = input.fill_buf()?;
        if bytes.is_empty() {
            return Ok((long || !line.is_empty()).then_some(if long { Err(()) } else { Ok(line) }));
        }
        let end = bytes.iter().position(|byte| *byte == b'\n');
        let part = &bytes[..end.unwrap_or(bytes.len())];
        long |= line.len() + part.len() > MAX_MESSAGE;
        if !long {
            line.extend_from_slice(part);
        }
        let used = part.len() + usize::from(end.is_some());
        input.consume(used);
        if end.is_some() {
            return Ok(Some(if long { Err(()) } else { Ok(line) }));
        }
    }
}

fn failure(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

struct Server {
    events: Receiver<Result<Vec<u8>, ()>>,
    waiting: VecDeque<Result<Vec<u8>, ()>>,
    closed: Option<Instant>,
    initialized: bool,
}

enum Outcome {
    Finished(Option<i32>),
    TimedOut,
    Cancelled,
}

impl Server {
    fn new(events: Receiver<Result<Vec<u8>, ()>>) -> Self {
        Self {
            events,
            waiting: VecDeque::new(),
            closed: None,
            initialized: false,
        }
    }

    fn serve(&mut self, out: &mut impl Write) -> io::Result<()> {
        loop {
            let line = match self.waiting.pop_front() {
                Some(line) => line,
                None if self.closed.is_some() => return Ok(()),
                None => match self.events.recv() {
                    Ok(line) => line,
                    Err(_) => return Ok(()),
                },
            };
            let message = line
                .ok()
                .and_then(|line| serde_json::from_slice::<Value>(&line).ok());
            let reply = match message {
                None => Some(failure(Value::Null, -32700, "Parse error")),
                Some(Value::Array(batch)) if !batch.is_empty() => {
                    let replies: Vec<_> = batch.iter().filter_map(|m| self.answer(m)).collect();
                    (!replies.is_empty()).then_some(Value::Array(replies))
                }
                Some(message) => self.answer(&message),
            };
            if let Some(reply) = reply {
                // Compact JSON escapes line breaks, so one message is one line.
                writeln!(out, "{reply}")?;
                out.flush()?;
            }
        }
    }

    fn answer(&mut self, message: &Value) -> Option<Value> {
        let id = message.get("id").cloned();
        let Some(method) = message["method"].as_str() else {
            // A response has no method and needs no reply.
            let response = message.get("result").or(message.get("error")).is_some();
            return (!response)
                .then(|| failure(id.unwrap_or(Value::Null), -32600, "Invalid request"));
        };
        let id = id?;
        if !(id.is_string() || id.is_number()) {
            return Some(failure(Value::Null, -32600, "Invalid request id"));
        }
        let params = &message["params"];
        let modern = params["_meta"].get(VERSION_KEY);
        if let Some(version) = modern {
            if version != MODERN {
                let mut reply = failure(id, -32022, "Unsupported protocol version");
                reply["error"]["data"] = json!({"supported":[MODERN],"requested":version});
                return Some(reply);
            }
            if !params["_meta"][CAPABILITIES_KEY].is_object() {
                let text = format!("Missing _meta field {CAPABILITIES_KEY}");
                return Some(failure(id, -32602, &text));
            }
        } else if !self.initialized && !matches!(method, "initialize" | "ping") {
            let text = format!("Send _meta field {VERSION_KEY} ({MODERN}) or call initialize");
            return Some(failure(id, -32602, &text));
        }
        let info = json!({"name":"ubi","title":"Ubi","version":env!("CARGO_PKG_VERSION")});
        let mut result = match (method, modern.is_some()) {
            ("initialize", false) => {
                self.initialized = true;
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                let version = LEGACY.iter().find(|v| **v == asked).unwrap_or(&LEGACY[0]);
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {}},
                    "serverInfo": info,
                    "instructions": INSTRUCTIONS
                })
            }
            ("ping", false) => json!({}),
            ("server/discover", true) => json!({
                "supportedVersions": [MODERN],
                "capabilities": {"tools": {}},
                "instructions": INSTRUCTIONS,
                "ttlMs": 3_600_000,
                "cacheScope": "public"
            }),
            ("tools/list", true) => {
                json!({"tools": tools(), "ttlMs": 3_600_000, "cacheScope": "public"})
            }
            ("tools/list", false) => json!({"tools": tools()}),
            ("tools/call", _) => {
                let name = params["name"].as_str().unwrap_or_default();
                let all = tools();
                let Some(tool) = all.iter().find(|tool| tool["name"] == name) else {
                    return Some(failure(id, -32602, &format!("Unknown tool: {name}")));
                };
                let called = arguments(tool, &params["arguments"])
                    .and_then(|arguments| self.call(name, &arguments, &id));
                let (text, failed) = match called {
                    Ok(Some((text, ok))) => (text, !ok),
                    Ok(None) => return None,
                    Err(problem) => (problem, true),
                };
                json!({"content":[{"type":"text","text":text}],"isError":failed})
            }
            _ => return Some(failure(id, -32601, &format!("Method not found: {method}"))),
        };
        if modern.is_some() {
            result["resultType"] = json!("complete");
            result["_meta"] = json!({"io.modelcontextprotocol/serverInfo": info});
        }
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }

    /// The text for the agent and whether the command succeeded, or `None` once cancelled.
    fn call(
        &mut self,
        name: &str,
        arguments: &Map<String, Value>,
        id: &Value,
    ) -> Result<Option<(String, bool)>, String> {
        let text = |key: &str| arguments.get(key).and_then(Value::as_str);
        if name == "ubi_docs" {
            return Ok(Some((docs(text("query").unwrap_or_default()), true)));
        }
        let mut folder = match text("root") {
            None => std::env::current_dir().map_err(|error| error.to_string())?,
            Some(root) => PathBuf::from(root),
        };
        if !folder.is_dir() {
            return Err(format!(
                "`root` is not a folder: {}. Pass the absolute path of the project.",
                folder.display()
            ));
        }
        for key in ["file", "function", "target", "query"] {
            if text(key).is_some_and(|value| value.is_empty() || value.starts_with('-')) {
                return Err(format!("`{key}` must not be empty or start with `-`"));
            }
        }
        let mut file = text("file").map(|file| source_id(&folder, file));
        let snippet = match text("source") {
            None => None,
            Some(_) if text("root").is_some() => {
                return Err("`source` can't use a project, so leave out `root`. To use packages or other files, save the code and pass `root` and `file`.".into());
            }
            Some(_) if file.is_some() => {
                return Err("Pass `file` or `source`, not both".into());
            }
            Some(source) => {
                let snippet = Snippet::new(source).map_err(|error| error.to_string())?;
                folder = snippet.0.clone();
                file = Some("main.ubi".into());
                Some(snippet)
            }
        };
        if name == "ubi_run" && file.is_none() {
            return Err("Pass `source` with a program, or `file`".into());
        }

        let mut command = vec![match name {
            "ubi_check" => "check",
            "ubi_test" => "test",
            "ubi_run" => "run",
            "ubi_api" => "doc",
            "ubi_format" => "fmt",
            _ => "search",
        }
        .to_owned()];
        command.extend(file.clone());
        if name == "ubi_packages" {
            command.extend(text("query").map(str::to_owned));
        }
        if name == "ubi_run" {
            command.extend(["--engine".into(), "interpreter".into()]);
        }
        for key in ["target", "function"] {
            // A named file is checked by itself, so the project's targets don't apply.
            if key == "target" && file.is_some() {
                continue;
            }
            if let Some(value) = text(key) {
                command.extend([format!("--{key}"), value.to_owned()]);
            }
        }
        if let Some(values) = arguments.get("args") {
            command.extend(["--args".into(), values.to_string()]);
        }
        let only_check = arguments.get("check_only") == Some(&Value::Bool(true));
        if only_check {
            command.push("--check".into());
        }
        let seconds = arguments
            .get("timeout_seconds")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_SECONDS);

        let (outcome, out, err) = self
            .child(&folder, &command, Duration::from_secs(seconds), id)
            .map_err(|error| format!("Could not start ubi: {error}"))?;
        drop(snippet);
        let mut output = match (out.trim_end(), err.trim_end()) {
            (out, "") => out.to_owned(),
            ("", err) => err.to_owned(),
            (out, err) => format!("{out}\n{err}"),
        };
        let code = match outcome {
            Outcome::Cancelled => return Ok(None),
            Outcome::TimedOut => {
                let note = format!(
                    "Stopped after {seconds} seconds. Look for a loop that never ends, or pass a larger timeout_seconds."
                );
                return Ok(Some((join(&note, &clip(output)), false)));
            }
            Outcome::Finished(code) => code,
        };
        let ok = code == Some(0);
        if name == "ubi_api" && ok {
            output = api(&output, text("name"));
        }
        let note = match (name, ok) {
            ("ubi_check", true) => "No errors found.",
            ("ubi_run", true) if output.is_empty() => "The program finished and returned nothing.",
            ("ubi_format", true) if only_check => "Every file is formatted.",
            ("ubi_format", true) => "Formatted.",
            ("ubi_format", false) if output.is_empty() => {
                "Some files are not formatted. Call ubi_format without check_only."
            }
            ("ubi_packages", true) if output.is_empty() => {
                "No package matches. Try a shorter word, or leave out query to list all."
            }
            (_, false) if output.is_empty() => "The command failed without a message.",
            _ => "",
        };
        Ok(Some((join(note, &clip(output)), ok)))
    }

    fn child(
        &mut self,
        folder: &Path,
        arguments: &[String],
        limit: Duration,
        id: &Value,
    ) -> io::Result<(Outcome, String, String)> {
        let mut command = Command::new(std::env::current_exe()?);
        command
            .args(arguments)
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn()?;
        let out = collect(child.stdout.take());
        let err = collect(child.stderr.take());
        let outcome = self.wait(&mut child, Instant::now() + limit, id);
        if !matches!(outcome, Ok(Outcome::Finished(_))) {
            let _ = child.kill();
            let _ = child.wait();
        }
        let text = |reader: thread::JoinHandle<Vec<u8>>| {
            String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned()
        };
        Ok((outcome?, text(out), text(err)))
    }

    fn wait(&mut self, child: &mut Child, limit: Instant, id: &Value) -> io::Result<Outcome> {
        let mut pause = Duration::from_millis(2);
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(Outcome::Finished(status.code()));
            }
            let now = Instant::now();
            if now >= limit {
                return Ok(Outcome::TimedOut);
            }
            // A closed client gets a moment to receive what is almost ready.
            if self.closed.is_some_and(|closed| now >= closed + CLOSING) {
                self.waiting.clear();
                return Ok(Outcome::Cancelled);
            }
            let event = if self.closed.is_some() {
                thread::sleep(pause);
                self.events.try_recv().map_err(|error| match error {
                    TryRecvError::Empty => RecvTimeoutError::Timeout,
                    TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
                })
            } else {
                self.events.recv_timeout(pause)
            };
            match event {
                Ok(line) => match cancelled(&line) {
                    Some(other) if other == *id => return Ok(Outcome::Cancelled),
                    Some(other) => self.waiting.retain(|line| request(line) != other),
                    None => self.waiting.push_back(line),
                },
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.closed.get_or_insert(now);
                }
            }
            pause = (pause * 2).min(Duration::from_millis(50));
        }
    }
}

/// The id of the request this message cancels.
fn cancelled(line: &Result<Vec<u8>, ()>) -> Option<Value> {
    let message = serde_json::from_slice::<Value>(line.as_ref().ok()?).ok()?;
    let id = message["params"].get("requestId")?;
    (message["method"] == "notifications/cancelled").then(|| id.clone())
}

fn request(line: &Result<Vec<u8>, ()>) -> Value {
    line.as_ref()
        .ok()
        .and_then(|line| serde_json::from_slice::<Value>(line).ok())
        .map_or(Value::Null, |message| message["id"].clone())
}

/// Reads to the end so the child never blocks, but keeps only what can be shown.
fn collect(stream: Option<impl Read + Send + 'static>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut kept = Vec::new();
        let Some(mut stream) = stream else {
            return kept;
        };
        // `ubi_api` filters long output, so keep more here than `clip` shows.
        let _ = stream.by_ref().take(4 * 1024 * 1024).read_to_end(&mut kept);
        let _ = io::copy(&mut stream, &mut io::sink());
        kept
    })
}

fn clip(mut text: String) -> String {
    if text.len() > MAX_OUTPUT {
        let mut end = MAX_OUTPUT;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str("\n[The rest was left out because it is too long.]");
    }
    text
}

fn join(note: &str, output: &str) -> String {
    match (note, output) {
        ("", output) => output.to_owned(),
        (note, "") => note.to_owned(),
        (note, output) => format!("{note}\n{output}"),
    }
}

/// The path the CLI expects: relative to the project, with forward slashes.
fn source_id(root: &Path, file: &str) -> String {
    let path = Path::new(file);
    let inside = path.strip_prefix(root).map(Path::to_path_buf).or_else(|_| {
        // Drive letters, links and short names can spell the same folder differently.
        let (root, path) = (root.canonicalize()?, path.canonicalize()?);
        path.strip_prefix(root)
            .map(Path::to_path_buf)
            .map_err(io::Error::other)
    });
    let file = match inside {
        Ok(inside) if path.is_absolute() => inside.to_string_lossy().into_owned(),
        _ => file.to_owned(),
    };
    let file = if cfg!(windows) {
        file.replace('\\', "/")
    } else {
        file
    };
    file.trim_start_matches("./").to_owned()
}

/// A folder of its own for one program, removed afterwards.
struct Snippet(PathBuf);
impl Snippet {
    fn new(source: &str) -> io::Result<Self> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        let folder = std::env::temp_dir().join(format!(
            "ubi-mcp-{}-{time}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&folder)?;
        let snippet = Self(folder);
        std::fs::write(snippet.0.join("main.ubi"), source)?;
        Ok(snippet)
    }
}
impl Drop for Snippet {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0.join("main.ubi"));
        let _ = std::fs::remove_dir(&self.0);
    }
}

fn tools() -> Vec<Value> {
    let root = json!({"type":"string","description":"Absolute path of the project folder, the one with ubi.json. Defaults to the folder the server was started in."});
    let file = json!({"type":"string","description":"A .ubi file, relative to root. Defaults to the project's entry."});
    let source = json!({"type":"string","description":"A complete one-file program to use instead of a project file. It cannot import packages or other files. For those, pass root and file."});
    let target = json!({"type":"string","description":"Needed when ubi.json lists several targets, for example web or desktop. Not used with file."});
    let timeout = json!({"type":"integer","minimum":1,"maximum":600,"description":"Stop after this many seconds. 30 by default. Your client may have a shorter limit of its own."});
    let tool =
        |name: &str, title: &str, about: &str, read: bool, properties: Value, required: Value| {
            json!({
                "name": name,
                "title": title,
                "description": about,
                "inputSchema": {
                    "type": "object",
                    "properties": properties,
                    "required": required,
                    "additionalProperties": false
                },
                "annotations": {
                    "readOnlyHint": read,
                    "destructiveHint": false,
                    "idempotentHint": true,
                    "openWorldHint": false
                }
            })
        };
    vec![
        tool(
            "ubi_docs",
            "Read the Ubi guide",
            "Find how something is written in Ubi. Returns the matching sections of the guide and reference with working examples. Without a query it returns the guide to start with.",
            true,
            json!({"query":{"type":"string","description":"A few words, for example: match enum, save data, for loop, ubi package"}}),
            json!([]),
        ),
        tool(
            "ubi_check",
            "Check for errors",
            "Find syntax and type errors without running anything. Use source to test whether a piece of Ubi is valid.",
            true,
            json!({"root":root,"file":file,"source":source,"target":target,"timeout_seconds":timeout}),
            json!([]),
        ),
        tool(
            "ubi_run",
            "Run a program",
            "Run an exported function, main by default, and return its result. The program gets no access to files, the network or the console.",
            true,
            json!({
                "root":root,"file":file,"source":source,
                "function":{"type":"string","description":"The exported function to call. main by default."},
                "args":{"type":"array","description":"The values to pass, in order."},
                "timeout_seconds":timeout
            }),
            json!([]),
        ),
        tool(
            "ubi_test",
            "Run the tests",
            "Run the exported test_ functions of a project. Uses tests/main.ubi by default.",
            true,
            json!({
                "root":root,
                "file":{"type":"string","description":"A test file, relative to root. tests/main.ubi by default."},
                "function":{"type":"string","description":"Run only this test."},
                "timeout_seconds":timeout
            }),
            json!([]),
        ),
        tool(
            "ubi_api",
            "Look up functions and types",
            "Show real signatures from a project and its installed packages. Without a name it lists the project's own exports. With a name, such as button, Prop or readJson, it also searches the packages the file uses.",
            true,
            json!({
                "root":root,"file":file,"target":target,
                "name":{"type":"string","description":"Part of a function or type name."}
            }),
            json!([]),
        ),
        tool(
            "ubi_format",
            "Format files",
            "Rewrite the project's .ubi files, or one file, in the standard layout. With check_only it changes nothing and says whether they are formatted.",
            false,
            json!({"root":root,"file":file,"check_only":{"type":"boolean"}}),
            json!(["root"]),
        ),
        tool(
            "ubi_packages",
            "Find packages",
            "List the packages that `ubi add <name>` can install, by part of the name.",
            true,
            json!({"root":root,"query":{"type":"string","description":"Part of a package name."}}),
            json!([]),
        ),
    ]
}

/// Checks a call against the tool's own schema, so agents learn the right names.
fn arguments(tool: &Value, given: &Value) -> Result<Map<String, Value>, String> {
    let empty = Map::new();
    let given = match given {
        Value::Null => &empty,
        Value::Object(given) => given,
        _ => return Err("arguments must be an object".into()),
    };
    let known = tool["inputSchema"]["properties"]
        .as_object()
        .expect("every tool has properties");
    for (key, value) in given {
        let Some(schema) = known.get(key) else {
            let names: Vec<_> = known.keys().map(String::as_str).collect();
            return Err(format!(
                "Unknown argument `{key}`. This tool accepts: {}",
                names.join(", ")
            ));
        };
        let kind = schema["type"].as_str().unwrap_or_default();
        let fits = match kind {
            "string" => value.is_string(),
            "array" => value.is_array(),
            "boolean" => value.is_boolean(),
            _ => value
                .as_u64()
                .is_some_and(|seconds| (1..=600).contains(&seconds)),
        };
        if !fits {
            return Err(match kind {
                "integer" => format!("`{key}` must be a whole number from 1 to 600"),
                _ => format!("`{key}` must be of type {kind}"),
            });
        }
    }
    for key in tool["inputSchema"]["required"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let key = key.as_str().unwrap_or_default();
        if !given.contains_key(key) {
            return Err(format!("This tool needs `{key}`"));
        }
    }
    Ok(given.clone())
}

/// Splits Markdown at its headings, ignoring `#` lines inside code blocks.
fn sections(text: &str) -> Vec<&str> {
    let mut starts = vec![];
    let (mut offset, mut code) = (0, false);
    for line in text.split_inclusive('\n') {
        if line.starts_with("```") {
            code = !code;
        } else if !code && line.starts_with('#') {
            starts.push(offset);
        }
        offset += line.len();
    }
    starts.push(text.len());
    starts
        .windows(2)
        .map(|pair| text[pair[0]..pair[1]].trim_end())
        .collect()
}

fn docs(query: &str) -> String {
    const SHOWN: usize = 5;
    let guide = skill::body();
    let words: Vec<_> = query
        .split(|c: char| !(c.is_alphanumeric() || "_@/?.-".contains(c)))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        return guide.to_owned();
    }
    let sources = [
        ("Guide", guide),
        ("Language", skill::LANGUAGE),
        ("Apps", skill::APPS),
        ("Reference", include_str!("../docs/REFERENCE.md")),
    ];
    let all: Vec<_> = sources
        .iter()
        .flat_map(|(name, text)| sections(text).into_iter().map(move |part| (*name, part)))
        .map(|(name, part)| (name, part, count_words(part, &words)))
        .collect();
    // A word that appears almost everywhere, such as "a" or "ubi", says little.
    let weights: Vec<_> = (0..words.len())
        .map(|at| {
            let with = all.iter().filter(|(.., counts)| counts[at] > 0).count();
            100 - with * 95 / all.len()
        })
        .collect();
    let mut found = vec![];
    for (name, section, counts) in &all {
        let title = count_words(section.lines().next().unwrap_or_default(), &words);
        let score: usize = (0..words.len())
            .map(|at| weights[at] * (10 * counts[at].min(1) + counts[at].min(5) + 6 * title[at]))
            .sum();
        if score == 0 {
            continue;
        }
        // Short sections answer faster, and the guide's examples are all tested.
        let long = 100 + (section.len() / 40).min(60);
        let own = if *name == "Reference" { 2 } else { 3 };
        found.push((score * own * 100 / long, *name, *section));
    }
    if found.is_empty() {
        let mut text = format!("Nothing matches \"{query}\". The guide has these sections:\n");
        for (_, source) in &sources[..3] {
            for section in sections(source) {
                text.push_str(section.lines().next().unwrap_or_default());
                text.push('\n');
            }
        }
        return text;
    }
    found.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    let shown: Vec<_> = found
        .iter()
        .take(SHOWN)
        .map(|(_, name, section)| format!("[{name}]\n{section}"))
        .collect();
    clip(shown.join("\n\n"))
}

/// How often each wanted word starts a word in the text.
fn count_words(text: &str, wanted: &[String]) -> Vec<usize> {
    let lower = text.to_lowercase();
    let starts = |at: usize| {
        !lower[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
    };
    wanted
        .iter()
        .map(|word| {
            let short = word.len() < 4;
            lower
                .match_indices(word.as_str())
                .filter(|(at, _)| {
                    let next = lower[at + word.len()..].chars().next();
                    starts(*at) && !(short && next.is_some_and(char::is_alphanumeric))
                })
                .count()
        })
        .collect()
}

/// Cuts `ubi doc` output down to one name, or to the project's own files.
fn api(text: &str, name: Option<&str>) -> String {
    let name = name.map(str::to_lowercase);
    let mut shown = String::new();
    let mut others = vec![];
    let (mut module, mut printed) = ("", false);
    for section in sections(text) {
        let title = section.lines().next().unwrap_or_default();
        if let Some(path) = title.strip_prefix("## ") {
            module = path.trim_matches('`');
            printed = false;
            if name.is_none() && module.contains("ubi_modules/") {
                others.push(module);
            }
            continue;
        }
        let Some(signature) = title.strip_prefix("### ") else {
            continue;
        };
        let wanted = match &name {
            Some(name) => declared(signature).to_lowercase().contains(name),
            None => !module.contains("ubi_modules/"),
        };
        if !wanted {
            continue;
        }
        if !printed {
            shown.push_str(&format!("\n## {module}\n"));
            printed = true;
        }
        shown.push_str(&plain(section.trim_start_matches("### ")));
        shown.push('\n');
    }
    if shown.is_empty() {
        shown = match name {
            Some(name) => format!("Nothing exported matches \"{name}\"."),
            None => "This file exports nothing.".into(),
        };
    }
    if !others.is_empty() {
        shown.push_str(&format!(
            "\n{} package modules are also available. Pass name to search them.",
            others.len()
        ));
    }
    shown.trim().to_owned()
}

/// `button` in `` `fn button<M>(key: string)` ``.
fn declared(signature: &str) -> &str {
    let after = signature
        .trim_start_matches('`')
        .trim_start_matches("async ")
        .split_once(' ')
        .map_or("", |(_, rest)| rest);
    let end = after
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(after.len());
    &after[..end]
}

/// Drops the module path in front of each type, as in `core.ubi::View`.
fn plain(text: &str) -> String {
    let mut parts = text.split(".ubi::").peekable();
    let mut shown = String::new();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            shown.push_str(part);
            break;
        }
        let path = part
            .rfind(|c: char| !(c.is_alphanumeric() || "/@._-".contains(c)))
            .map_or(0, |at| {
                at + part[at..].chars().next().map_or(1, char::len_utf8)
            });
        shown.push_str(&part[..path]);
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_are_dropped_and_the_next_one_still_works() {
        let mut input = vec![b'a'; MAX_MESSAGE + 1];
        input.extend(b"\n{}\nlast");
        let mut input = io::BufReader::new(&input[..]);
        assert_eq!(read_message(&mut input).unwrap(), Some(Err(())));
        assert_eq!(read_message(&mut input).unwrap(), Some(Ok(b"{}".to_vec())));
        assert_eq!(
            read_message(&mut input).unwrap(),
            Some(Ok(b"last".to_vec()))
        );
        assert_eq!(read_message(&mut input).unwrap(), None);
    }

    #[test]
    fn docs_find_the_section_that_answers_the_question() {
        for (query, expected) in [
            ("match enum", "match ("),
            ("save data desktop", "readJson"),
            ("for loop", "for "),
            ("console output", "consoleLog"),
            ("ubi package", "ubi package"),
            ("string interpolation", "f-string"),
            ("index of list item", "0..length"),
            ("write a test", "test_"),
        ] {
            let first = docs(query);
            let first = first.split("\n\n[").next().unwrap();
            assert!(first.contains(expected), "{query}: {first}");
        }
        assert!(docs("").contains("ubi check"));
        assert!(docs("qzxv").contains("Nothing matches"));
    }

    #[test]
    fn signatures_lose_their_module_paths() {
        let text = "# Ubi API\n\n## `src/a.ubi`\n\n### `fn view(m: int) -> ubi_modules/@ubi/ui/core.ubi::View<src/a.ubi::Message>`\n\n## `ubi_modules/@ubi/ui/b.ubi`\n\n### `fn button<M>(key: string) -> int`\n";
        assert_eq!(
            api(text, None),
            "## src/a.ubi\n`fn view(m: int) -> View<Message>`\n\n1 package modules are also available. Pass name to search them."
        );
        assert_eq!(
            api(text, Some("BUTT")),
            "## ubi_modules/@ubi/ui/b.ubi\n`fn button<M>(key: string) -> int`"
        );
        assert!(api(text, Some("key")).starts_with("Nothing exported"));
        for (signature, name) in [
            ("`async fn getJson<T>(url: string) -> T`", "getJson"),
            ("`record Page<T> { items: List<T> }`", "Page"),
            ("`type Percent = int where value <= 100`", "Percent"),
        ] {
            assert_eq!(declared(signature), name);
        }
    }
}
