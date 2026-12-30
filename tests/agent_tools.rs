//! `ubi skill` and `ubi mcp`, driven the way an AI agent's program drives them.
use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "ubi-agent-tools-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn write(&self, name: &str, text: &str) {
        let file = self.0.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ubi(folder: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ubi"))
        .current_dir(folder)
        .args(arguments)
        .output()
        .unwrap()
}

fn succeed(folder: &Path, arguments: &[&str]) -> String {
    let output = ubi(folder, arguments);
    assert!(output.status.success(), "{arguments:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// Each `ubi` block with the `text` block that directly follows it, if any.
fn examples(text: &str) -> Vec<(String, Option<String>)> {
    let text = text.replace("\r\n", "\n");
    let mut found = vec![];
    for part in text.split("```ubi\n").skip(1) {
        let (code, rest) = part.split_once("\n```\n").unwrap();
        let expected = rest
            .strip_prefix("\n```text\n")
            .map(|rest| rest.split_once("\n```").unwrap().0.to_owned());
        found.push((code.to_owned(), expected));
    }
    found
}

#[test]
fn every_example_in_the_skill_works() {
    let folder = Folder::new();
    let mut ran = 0;
    for text in [
        include_str!("../skills/ubi/SKILL.md"),
        include_str!("../skills/ubi/references/language.md"),
    ] {
        for (code, expected) in examples(text) {
            folder.write("main.ubi", &code);
            match expected {
                None => drop(succeed(&folder.0, &["check", "main.ubi"])),
                Some(expected) => {
                    let shown = succeed(&folder.0, &["run", "main.ubi", "--engine", "interpreter"]);
                    assert_eq!(shown.trim_end(), expected, "{code}");
                    ran += 1;
                }
            }
        }
    }
    assert!(ran >= 13, "only {ran} examples ran");
}

#[test]
fn the_app_in_the_skill_works_in_a_new_project() {
    let folder = Folder::new();
    succeed(&folder.0, &["new", "todo", "--template", "desktop"]);
    let project = folder.0.join("todo");
    succeed(&project, &["add", "@ubi/storage"]);
    let text = include_str!("../skills/ubi/references/apps.md").replace("\r\n", "\n");
    let config = text.split("```json\n").nth(1).unwrap();
    fs::write(
        project.join("ubi.json"),
        config.split("\n```").next().unwrap(),
    )
    .unwrap();
    let files = examples(&text);
    assert_eq!(files.len(), 2);
    for (code, _) in files {
        let name = code.lines().next().unwrap().trim_start_matches("// ");
        fs::write(project.join(name), &code).unwrap();
    }
    succeed(&project, &["check"]);
    assert!(succeed(&project, &["test"]).contains("2 passed, 0 failed"));
}

#[test]
fn skill_installs_for_every_agent_and_keeps_edited_copies() {
    let folder = Folder::new();
    let report = succeed(&folder.0, &["skill"]);
    assert_eq!(report.matches("Installed ").count(), 2, "{report}");
    let copies = [".agents", ".claude"].map(|name| folder.0.join(name).join("skills/ubi"));
    for copy in &copies {
        for name in ["SKILL.md", "references/language.md", "references/apps.md"] {
            assert!(copy.join(name).is_file(), "{name}");
        }
    }
    // Installing again is harmless, and an edited copy stops both folders.
    succeed(&folder.0, &["skill"]);
    fs::remove_file(copies[0].join("SKILL.md")).unwrap();
    fs::write(copies[1].join("SKILL.md"), "my notes").unwrap();
    let refused = ubi(&folder.0, &["skill"]);
    assert_eq!(refused.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("--force"));
    assert!(!copies[0].join("SKILL.md").exists());
    assert_eq!(
        fs::read_to_string(copies[1].join("SKILL.md")).unwrap(),
        "my notes"
    );
    succeed(&folder.0, &["skill", "--force"]);
    assert!(copies[0].join("SKILL.md").is_file());

    succeed(&folder.0, &["skill", "--dir", "other/skills"]);
    assert!(folder.0.join("other/skills/ubi/SKILL.md").is_file());
    for wrong in [
        &["skill", "--dir"][..],
        &["skill", "extra"],
        &["skill", "--global", "--dir", "x"],
    ] {
        assert_eq!(ubi(&folder.0, wrong).status.code(), Some(2), "{wrong:?}");
    }

    let home = folder.0.join("home");
    fs::create_dir(&home).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ubi"))
        .args(["skill", "--global"])
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(home.join(".claude/skills/ubi/SKILL.md").is_file());
}

struct Session {
    child: Child,
    input: Option<ChildStdin>,
    lines: Receiver<String>,
}
impl Session {
    fn new(folder: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .arg("mcp")
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in output.lines() {
                if send.send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        Self {
            child,
            input,
            lines,
        }
    }
    fn send(&mut self, bytes: &[u8]) {
        let input = self.input.as_mut().unwrap();
        input.write_all(bytes).unwrap();
        input.write_all(b"\n").unwrap();
        input.flush().unwrap();
    }
    fn reply(&mut self) -> Value {
        let line = self.lines.recv_timeout(Duration::from_secs(60)).unwrap();
        serde_json::from_str(&line).unwrap()
    }
    fn legacy(&mut self, id: i32, method: &str, params: Value) -> Value {
        let message = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
        self.send(message.to_string().as_bytes());
        let reply = self.reply();
        assert_eq!(reply["id"], id, "{reply}");
        reply
    }
    fn modern(&mut self, id: i32, method: &str, mut params: Value) -> Value {
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientCapabilities": {}
        });
        self.legacy(id, method, params)
    }
    /// The text of a tool's answer and whether it reports a problem.
    fn tool(&mut self, name: &str, arguments: Value) -> (String, bool) {
        let reply = self.modern(1, "tools/call", json!({"name":name,"arguments":arguments}));
        let result = &reply["result"];
        assert_eq!(result["resultType"], "complete", "{reply}");
        (
            result["content"][0]["text"].as_str().unwrap().to_owned(),
            result["isError"].as_bool().unwrap(),
        )
    }
    fn close(mut self) {
        drop(self.input.take());
        let start = Instant::now();
        while self.child.try_wait().unwrap().is_none() {
            assert!(
                start.elapsed() < Duration::from_secs(15),
                "ubi mcp did not stop"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(self.child.wait().unwrap().success());
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn mcp_speaks_the_stateless_protocol() {
    let folder = Folder::new();
    let mut mcp = Session::new(&folder.0);
    let found = mcp.modern(1, "server/discover", json!({}));
    let result = &found["result"];
    assert_eq!(result["supportedVersions"], json!(["2026-07-28"]));
    assert_eq!(result["resultType"], "complete");
    assert!(result["capabilities"]["tools"].is_object());
    assert!(result["ttlMs"].is_number() && result["cacheScope"].is_string());
    assert_eq!(
        result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "ubi"
    );

    let listed = mcp.modern(2, "tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert!(listed["result"]["ttlMs"].is_number());
    assert!(tools.len() >= 7);
    for tool in tools {
        assert_eq!(tool["inputSchema"]["type"], "object");
        let writes = tool["name"] == "ubi_format";
        assert_eq!(tool["annotations"]["readOnlyHint"], !writes, "{tool}");
    }

    let old = json!({"_meta":{"io.modelcontextprotocol/protocolVersion":"1900-01-01","io.modelcontextprotocol/clientCapabilities":{}}});
    let refused = mcp.legacy(3, "tools/list", old);
    assert_eq!(refused["error"]["code"], -32022);
    assert_eq!(refused["error"]["data"]["requested"], "1900-01-01");
    assert_eq!(refused["error"]["data"]["supported"], json!(["2026-07-28"]));
    let partial = json!({"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}});
    for (id, params) in [(4, partial), (5, json!({}))] {
        let reply = mcp.legacy(id, "tools/list", params);
        assert_eq!(reply["error"]["code"], -32602, "{reply}");
    }
    assert_eq!(mcp.modern(6, "ping", json!({}))["error"]["code"], -32601);
    let unknown = mcp.modern(7, "tools/call", json!({"name":"rm"}));
    assert_eq!(unknown["error"]["code"], -32602);

    // Broken lines get an answer, notifications get none, and the server goes on.
    for broken in [&b"{oops"[..], b"\xff\xfe", b""] {
        mcp.send(broken);
        assert_eq!(mcp.reply()["error"]["code"], -32700);
    }
    mcp.send(br#"{"jsonrpc":"2.0","method":"notifications/whatever"}"#);
    mcp.modern(8, "tools/list", json!({}));
    mcp.close();
}

#[test]
fn mcp_speaks_the_older_protocol() {
    let folder = Folder::new();
    for (asked, given) in [
        ("2025-06-18", "2025-06-18"),
        ("2024-11-05", "2024-11-05"),
        ("2099-01-01", "2025-11-25"),
    ] {
        let mut mcp = Session::new(&folder.0);
        let start = json!({"protocolVersion":asked,"capabilities":{},"clientInfo":{"name":"test","version":"1"}});
        let reply = mcp.legacy(0, "initialize", start);
        assert_eq!(reply["result"]["protocolVersion"], given);
        assert_eq!(reply["result"]["serverInfo"]["name"], "ubi");
        assert!(reply["result"].get("resultType").is_none());
        mcp.send(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        assert_eq!(mcp.legacy(1, "ping", json!({}))["result"], json!({}));
        assert!(mcp.legacy(2, "tools/list", json!({}))["result"]["tools"].is_array());
        // Older clients also send _meta, for progress.
        let call = json!({"name":"ubi_run","arguments":{"source":"export fn main() -> int { 6 * 7 }"},"_meta":{"progressToken":1}});
        let reply = mcp.legacy(3, "tools/call", call);
        assert_eq!(reply["result"]["content"][0]["text"], "42", "{reply}");
        assert_eq!(reply["result"]["isError"], false);
        mcp.close();
    }
}

#[test]
fn mcp_tools_work_on_a_project_from_another_folder() {
    let elsewhere = Folder::new();
    let project = Folder::new();
    project.write(
        "ubi.json",
        r#"{"schemaVersion":1,"name":"demo","entry":"src/main.ubi","targets":["cli"]}"#,
    );
    project.write(
        "src/main.ubi",
        "/// Adds one.\nexport fn next(n:int)->int{n+1}\nexport fn main()->int{next(1)}\n",
    );
    project.write(
        "tests/main.ubi",
        "import { next } from \"../src/main.ubi\";\nexport fn test_next() -> bool { next(1) == 2 }\nexport fn test_wrong() -> bool { next(1) == 3 }\n",
    );
    let root = project.0.to_str().unwrap();
    let mut mcp = Session::new(&elsewhere.0);

    assert_eq!(
        mcp.tool("ubi_check", json!({"root":root})),
        ("No errors found.".into(), false)
    );
    let (text, failed) = mcp.tool("ubi_test", json!({"root":root}));
    assert!(failed && text.contains("1 passed, 1 failed"), "{text}");
    let (text, failed) = mcp.tool("ubi_test", json!({"root":root,"function":"test_next"}));
    assert!(!failed && text.contains("1 passed"), "{text}");
    let call = json!({"root":root,"file":"src/main.ubi","function":"next","args":[41]});
    assert_eq!(mcp.tool("ubi_run", call), ("42".into(), false));
    let absolute = project.0.join("src").join("main.ubi");
    for file in [absolute.to_str().unwrap(), "./src/main.ubi"] {
        let call = json!({"root":root,"file":file,"target":"cli"});
        assert_eq!(mcp.tool("ubi_check", call).0, "No errors found.");
    }
    let (text, failed) = mcp.tool("ubi_api", json!({"root":root,"name":"nex"}));
    assert!(!failed && text.contains("fn next(n: int) -> int"), "{text}");
    assert!(
        text.contains("Adds one.") && !text.contains("main()"),
        "{text}"
    );

    let (text, failed) = mcp.tool("ubi_format", json!({"root":root,"check_only":true}));
    assert!(failed && text.contains("not formatted"), "{text}");
    assert!(!mcp.tool("ubi_format", json!({"root":root})).1);
    let source = fs::read_to_string(project.0.join("src/main.ubi")).unwrap();
    assert!(source.contains("fn next(n: int) -> int"), "{source}");
    assert!(
        !mcp.tool("ubi_format", json!({"root":root,"check_only":true}))
            .1
    );
    let (text, failed) = mcp.tool("ubi_format", json!({}));
    assert!(failed && text.contains("needs `root`"), "{text}");

    let (text, failed) = mcp.tool("ubi_packages", json!({"query":"storage"}));
    assert!(!failed && text.contains("@ubi/storage"), "{text}");
    let (text, _) = mcp.tool("ubi_docs", json!({"query":"match enum"}));
    assert!(text.contains("match ("), "{text}");
    mcp.close();
}

#[test]
fn mcp_reports_mistakes_to_the_agent() {
    let folder = Folder::new();
    let mut mcp = Session::new(&folder.0);
    let (text, failed) = mcp.tool(
        "ubi_check",
        json!({"source":"export fn main() -> int { \"a\" }"}),
    );
    assert!(failed && text.contains("main.ubi:1:"), "{text}");
    for (arguments, expected) in [
        (json!({"root":"no/such/folder"}), "not a folder"),
        (json!({"file":"--root"}), "must not"),
        (json!({"path":"x"}), "Unknown argument `path`"),
        (json!({"file":3}), "must be of type string"),
        (json!({"file":"a.ubi","source":""}), "not both"),
        (json!({"root":".","source":""}), "leave out `root`"),
        (json!({"source":"","timeout_seconds":0}), "from 1 to 600"),
    ] {
        let (text, failed) = mcp.tool("ubi_check", arguments);
        assert!(failed && text.contains(expected), "{text}");
    }
    mcp.close();
}

const ENDLESS: &str =
    "export fn main() -> int {\n    var n = 0\n    while true { n = 1 }\n    n\n}\n";

#[test]
fn mcp_stops_endless_programs() {
    let folder = Folder::new();
    let mut mcp = Session::new(&folder.0);
    let call = json!({"source":ENDLESS,"timeout_seconds":1});
    let (text, failed) = mcp.tool("ubi_run", call);
    assert!(failed && text.contains("Stopped after 1 seconds"), "{text}");

    // A cancelled call gets no answer. The next request does.
    let meta = json!({"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}});
    let call = json!({"jsonrpc":"2.0","id":"slow","method":"tools/call","params":{"name":"ubi_run","arguments":{"source":ENDLESS},"_meta":meta}});
    mcp.send(call.to_string().as_bytes());
    mcp.send(
        br#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"slow"}}"#,
    );
    let start = Instant::now();
    mcp.modern(9, "tools/list", json!({}));
    assert!(start.elapsed() < Duration::from_secs(20));

    // So does a cancelled call that was still waiting for its turn.
    let slow = json!({"jsonrpc":"2.0","id":"first","method":"tools/call","params":{"name":"ubi_run","arguments":{"source":ENDLESS,"timeout_seconds":2},"_meta":meta}});
    mcp.send(slow.to_string().as_bytes());
    mcp.send(call.to_string().as_bytes());
    mcp.send(
        br#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"slow"}}"#,
    );
    assert_eq!(mcp.reply()["id"], "first");
    mcp.modern(10, "tools/list", json!({}));

    // Closing the client ends a running program and the server.
    mcp.send(call.to_string().as_bytes());
    mcp.close();
}
