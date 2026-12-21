use super::{deps, load_compiler};
use serde_json::json;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};
use ubi_lang::ui::NativeApplication;
use ubi_ui_platform::{Application, Event};

fn click(app: &mut NativeApplication, key: &str, message: &str) {
    app.dispatch(&Event {
        key: key.into(),
        value: json!({"tag":"Activate","values":[{"tag":message,"values":[]}]}),
    })
    .unwrap();
}

fn settle(app: &mut NativeApplication) {
    let start = Instant::now();
    while app.pending() {
        assert!(start.elapsed() < Duration::from_secs(6));
        app.poll().unwrap();
        std::thread::sleep(Duration::from_millis(3));
    }
}

#[test]
fn native_tasks_fetch_cache_restore_and_clear() {
    let root = std::env::temp_dir().join(format!("ubi-ui-services-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let db = root.join("cache.sqlite");
    fs::write(
        root.join("ubi.lock.json"),
        include_bytes!("../examples/native-data/ubi.lock.json"),
    )
    .unwrap();
    deps::run(&root, "install", &[], &mut Vec::new()).unwrap();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let denied = server.try_clone().unwrap();
    let origin = format!("http://{}", server.local_addr().unwrap());
    let source =
        include_str!("../examples/native-data/main.ubi").replace("http://127.0.0.1:3000", &origin);
    fs::write(root.join("main.ubi"), &source).unwrap();
    let compiler = load_compiler(&root, "main.ubi").unwrap();
    let open = |path, origins: &[String]| {
        NativeApplication::with_services(
            compiler.runtime().unwrap(),
            "main.ubi".into(),
            None,
            path,
            origins,
        )
    };
    let allowed = std::slice::from_ref(&origin);
    assert!(open(None, allowed).is_err());
    assert!(open(Some(&db), &[]).is_err());
    for invalid in [
        "https://user:pass@example.org",
        "https://example.org/path",
        "file:///",
    ] {
        assert!(open(Some(&db), &[invalid.into()]).is_err());
    }
    assert!(!db.exists());
    let mut app = open(Some(&db), allowed).unwrap();
    assert!(app
        .dispatch(&Event {
            key: "clear".into(),
            value: json!({"tag":"Activate","values":[{"tag":"Refresh","values":[]}]}),
        })
        .is_err());
    assert!(!app.pending());
    let (release, wait) = std::sync::mpsc::channel();
    let api = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut lines = BufReader::new(&stream).lines();
        assert_eq!(lines.next().unwrap().unwrap(), "GET /tasks/42 HTTP/1.1");
        while !lines.next().unwrap().unwrap().is_empty() {}
        wait.recv_timeout(Duration::from_secs(5)).unwrap();
        let body = r#"{"title":"Ship λ","done":false}"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
    });
    click(&mut app, "refresh", "Refresh");
    assert!(app.pending());
    assert_eq!(app.view().nodes["title"].content, "No saved task");
    release.send(()).unwrap();
    settle(&mut app);
    assert_eq!(app.view().nodes["title"].content, "Ship λ");
    assert_eq!(app.model()["status"], "Updated and saved");
    api.join().unwrap();
    click(&mut app, "refresh", "Refresh");
    let (held, _) = denied.accept().unwrap();
    app.cancel_requests();
    settle(&mut app);
    assert_eq!(app.model()["status"], "Refresh failed");
    drop(held);
    let mut timed = NativeApplication::with_timeout(
        compiler.runtime().unwrap(),
        "main.ubi".into(),
        None,
        Some(&db),
        allowed,
        Duration::from_millis(200),
    )
    .unwrap();
    click(&mut timed, "refresh", "Refresh");
    settle(&mut timed);
    assert_eq!(timed.model()["status"], "Refresh failed");
    denied.set_nonblocking(true).unwrap();
    drop(denied.accept().unwrap());
    drop(timed);
    drop(app);

    let mut restored = open(Some(&db), &["https://example.invalid".into()]).unwrap();
    assert_eq!(restored.model()["title"], "Ship λ");
    click(&mut restored, "refresh", "Refresh");
    settle(&mut restored);
    assert_eq!(restored.model()["status"], "Refresh failed");
    assert_eq!(restored.model()["title"], "Ship λ");
    click(&mut restored, "refresh", "Refresh");
    click(&mut restored, "clear", "Clear");
    settle(&mut restored);
    assert_eq!(restored.model()["status"], "Cache cleared");
    denied.set_nonblocking(true).unwrap();
    assert_eq!(
        denied.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    drop(restored);
    let empty = open(Some(&db), allowed).unwrap();
    assert_eq!(empty.model()["title"], "No saved task");
    drop(empty);
    let startup = format!(
        "{source}\n{}",
        r#"
export async fn onStart(model: Model, store: Storage) -> Model effects(storage) {
    match (await storageSetAsync(store, "started", "yes")) {
        Result.Ok(_) => Model { title: model.title, status: "Ready" },
        Result.Err(_) => model
    }
}"#
    );
    fs::write(root.join("main.ubi"), startup).unwrap();
    let runtime = load_compiler(&root, "main.ubi").unwrap().runtime().unwrap();
    let mut starting =
        NativeApplication::with_services(runtime, "main.ubi".into(), None, Some(&db), allowed)
            .unwrap();
    assert_eq!(starting.model()["status"], "Press Refresh");
    assert!(starting.pending());
    settle(&mut starting);
    assert_eq!(starting.view().nodes["status"].content, "Ready");
    drop(starting);
    let pair = format!(
        "{source}\n{}",
        r#"
export async fn onStart(model: Model, client: Http) -> Model effects(http) {
    let results = await (httpGet(client, "BASE/a"), httpGet(client, "BASE/b"));
    match (results) {
        (Result.Ok(a), Result.Ok(b)) => Model { title: a + b, status: "Done" },
        _ => model
    }
}"#
        .replace("BASE", &origin)
    );
    fs::write(root.join("main.ubi"), pair).unwrap();
    let runtime = load_compiler(&root, "main.ubi").unwrap().runtime().unwrap();
    let mut both =
        NativeApplication::with_services(runtime, "main.ubi".into(), None, Some(&db), allowed)
            .unwrap();
    // Neither response is released until both connections arrive.
    let mut connections = Vec::new();
    let start = Instant::now();
    while connections.len() < 2 {
        if let Ok((stream, _)) = denied.accept() {
            connections.push(stream);
        }
        assert!(start.elapsed() < Duration::from_secs(4));
        std::thread::sleep(Duration::from_millis(5));
    }
    for mut stream in connections.into_iter().rev() {
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut lines = BufReader::new(&stream).lines();
        let path = lines.next().unwrap().unwrap();
        while !lines.next().unwrap().unwrap().is_empty() {}
        let body = if path.starts_with("GET /a ") {
            "a"
        } else {
            "b"
        };
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: 1\r\nConnection: close\r\n\r\n{body}"
        )
        .unwrap();
    }
    settle(&mut both);
    assert_eq!(both.model()["title"], "ab");
    drop(both);
    let background = source.replace("async fn update(", "async fn background(")
        + r#"
export fn update(model: Model, event: Event<Message>) -> Model {
    Model { title: model.title + "!", status: "Loading" }
}
export fn onComplete(model: Model, reply: Model) -> Model {
    Model { title: model.title, status: reply.status }
}"#;
    fs::write(root.join("main.ubi"), background).unwrap();
    let runtime = load_compiler(&root, "main.ubi").unwrap().runtime().unwrap();
    let mut live =
        NativeApplication::with_services(runtime, "main.ubi".into(), None, Some(&db), allowed)
            .unwrap();
    click(&mut live, "clear", "Clear");
    click(&mut live, "clear", "Clear");
    assert_eq!(live.model()["status"], "Loading");
    settle(&mut live);
    assert_eq!(live.model()["title"], "No saved task!!");
    assert_eq!(live.model()["status"], "Cache cleared");
    drop(live);
    fs::write(root.join("saved.json"), r#"{"title":"Local","done":true}"#).unwrap();
    let mut grants = std::collections::BTreeMap::new();
    super::cli_files::insert_grant(&mut grants, "task", "saved.json", false).unwrap();
    let files = super::cli_files::adapter(&root, grants).unwrap();
    let mut mapped = NativeApplication::with_io(
        compiler.runtime().unwrap(),
        "main.ubi".into(),
        None,
        None,
        allowed,
        Duration::from_secs(2),
        Some(Box::new(files)),
    )
    .unwrap();
    assert_eq!(mapped.model()["title"], "Local");
    click(&mut mapped, "clear", "Clear");
    settle(&mut mapped);
    assert_eq!(mapped.model()["status"], "Clear failed");
    assert!(root.join("saved.json").is_file());
    drop(mapped);
    let _ = fs::remove_dir_all(root);
}
