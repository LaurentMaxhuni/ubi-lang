use crate::{Compiler, DeclarationSummary, Runtime};
use axum::{
    body::{to_bytes, Body},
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

struct Api {
    runtime: Runtime,
    entry: String,
    storage: Option<Arc<Mutex<store::Store>>>,
    port: u16,
}

pub fn start(
    compiler: &Compiler,
    entry: &str,
    port: u16,
    database: Option<PathBuf>,
) -> Result<u8, String> {
    let expected = "serve expects export fn handle(req: Request) -> Response from @ubi/server, optionally with a second store: Storage parameter and effects(storage)";
    let inspection = compiler.inspect().map_err(|_| "cannot inspect API")?;
    let handler = inspection
        .modules
        .iter()
        .find(|module| module.id == entry)
        .and_then(|module| module.exports.iter().find(|item| item.name == "handle"))
        .filter(|item| item.type_parameters.is_empty())
        .ok_or(expected)?;
    let DeclarationSummary::Function {
        parameters,
        return_type,
        effects,
        ..
    } = &handler.declaration
    else {
        return Err(expected.into());
    };
    let storage = match parameters.as_slice() {
        [req] if req.ty == "ubi_modules/@ubi/server/lib.ubi::Request" && effects.is_empty() => {
            false
        }
        [req, store]
            if req.ty == "ubi_modules/@ubi/server/lib.ubi::Request"
                && store.ty == "Storage"
                && effects == &["storage"] =>
        {
            true
        }
        _ => return Err(expected.into()),
    };
    if return_type != "ubi_modules/@ubi/server/lib.ubi::Response" {
        return Err(expected.into());
    }
    if !storage && database.is_some() {
        return Err("--db requires a handle function with Storage".into());
    }

    let runtime = compiler.runtime().map_err(|_| "invalid API")?;
    let storage = if storage {
        let db = store::Store::open(database.as_deref().unwrap_or(Path::new(":memory:")), "api")
            .map_err(|e| e.to_string())?;
        Some(Arc::new(Mutex::new(db)))
    } else {
        None
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(async {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
                .await
                .map_err(|e| e.to_string())?;
            let port = listener.local_addr().map_err(|e| e.to_string())?.port();
            let api = Arc::new(Api {
                runtime,
                entry: entry.to_owned(),
                storage,
                port,
            });
            let app = Router::new().fallback(move |req| handle(api.clone(), req));
            println!("Ubi listening on http://127.0.0.1:{port}/");
            axum::serve(listener, app)
                .await
                .map_err(|e| e.to_string())?;
            Ok(0)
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
        || headers
            .get_all(header::ORIGIN)
            .iter()
            .any(|v| v.as_bytes() != format!("http://{host}").as_bytes())
    {
        return fail(StatusCode::FORBIDDEN, "Forbidden");
    }
    let Some(path) = path(parts.uri.path()).filter(|_| parts.uri.authority().is_none()) else {
        return fail(StatusCode::BAD_REQUEST, "Invalid path");
    };
    let bytes =
        match tokio::time::timeout(Duration::from_secs(30), to_bytes(body, 1024 * 1024)).await {
            Ok(Ok(bytes)) => bytes,
            Ok(Err(_)) => return fail(StatusCode::PAYLOAD_TOO_LARGE, "Body too large"),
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
    let request = json!({"method":parts.method.as_str(),"path":path,"body":body,"headers":fields,"query":query.into_iter().collect::<Vec<_>>()});
    let storage = api
        .storage
        .clone()
        .map(|db| move |op: &str, args: &[String]| Ok(db.lock().map_err(|_| ())?.call(op, args)));
    match api
        .runtime
        .invoke_cli(&api.entry, "handle", &[request], storage)
    {
        Ok(value) => respond(value),
        Err(_) => fail(StatusCode::INTERNAL_SERVER_ERROR, "Handler failed"),
    }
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
    (
        StatusCode::from_u16(code as u16).unwrap(),
        [
            (header::CONTENT_TYPE, mime),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        body,
    )
        .into_response()
}
