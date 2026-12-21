use super::{deps, load_compiler};
use serde_json::json;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};
use ubi_lang::ui::NativeApplication;
use ubi_ui_platform::{Application, Event};

fn accept(listener: &TcpListener) -> std::net::TcpStream {
    listener.set_nonblocking(true).unwrap();
    let start = Instant::now();
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                return stream;
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    && start.elapsed() < Duration::from_secs(5) =>
            {
                std::thread::sleep(Duration::from_millis(2))
            }
            Err(e) => panic!("expected HTTP connection: {e}"),
        }
    }
}

fn click(app: &mut NativeApplication, key: &str, message: &str) {
    app.dispatch(&Event {
        key: key.into(),
        value: json!({"tag":"Activate","values":[{"tag":message,"values":[]}]}),
    })
    .unwrap();
}

// Compare full refreshes against a direct Rust fetch, typed decode and durable
// write. No artificial delay, frame sleeps or subprocess startup in the sample.
#[test]
#[ignore = "manual release benchmark"]
fn native_refresh_benchmark() {
    #[derive(serde::Serialize, serde::Deserialize)]
    struct Task {
        title: String,
        done: bool,
    }
    let dir = std::env::temp_dir().join(format!("ubi-refresh-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    fs::copy(
        "examples/native-data/ubi.lock.json",
        dir.join("ubi.lock.json"),
    )
    .unwrap();
    deps::run(&dir, "install", &[], &mut Vec::new()).unwrap();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", server.local_addr().unwrap());
    let url = format!("{origin}/tasks/42");
    fs::write(
        dir.join("main.ubi"),
        include_str!("../examples/native-data/main.ubi").replace("http://127.0.0.1:3000", &origin),
    )
    .unwrap();
    let runtime = load_compiler(&dir, "main.ubi").unwrap().runtime().unwrap();
    let db = dir.join("cache.sqlite");
    let session = ubi_lang::ui::NativeSession::new(
        load_compiler(&dir, "main.ubi").unwrap().runtime().unwrap(),
        Some(&db),
        std::slice::from_ref(&origin),
    )
    .unwrap();
    let mut args = [
        session.invoke("main.ubi", "init", &[]).unwrap(),
        json!({"tag":"Activate","values":[{"tag":"Refresh","values":[]}]}),
    ];
    let mut app =
        NativeApplication::with_services(runtime, "main.ubi".into(), None, Some(&db), &[origin])
            .unwrap();
    let rust = rusqlite::Connection::open(&db).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();
    fn fetch(
        rt: &tokio::runtime::Runtime,
        client: &reqwest::Client,
        rust: &rusqlite::Connection,
        url: &str,
    ) -> Task {
        let task: Task = rt.block_on(async {
            let reply = client
                .get(url)
                .header("accept", "application/json")
                .send()
                .await
                .unwrap()
                .error_for_status()
                .unwrap();
            serde_json::from_slice(&reply.bytes().await.unwrap()).unwrap()
        });
        rust.prepare_cached("INSERT INTO ubi_storage(scope,key,value) VALUES ('ui',?,?) ON CONFLICT(scope,key) DO UPDATE SET value=excluded.value").unwrap()
                        .execute(rusqlite::params![b"task",serde_json::to_vec(&task).unwrap()]).unwrap();
        task
    }
    // Compare the UI against the same event and view reconciliation in Rust.
    // Precompute the fixed layout. Only the title and status vary.
    let template = session.invoke("main.ubi", "view", &args[..1]).unwrap();
    let (send, jobs) = std::sync::mpsc::channel::<()>();
    let (done, output) = std::sync::mpsc::channel();
    let db2 = rusqlite::Connection::open(&db).unwrap();
    let client2 = client.clone();
    let url2 = url.clone();
    let worker = std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        for () in jobs {
            done.send(fetch(&rt, &client2, &db2, &url2)).unwrap();
        }
    });
    let mut rust_ui = NativeApplication::from_exports(
        move |name, values| {
            Ok(match name {
                "init" => json!({"title":"No saved task","status":"Press Refresh"}),
                "update" => {
                    send.send(()).unwrap();
                    let task = output.recv().unwrap();
                    json!({"title":task.title,"status":"Updated and saved"})
                }
                "view" => {
                    let mut tree = template.clone();
                    for node in tree["nodes"].as_array_mut().unwrap() {
                        let key = node["key"].as_str().unwrap();
                        if matches!(key, "title" | "status") {
                            let value = values[0][key].clone();
                            node["props"][0]["values"][0] = value;
                        }
                    }
                    tree
                }
                _ => unreachable!(),
            })
        },
        None,
    )
    .unwrap();
    let api = std::thread::spawn(move || {
        for i in 0..640 {
            let (mut stream, _) = server.accept().unwrap();
            let mut lines = BufReader::new(&stream).lines();
            while !lines.next().unwrap().unwrap().is_empty() {}
            let body = json!({"title":format!("Task {i}"),"done":false}).to_string();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    let mut ui = Vec::new();
    let mut ratios = Vec::new();
    let mut service = Vec::new();
    for sample in 0..16 {
        let mut times = [0.0; 4];
        for order in 0..4 {
            let index = (order + sample) % 4;
            let start = Instant::now();
            for i in 0..10 {
                let expected = format!("Task {}", sample * 40 + order * 10 + i);
                if index == 0 {
                    let task = fetch(&rt, &client, &rust, &url);
                    assert_eq!(task.title, expected);
                } else if index == 3 {
                    click(&mut rust_ui, "refresh", "Refresh");
                    assert_eq!(rust_ui.view().nodes["title"].content, expected);
                } else if index == 2 {
                    args[0] = session.invoke("main.ubi", "update", &args).unwrap();
                    assert_eq!(args[0]["title"], expected);
                    assert_eq!(args[0]["status"], "Updated and saved");
                } else {
                    click(&mut app, "refresh", "Refresh");
                    while app.pending() {
                        app.wait_for_update().unwrap();
                    }
                    assert_eq!(app.view().nodes["title"].content, expected);
                    assert_eq!(app.model()["status"], "Updated and saved");
                }
            }
            times[index] = start.elapsed().as_secs_f64();
        }
        if sample > 0 {
            ui.push(times[1] / times[3]);
            ratios.push(times[1] / times[0]);
            service.push(times[2] / times[0]);
        }
    }
    api.join().unwrap();
    drop(rust_ui);
    worker.join().unwrap();
    ui.sort_by(f64::total_cmp);
    eprintln!("Matched UI median Ubi/Rust {:.3}x", ui[7]);
    ratios.sort_by(f64::total_cmp);
    service.sort_by(f64::total_cmp);
    eprintln!("Service median Ubi/Rust {:.3}x", service[7]);
    drop(session);
    eprintln!("Ubi UI vs direct Rust service {:.3}x", ratios[7]);
    drop(app);
    drop(rust);
    let _ = fs::remove_dir_all(dir);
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
fn javascript_and_native_share_http_and_sqlite_data() {
    let root = std::env::temp_dir().join(format!("ubi-interop-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let db = root.join("cache.sqlite");
    fs::copy(
        "examples/native-data/ubi.lock.json",
        root.join("ubi.lock.json"),
    )
    .unwrap();
    deps::run(&root, "install", &[], &mut Vec::new()).unwrap();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", server.local_addr().unwrap());
    let source =
        include_str!("../examples/native-data/main.ubi").replace("http://127.0.0.1:3000", &origin);
    fs::write(root.join("main.ubi"), source).unwrap();
    let api = std::thread::spawn(move || {
        for name in ["JS λ", "Native λ"] {
            let mut stream = accept(&server);
            let mut lines = BufReader::new(&stream).lines();
            assert_eq!(lines.next().unwrap().unwrap(), "GET /tasks/42 HTTP/1.1");
            while !lines.next().unwrap().unwrap().is_empty() {}
            let body = json!({"title":name,"done":false}).to_string();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    assert!(std::process::Command::new("node")
        .arg("tests/fixtures/native_services.mjs")
        .arg(&db)
        .arg(&origin)
        .status()
        .unwrap()
        .success());
    let runtime = load_compiler(&root, "main.ubi").unwrap().runtime().unwrap();
    let mut app =
        NativeApplication::with_services(runtime, "main.ubi".into(), None, Some(&db), &[origin])
            .unwrap();
    assert_eq!(app.model()["title"], "JS λ");
    click(&mut app, "refresh", "Refresh");
    settle(&mut app);
    assert_eq!(app.model()["title"], "Native λ");
    api.join().unwrap();
    assert!(std::process::Command::new("node")
        .arg("tests/fixtures/native_services.mjs")
        .arg(&db)
        .status()
        .unwrap()
        .success());
    drop(app);
    let _ = fs::remove_dir_all(root);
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
        let mut stream = accept(&server);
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
    let held = accept(&denied);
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
