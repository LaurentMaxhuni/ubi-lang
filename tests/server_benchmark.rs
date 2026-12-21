//! Release loopback comparison. Run alone with --ignored --nocapture.
use axum::{
    body::{to_bytes, Body},
    http::{header, Request},
    response::IntoResponse,
    Router,
};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(serde::Serialize, serde::Deserialize)]
struct Task {
    title: String,
    done: bool,
}

fn reference() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE ubi_storage(scope TEXT NOT NULL,key BLOB NOT NULL,value BLOB NOT NULL,PRIMARY KEY(scope,key)) WITHOUT ROWID").unwrap();
        let db = std::sync::Arc::new(std::sync::Mutex::new(db));
        let app=Router::new().fallback(move |req:Request<Body>| {
            let db=db.clone();
            async move {
                let (parts,body)=req.into_parts();
                assert_eq!(parts.headers[header::HOST],format!("127.0.0.1:{port}"));
                let bytes=to_bytes(body,1048576).await.unwrap();
                let (mime,result)=if parts.uri.path()=="/health" && parts.method=="GET" {
                    ("text/plain; charset=utf-8","ok".to_string())
                } else {
                    let id=parts.uri.path().strip_prefix("/tasks/").unwrap();
                    assert_eq!(parts.method,"PUT");
                    let task:Task=serde_json::from_slice(&bytes).unwrap();
                    db.lock().unwrap().prepare_cached("INSERT INTO ubi_storage(scope,key,value) VALUES ('api',?,?) ON CONFLICT(scope,key) DO UPDATE SET value=excluded.value").unwrap()
                        .execute(rusqlite::params![format!("task:{id}").as_bytes(),serde_json::to_vec(&task).unwrap()]).unwrap();
                    ("application/json; charset=utf-8",serde_json::to_string(&task).unwrap())
                };
                ([(header::CONTENT_TYPE,mime),(header::X_CONTENT_TYPE_OPTIONS,"nosniff")],result).into_response()
            }
        });
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                axum::serve(tokio::net::TcpListener::from_std(listener).unwrap(), app)
                    .await
                    .unwrap()
            });
    });
    port
}

fn timed(port: u16, put: bool) -> Duration {
    let start = Instant::now();
    for i in 0..64 {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let (route, body) = if put {
            (
                "PUT /tasks/42",
                format!(r#"{{"title":"Task {i}","done":false}}"#),
            )
        } else {
            ("GET /health", String::new())
        };
        let request=format!("{route} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200 "));
        let reply = response.split_once("\r\n\r\n").unwrap().1;
        if put {
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(reply).unwrap(),
                serde_json::from_str::<serde_json::Value>(&body).unwrap()
            )
        } else {
            assert_eq!(reply, "ok")
        }
    }
    start.elapsed()
}

#[test]
#[ignore = "release benchmark"]
fn loopback() {
    let rust = reference();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ubi"))
        .args([
            "serve",
            "--root",
            "examples/api",
            "--port",
            "0",
            "--shutdown-stdin",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let line = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .next()
        .unwrap()
        .unwrap();
    let ubi = line
        .trim_end_matches('/')
        .rsplit(':')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    for put in [false, true] {
        let mut ratios = vec![];
        for sample in 0..16 {
            let (a, b) = if sample % 2 == 0 {
                (timed(rust, put), timed(ubi, put))
            } else {
                let b = timed(ubi, put);
                (timed(rust, put), b)
            };
            if sample > 0 {
                ratios.push(b.as_secs_f64() / a.as_secs_f64());
            }
        }
        ratios.sort_by(f64::total_cmp);
        eprintln!(
            "{} median Ubi/Rust {:.3}x",
            if put { "SQLite PUT" } else { "health GET" },
            ratios[7]
        );
    }
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
}
