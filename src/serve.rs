use crate::terminal::{report_done, report_failed, report_notice};
use crate::{Compiler, DeclarationSummary, Runtime};
use axum::{
    body::{Body, HttpBody},
    http::{header, Request, StatusCode},
    response::{IntoResponse, Response},
    Router,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
#[path = "native_store.rs"]
mod store;

#[derive(serde::Deserialize)]
struct Route {
    method: String,
    path: String,
    handler: String,
    #[serde(skip)]
    storage: bool,
    #[serde(skip)]
    inputs: Vec<(String, String)>,
}

impl Route {
    fn capture<'a>(&'a self, path: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
        let mut params = Vec::new();
        if self.path.is_empty() {
            return Some(params);
        }
        let mut actual = path.split('/');
        for key in self.path.split('/') {
            let value = actual.next()?;
            if let Some(name) = key.strip_prefix(':') {
                if value.is_empty() {
                    return None;
                }
                params.push((name, value));
            } else if key != value {
                return None;
            }
        }
        actual.next().is_none().then_some(params)
    }
}

/// Names the host type for handlers that take no storage.
type NoStorage = fn(&str, &[String]) -> Result<String, ()>;

/// The transaction could not start or finish, so nothing was saved.
const BUSY: &str = "Storage transaction failed";

/// An empty store that lives as long as the returned host. `ubi test` uses it.
pub fn memory_storage() -> Result<crate::StorageHost, String> {
    let db = store::Store::open(Path::new(":memory:"), "api").map_err(|e| e.to_string())?;
    Ok(Box::new(move |op, args| Ok(db.call(op, args))))
}

struct Api {
    draining: tokio::sync::watch::Sender<bool>,
    origins: Vec<String>,
    max_body: usize,
    before: Vec<String>,
    after: Vec<String>,
    routes: Vec<Route>,
    params: bool,
    runtime: Runtime,
    entry: String,
    storage: Option<Arc<Mutex<store::Store>>>,
    /// Held for one handler's whole transaction on the shared connection.
    transaction: Arc<Mutex<()>>,
    port: u16,
}

impl Api {
    /// Run one handler. Its storage writes are kept only if it completes.
    fn invoke(&self, route: usize, args: &[Value]) -> Result<Value, crate::CliInvocationError> {
        let route = &self.routes[route];
        let Some(db) = self.storage.as_ref().filter(|_| route.storage) else {
            let storage: Option<NoStorage> = None;
            return self
                .runtime
                .invoke_cli(&self.entry, &route.handler, args, storage);
        };
        let fault = |_| crate::CliInvocationError::Fault(BUSY.into());
        // The guarded value is (), so a panicking handler leaves nothing invalid.
        let _turn = self
            .transaction
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let transaction = Transaction::begin(db).map_err(fault)?;
        let store = db.clone();
        let value = self.runtime.invoke_cli(
            &self.entry,
            &route.handler,
            args,
            Some(move |op: &str, args: &[String]| Ok(lock(&store).call(op, args))),
        )?;
        transaction.commit().map_err(fault)?;
        Ok(value)
    }

    fn after(&self, mut value: Value) -> Result<Value, crate::RuntimeError> {
        for hook in self.after.iter().rev() {
            value = self.runtime.invoke(&self.entry, hook, &[value])?;
        }
        Ok(value)
    }

    fn finish(&self, value: Value) -> Response {
        match self.after(value) {
            Ok(value) => respond(value),
            Err(_) => fail(StatusCode::INTERNAL_SERVER_ERROR, "Middleware failed"),
        }
    }

    /// The first middleware reply, if any, replaces the handler.
    fn before(&self, request: &[Value]) -> Option<Response> {
        for hook in &self.before {
            match self.runtime.invoke(&self.entry, hook, request) {
                Ok(v) if v["tag"] == "None" => (),
                Ok(mut v) if v["tag"] == "Some" => return Some(self.finish(v["value"].take())),
                _ => return Some(fail(StatusCode::INTERNAL_SERVER_ERROR, "Middleware failed")),
            }
        }
        None
    }
}

fn lock(db: &Mutex<store::Store>) -> std::sync::MutexGuard<'_, store::Store> {
    db.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Rolls back when dropped without a commit, including during a panic.
struct Transaction<'a>(Option<&'a Mutex<store::Store>>);

impl<'a> Transaction<'a> {
    fn begin(db: &'a Mutex<store::Store>) -> Result<Self, rusqlite::Error> {
        lock(db).begin()?;
        Ok(Self(Some(db)))
    }
    fn commit(mut self) -> Result<(), rusqlite::Error> {
        self.0.take().map_or(Ok(()), |db| lock(db).finish(true))
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        if let Some(db) = self.0 {
            let _ = lock(db).finish(false);
        }
    }
}

struct Prepared {
    runtime: crate::Runtime,
    params: bool,
    before: Vec<String>,
    after: Vec<String>,
    routes: Vec<Route>,
}

/// Check the handler, routes and middleware without starting a server.
pub fn validate(compiler: &Compiler, entry: &str) -> Result<(), String> {
    prepare(compiler, entry, Limits::default().max_steps).map(|_| ())
}

/// Bounds on one request. A step is one expression, statement or call.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_body: usize,
    /// Applies to each handler, middleware and response transform call.
    pub max_steps: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_body: 1024 * 1024,
            max_steps: 100_000_000,
        }
    }
}

impl Limits {
    /// Parse the value of `--max-steps`.
    pub fn parse_steps(value: Option<&str>) -> Result<u64, &'static str> {
        value
            .and_then(|value| value.parse().ok())
            .filter(|steps| *steps > 0)
            .ok_or("--max-steps expects a positive whole number")
    }
}

/// How long a watcher waits after a check. Slow checks wait longer to save power.
pub fn watch_pause(check: Duration) -> Duration {
    (check * 9).clamp(Duration::from_millis(100), Duration::from_millis(350))
}

fn prepare(compiler: &Compiler, entry: &str, max_steps: u64) -> Result<Prepared, String> {
    let expected = "serve expects export fn handle(req: Request) -> Response from @ubi/server, optionally with a second store: Storage parameter and effects(storage)";
    let inspection = compiler.inspect().map_err(|_| "cannot inspect API")?;
    let runtime = compiler
        .runtime()
        .map_err(|_| "invalid API")?
        .with_step_limit(max_steps);
    let main = inspection
        .modules
        .iter()
        .find(|m| m.id == entry)
        .ok_or(expected)?;
    let params = inspection.modules.iter().any(|m| m.id=="ubi_modules/@ubi/server/lib.ubi" && m.exports.iter().any(|e| e.name=="Request" && matches!(&e.declaration,DeclarationSummary::Record{fields} if fields.iter().any(|f|f.name=="params"))));
    let declared = main.exports.iter().any(|e| e.name == "routes");
    let (mut before, mut after) = (Vec::new(), Vec::new());
    if main.exports.iter().any(|e| e.name == "middleware") {
        let names: Vec<String> = serde_json::from_value(
            runtime
                .invoke(entry, "middleware", &[])
                .map_err(|_| "expected pure middleware() -> List<string>")?,
        )
        .map_err(|_| "invalid middleware list")?;
        if names.len() > 32 {
            return Err("too many middleware functions".into());
        }
        for name in names {
            let error = format!("invalid middleware function {name}");
            let item = main
                .exports
                .iter()
                .find(|e| e.name == name && e.type_parameters.is_empty())
                .ok_or(error.clone())?;
            let DeclarationSummary::Function {
                parameters,
                return_type,
                effects,
                asynchronous: false,
            } = &item.declaration
            else {
                return Err(error);
            };
            if !effects.is_empty() || parameters.len() != 1 {
                return Err(error);
            }
            match (parameters[0].ty.as_str(), return_type.as_str()) {
                (
                    "ubi_modules/@ubi/server/lib.ubi::Request",
                    "Option<ubi_modules/@ubi/server/lib.ubi::Response>",
                ) => before.push(name),
                (
                    "ubi_modules/@ubi/server/lib.ubi::Response",
                    "ubi_modules/@ubi/server/lib.ubi::Response",
                ) => after.push(name),
                _ => return Err(error),
            }
        }
    }
    let mut routes: Vec<Route> = if declared {
        serde_json::from_value(
            runtime
                .invoke(entry, "routes", &[])
                .map_err(|_| "expected pure routes() -> List<Route>")?,
        )
        .map_err(|_| "invalid route table")?
    } else {
        vec![Route {
            method: String::new(),
            path: String::new(),
            handler: "handle".into(),
            storage: false,
            inputs: vec![],
        }]
    };
    if routes.is_empty() || routes.len() > 1024 {
        return Err("expected 1 to 1024 routes".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for r in &mut routes {
        if declared {
            let mut names = std::collections::BTreeSet::new();
            let shape = r
                .path
                .split('/')
                .map(|p| if p.starts_with(':') { ":" } else { p })
                .collect::<Vec<_>>()
                .join("/");
            if !r.path.starts_with('/')
                || !matches!(
                    r.method.as_str(),
                    "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "WS"
                )
                || r.path
                    .split('/')
                    .filter_map(|p| p.strip_prefix(':'))
                    .any(|p| p.is_empty() || !names.insert(p))
                || !seen.insert((r.method.clone(), shape))
            {
                return Err(format!(
                    "invalid or duplicate route {} {}",
                    r.method, r.path
                ));
            }
        }
        let handler = main
            .exports
            .iter()
            .find(|item| item.name == r.handler && item.type_parameters.is_empty())
            .ok_or_else(|| {
                if declared {
                    format!("missing route handler {}", r.handler)
                } else {
                    expected.into()
                }
            })?;
        let DeclarationSummary::Function {
            parameters,
            return_type,
            effects,
            ..
        } = &handler.declaration
        else {
            return Err(expected.into());
        };
        if return_type != "ubi_modules/@ubi/server/lib.ubi::Response"
            || parameters
                .first()
                .is_none_or(|p| p.ty != "ubi_modules/@ubi/server/lib.ubi::Request")
        {
            return Err(expected.into());
        }
        let extra = &parameters[1..];
        r.storage = match extra.last() {
            Some(store) if store.ty == "Storage" && effects == &["storage"] => true,
            _ if effects.is_empty() => false,
            _ => return Err(expected.into()),
        };
        for p in &extra[..extra.len() - usize::from(r.storage)] {
            if r.method == "WS" && p.name == "body" {
                return Err("WebSocket frames use req.body".into());
            }
            if p.name == "body" && p.ty == "Storage" {
                return Err("body must be JSON data".into());
            }
            if p.name != "body" && !matches!(scalar(&p.ty), "int" | "bool" | "string") {
                return Err(format!("unsupported HTTP parameter {}: {}", p.name, p.ty));
            }
            r.inputs.push((p.name.clone(), p.ty.clone()));
        }
    }
    Ok(Prepared {
        runtime,
        params,
        before,
        after,
        routes,
    })
}

pub fn start(
    compiler: &Compiler,
    entry: &str,
    port: u16,
    database: Option<PathBuf>,
    origins: Vec<String>,
    limits: Limits,
    shutdown_stdin: bool,
) -> Result<u8, String> {
    listen(
        compiler,
        entry,
        port,
        database,
        origins,
        limits,
        shutdown_stdin,
        None,
    )
}

/// Reload complete route tables for new requests, retaining the listener and database.
pub fn develop(
    compiler: &Compiler,
    entry: &str,
    port: u16,
    database: Option<PathBuf>,
    changes: impl FnMut() -> Option<Compiler> + Send + 'static,
) -> Result<u8, String> {
    listen(
        compiler,
        entry,
        port,
        database,
        vec![],
        Limits::default(),
        false,
        Some(Box::new(changes)),
    )
}

#[allow(clippy::too_many_arguments)]
fn listen(
    compiler: &Compiler,
    entry: &str,
    port: u16,
    database: Option<PathBuf>,
    origins: Vec<String>,
    limits: Limits,
    shutdown_stdin: bool,
    changes: Option<Box<dyn FnMut() -> Option<Compiler> + Send>>,
) -> Result<u8, String> {
    let Limits {
        max_body,
        max_steps,
    } = limits;
    if max_body > 4194304 {
        return Err("Body limit exceeds 4 MiB".into());
    }
    for origin in &origins {
        let uri = origin
            .parse::<axum::http::Uri>()
            .map_err(|_| "invalid origin")?;
        if !matches!(uri.scheme_str(), Some("https" | "http"))
            || uri.authority().is_none()
            || origin.contains(['*', '@'])
            || origin
                != &format!(
                    "{}://{}",
                    uri.scheme_str().unwrap(),
                    uri.authority().unwrap()
                )
        {
            return Err("Expected exact HTTP(S) origin without path".into());
        }
    }
    let Prepared {
        runtime,
        params,
        before,
        after,
        routes,
    } = prepare(compiler, entry, max_steps)?;
    let storage = routes.iter().any(|r| r.storage);
    if !storage && database.is_some() {
        return Err("--db requires a handle function with Storage".into());
    }

    let storage = if storage {
        let db = store::Store::open(database.as_deref().unwrap_or(Path::new(":memory:")), "api")
            .map_err(|e| e.to_string())?;
        Some(Arc::new(Mutex::new(db)))
    } else {
        None
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().max(4));
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        // Handlers run on these threads, so a slow one does not stall other requests.
        .max_blocking_threads(threads)
        .thread_stack_size(8 * 1024 * 1024)
        .build()
        .map_err(|e| e.to_string())?
        .block_on(async {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
                .await
                .map_err(|e| e.to_string())?;
            let port = listener.local_addr().map_err(|e| e.to_string())?.port();
            let draining = tokio::sync::watch::channel(false).0;
            let api = Arc::new(Api {
                draining: draining.clone(),
                origins,
                max_body,
                before,
                after,
                routes,
                params,
                runtime,
                entry: entry.to_owned(),
                storage,
                transaction: Arc::new(Mutex::new(())),
                port,
            });
            let watching = changes.is_some();
            let app = if let Some(mut changes) = changes {
                let (publish, current) = tokio::sync::watch::channel(api);
                std::thread::spawn(move || {
                    let mut pause = watch_pause(Duration::ZERO);
                    while !publish.is_closed() {
                        std::thread::sleep(pause);
                        let checked = std::time::Instant::now();
                        let update = changes();
                        pause = watch_pause(checked.elapsed());
                        let Some(compiler) = update else { continue };
                        let previous = publish.borrow().clone();
                        let next = match prepare(&compiler, &previous.entry, max_steps) {
                            Ok(next) => next,
                            Err(error) => {
                                report_failed(
                                    &format!("Reload rejected: {error}"),
                                    &format!("{error}\n  Keeping the previous version."),
                                );
                                continue;
                            }
                        };
                        if next.routes.iter().any(|r| r.storage) && previous.storage.is_none() {
                            report_notice(
                                "Restart dev to enable API storage",
                                "Restart dev to enable API storage",
                            );
                            continue;
                        }
                        publish.send_replace(Arc::new(Api {
                            runtime: next.runtime,
                            params: next.params,
                            routes: next.routes,
                            before: next.before,
                            after: next.after,
                            entry: previous.entry.clone(),
                            storage: previous.storage.clone(),
                            transaction: previous.transaction.clone(),
                            draining: previous.draining.clone(),
                            origins: previous.origins.clone(),
                            max_body,
                            port,
                        }));
                        report_done("Ubi server reloaded", "Reloaded");
                    }
                });
                Router::new().fallback(move |req| handle(current.borrow().clone(), req))
            } else {
                Router::new().fallback(move |req| handle(api.clone(), req))
            };
            let url = format!("http://127.0.0.1:{port}/");
            let style = crate::terminal::stdout();
            if style.pretty() {
                let hint = if watching {
                    "Save a file to reload. Press Ctrl+C to stop."
                } else {
                    "Press Ctrl+C to stop."
                };
                let rows = [("Local", url.as_str()), ("Entry", entry)];
                println!("{}", style.banner("API server", &rows, hint));
            } else {
                println!("Ubi listening on {url}");
            }
            axum::serve(listener, app)
                .with_graceful_shutdown({
                    let signal = draining.clone();
                    async move {
                        shutdown(shutdown_stdin).await;
                        signal.send_replace(true);
                    }
                })
                .await
                .map_err(|e| e.to_string())?;
            let _ = tokio::time::timeout(Duration::from_secs(2), draining.closed()).await;
            Ok(0)
        })
}

async fn shutdown(stdin: bool) {
    let (tx, rx) = tokio::sync::oneshot::channel();
    if stdin {
        std::thread::spawn(move || {
            let _ = std::io::stdin().read_line(&mut String::new());
            let _ = tx.send(());
        });
    }
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        } else {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _=tokio::signal::ctrl_c()=>(),
        _=terminate=>(),
        _=rx, if stdin=>(),
    }
}

fn scalar(ty: &str) -> &str {
    ty.strip_prefix("Option<")
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(ty)
}

fn bind(ty: &str, raw: Option<&str>) -> Option<Value> {
    let optional = ty != scalar(ty);
    let Some(raw) = raw else {
        return optional.then(|| json!({"tag":"None"}));
    };
    let value = match scalar(ty) {
        "int" => json!(raw.parse::<i32>().ok()?),
        "bool" => json!(raw.parse::<bool>().ok()?),
        "string" => json!(raw),
        _ => return None,
    };
    Some(if optional {
        json!({"tag":"Some","value":value})
    } else {
        value
    })
}

fn fail(code: StatusCode, message: &str) -> Response {
    (
        code,
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        json!({"error":message}).to_string(),
    )
        .into_response()
}

fn path(raw: &str) -> Option<String> {
    if !raw.starts_with('/') || raw.to_ascii_lowercase().contains("%2f") {
        return None;
    }
    for (i, c) in raw.bytes().enumerate() {
        if c == b'%'
            && !raw
                .as_bytes()
                .get(i + 1..i + 3)
                .is_some_and(|v| v.iter().all(u8::is_ascii_hexdigit))
        {
            return None;
        }
    }
    Some(
        percent_encoding::percent_decode_str(raw)
            .decode_utf8()
            .ok()?
            .into_owned(),
    )
}

async fn handle(api: Arc<Api>, req: Request<Body>) -> Response {
    let (parts, body) = req.into_parts();
    let headers = &parts.headers;
    let host = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let suffix = if api.port == 80 {
        String::new()
    } else {
        format!(":{}", api.port)
    };
    if headers.get_all(header::HOST).iter().count() != 1
        || (host != format!("localhost{suffix}") && host != format!("127.0.0.1{suffix}"))
        || headers.get_all(header::ORIGIN).iter().count() > 1
    {
        return fail(StatusCode::FORBIDDEN, "Forbidden");
    }
    let origin = headers.get(header::ORIGIN).cloned();
    if let Some(ref value) = origin {
        if value.as_bytes() != format!("http://{host}").as_bytes()
            && !api
                .origins
                .iter()
                .any(|allowed| allowed.as_bytes() == value.as_bytes())
        {
            return fail(StatusCode::FORBIDDEN, "Forbidden");
        }
    }
    let preflight = origin.is_some()
        && parts.method == "OPTIONS"
        && headers.contains_key(header::ACCESS_CONTROL_REQUEST_METHOD);
    let mut response = if preflight {
        let mut reply = StatusCode::NO_CONTENT.into_response();
        reply.headers_mut().insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            header::HeaderValue::from_static("GET, HEAD, POST, PUT, DELETE, PATCH, OPTIONS"),
        );
        reply.headers_mut().insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            header::HeaderValue::from_static("Content-Type, Authorization"),
        );
        reply
    } else {
        dispatch(api.clone(), parts, body).await
    };
    if !api.origins.is_empty() {
        response
            .headers_mut()
            .append(header::VARY, header::HeaderValue::from_static("Origin"));
        if let Some(origin) = origin {
            response
                .headers_mut()
                .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        }
    }
    response
}

/// How long a refused upload may keep sending before the connection closes.
const DISCARD: Duration = Duration::from_secs(2);

/// Reads a whole body, or `None` when it is larger than `max`. Closing while the
/// client still sends can reset the connection and lose the reply, so the rest
/// of a refused body is read and dropped for a short time.
async fn read_body(mut body: Body, max: usize) -> Result<Option<Vec<u8>>, axum::Error> {
    let mut bytes = Vec::new();
    while let Some(chunk) = next_chunk(&mut body).await {
        let chunk = chunk?;
        if chunk.len() > max - bytes.len() {
            drop(bytes);
            let rest = async { while let Some(Ok(_)) = next_chunk(&mut body).await {} };
            let _ = tokio::time::timeout(DISCARD, rest).await;
            return Ok(None);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Some(bytes))
}

async fn next_chunk(body: &mut Body) -> Option<Result<axum::body::Bytes, axum::Error>> {
    loop {
        let frame =
            std::future::poll_fn(|cx| std::pin::Pin::new(&mut *body).poll_frame(cx)).await?;
        match frame.map(|frame| frame.into_data()) {
            Ok(Ok(data)) => return Some(Ok(data)),
            // Trailers carry no body data.
            Ok(Err(_)) => {}
            Err(error) => return Some(Err(error)),
        }
    }
}

async fn dispatch(api: Arc<Api>, mut parts: axum::http::request::Parts, body: Body) -> Response {
    use axum::extract::{ws::Message, FromRequestParts, WebSocketUpgrade};
    let headers = &parts.headers;
    let Some(path) = path(parts.uri.path()).filter(|_| parts.uri.authority().is_none()) else {
        return fail(StatusCode::BAD_REQUEST, "Invalid path");
    };
    let bytes =
        match tokio::time::timeout(Duration::from_secs(30), read_body(body, api.max_body)).await {
            Ok(Ok(Some(bytes))) => bytes,
            Ok(Ok(None)) => return fail(StatusCode::PAYLOAD_TOO_LARGE, "Body too large"),
            Ok(Err(_)) => return fail(StatusCode::BAD_REQUEST, "Incomplete request body"),
            Err(_) => return fail(StatusCode::REQUEST_TIMEOUT, "Request timed out"),
        };
    let Ok(body) = std::str::from_utf8(&bytes) else {
        return fail(StatusCode::BAD_REQUEST, "Invalid request body");
    };
    let query: BTreeMap<_, _> =
        form_urlencoded::parse(parts.uri.query().unwrap_or("").as_bytes()).collect();
    let fields: Vec<_> = headers
        .keys()
        .map(|k| (k.as_str(), headers.get(k).unwrap().to_str().unwrap_or("")))
        .collect();
    let mut allowed = std::collections::BTreeSet::new();
    let upgrading = parts.method == "GET"
        && headers
            .get(header::UPGRADE)
            .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"websocket"));
    let Some((route, captures)) = api.routes.iter().enumerate().find_map(|(index, r)| {
        let captures = r.capture(&path)?;
        // A WebSocket upgrade is a GET request.
        allowed.insert(if r.method == "WS" { "GET" } else { &r.method });
        (if upgrading {
            r.method == "WS"
        } else {
            r.method != "WS" && (r.method.is_empty() || r.method == parts.method.as_str())
        })
        .then_some((index, captures))
    }) else {
        if allowed.is_empty() {
            return fail(StatusCode::NOT_FOUND, "Not found");
        }
        let allowed = allowed.into_iter().collect::<Vec<_>>().join(", ");
        let mut reply = fail(StatusCode::METHOD_NOT_ALLOWED, "Method not allowed");
        if let Ok(value) = allowed.parse() {
            reply.headers_mut().insert(header::ALLOW, value);
        }
        return reply;
    };
    let inputs = &api.routes[route].inputs;
    let mut args = vec![Value::Null];
    for (name, ty) in inputs {
        if name == "body" {
            let mime = headers
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if mime != "application/json"
                && !(mime.starts_with("application/") && mime.ends_with("+json"))
            {
                return fail(
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    "Expected application/json",
                );
            }
            let Ok(value) = serde_json::from_str::<Value>(body) else {
                return fail(StatusCode::BAD_REQUEST, "Malformed JSON");
            };
            args.push(value);
            continue;
        }
        let raw = captures
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| *v)
            .or_else(|| query.get(name.as_str()).map(|v| v.as_ref()));
        let Some(value) = bind(ty, raw) else {
            return (StatusCode::BAD_REQUEST,[(header::CONTENT_TYPE,"application/json"),(header::X_CONTENT_TYPE_OPTIONS,"nosniff")],json!({"error":"parameter","issues":[{"field":name,"message":format!("Expected {ty}")}]}).to_string()).into_response();
        };
        args.push(value);
    }
    let mut request = json!({"method":parts.method.as_str(),"path":path,"body":body,"headers":fields,"query":query.into_iter().collect::<Vec<_>>()});
    if api.params {
        request["params"] = json!(captures);
    }
    args[0] = request;
    if upgrading {
        args[0]["method"] = json!("WS");
    }
    let has_body = inputs.iter().any(|(name, _)| name == "body");
    let service = api.clone();
    if !upgrading {
        return blocking(move || {
            if let Some(reply) = service.before(&args[..1]) {
                return reply;
            }
            match service.invoke(route, &args) {
                Ok(value) => service.finish(value),
                Err(crate::CliInvocationError::Invalid(_)) if has_body => {
                    fail(StatusCode::BAD_REQUEST, "Invalid JSON shape")
                }
                Err(crate::CliInvocationError::Fault(reason)) if reason == BUSY => {
                    let mut reply = fail(StatusCode::SERVICE_UNAVAILABLE, "Storage is busy");
                    reply
                        .headers_mut()
                        .insert(header::RETRY_AFTER, header::HeaderValue::from_static("1"));
                    reply
                }
                Err(_) => fail(StatusCode::INTERNAL_SERVER_ERROR, "Handler failed"),
            }
        })
        .await
        .unwrap_or_else(|| fail(StatusCode::INTERNAL_SERVER_ERROR, "Handler failed"));
    }
    let hooks = api.clone();
    let checked = blocking(move || match hooks.before(&args[..1]) {
        Some(reply) => Err(reply),
        None => Ok(args),
    })
    .await;
    let mut args = match checked {
        Some(Ok(args)) => args,
        Some(Err(reply)) => return reply,
        None => return fail(StatusCode::INTERNAL_SERVER_ERROR, "Middleware failed"),
    };
    let Ok(ws) = WebSocketUpgrade::from_request_parts(&mut parts, &()).await else {
        return fail(StatusCode::BAD_REQUEST, "Invalid WebSocket upgrade");
    };
    let mut stop = api.draining.subscribe();
    if *stop.borrow() {
        return fail(StatusCode::SERVICE_UNAVAILABLE, "Shutting down");
    }
    ws
            .max_message_size(api.max_body)
            .max_frame_size(api.max_body)
            .on_upgrade(move |mut socket| async move {
                loop {
                    let frame=tokio::select! {
                        _=stop.changed()=>{
                            let _=socket.send(Message::Close(Some(axum::extract::ws::CloseFrame{code:1001,reason:"Server shutdown".into()}))).await;
                            break;
                        },
                        frame=tokio::time::timeout(Duration::from_secs(60),socket.recv())=>{
                            let Ok(Some(Ok(frame)))=frame else {break};
                            frame
                        }
                    };
                    let text = match frame {
                        Message::Text(text) => text,
                        Message::Ping(_) | Message::Pong(_) => continue,
                        _ => break,
                    };
                    args[0]["body"] = Value::String(text.to_string());
                    let worker = service.clone();
                    let Some((request, Some(mut result))) = blocking(move || {
                        let reply = worker.invoke(route, &args).ok();
                        (args, reply.and_then(|value| worker.after(value).ok()))
                    })
                    .await
                    else {
                        break;
                    };
                    args = request;
                    let Value::String(reply) = result["body"].take() else {
                        break;
                    };
                    if !matches!(
                        tokio::time::timeout(
                            Duration::from_secs(10),
                            socket.send(Message::Text(reply.into()))
                        )
                        .await,
                        Ok(Ok(()))
                    ) {
                        break;
                    }
                }
            })
}

/// Run synchronous Ubi code off the network thread. None means it panicked.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

fn respond(mut value: Value) -> Response {
    let invalid = || fail(StatusCode::INTERNAL_SERVER_ERROR, "Invalid response");
    let Some(code) = value["status"].as_u64().filter(|v| (200..600).contains(v)) else {
        return invalid();
    };
    let mime = match value["contentType"].as_str() {
        Some("text/plain") => "text/plain; charset=utf-8",
        Some("application/json") => "application/json; charset=utf-8",
        _ => return invalid(),
    };
    let Value::String(mut body) = value["body"].take() else {
        return invalid();
    };
    if matches!(code, 204 | 205 | 304) {
        body.clear();
    }
    let mut response = (
        StatusCode::from_u16(code as u16).unwrap(),
        [
            (header::CONTENT_TYPE, mime),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        body,
    )
        .into_response();
    if let Some(headers) = value["headers"].as_array() {
        let mut size = 0;
        for field in headers {
            let (Some(key), Some(val)) = (field["name"].as_str(), field["value"].as_str()) else {
                return invalid();
            };
            size += key.len() + val.len() + 4;
            let Ok(name) = header::HeaderName::from_bytes(key.as_bytes()) else {
                return invalid();
            };
            let Ok(value) = header::HeaderValue::from_str(val) else {
                return invalid();
            };
            if size > 16384
                || matches!(
                    name.as_str(),
                    "content-length"
                        | "content-type"
                        | "transfer-encoding"
                        | "connection"
                        | "upgrade"
                        | "trailer"
                        | "x-content-type-options"
                )
                || name.as_str().starts_with("access-control-")
            {
                return invalid();
            }
            response.headers_mut().append(name, value);
        }
    }
    response
}
