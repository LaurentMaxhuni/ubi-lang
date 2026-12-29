//! Independent public conformance tests for SPEC section 26.
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use ubi_lang::Compiler;

#[test]
fn doctor_reports_presence_without_disclosing_paths() {
    let p = Project::new();
    let report: Value = serde_json::from_slice(&p.run(&["doctor", "--json"], 0).stdout).unwrap();
    assert!(report["tools"]["node"].is_boolean());
    assert!(report["tools"]
        .as_object()
        .unwrap()
        .values()
        .all(Value::is_boolean));
    p.run(&["doctor", "extra"], 2);
}

struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "ubi-tools-{}-{}",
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
    fn cli(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn run(&self, args: &[&str], code: i32) -> Output {
        let output = self.cli(args);
        assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
        output
    }
    fn node(&self, source: &str, script: &str) {
        self.write("main.ubi", source);
        self.run(&["build", "main.ubi"], 0);
        self.write("verify.mjs", script);
        let output = Command::new("node")
            .current_dir(&self.0)
            .arg("verify.mjs")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn portable_library_and_typed_json_agree_on_native_and_esm() {
    let source = r#"
export enum Action { Add(int), Stop }
export record Payload { events: List<Action>, meta: Map<string, (int, Option<bool>)> }
export fn strings() -> (string, string, string, int, int, int) {
    (asciiLower("İÄAZ"), asciiUpper("ßéaz"), reverseString("a🦀b"),
     indexOf("🦀aa", "a"), indexOf("ab", "z"), indexOf("ab", ""))
}
export fn lists() -> (List<int>, List<int>, List<string>) {
    let xs = [10, -2, 3, -2];
    (sortedInts(xs), xs, reverseList(["a", "b"]))
}
export fn dates() -> (bool, bool, int, int, int, int, int) {
    (isLeapYear(1900), isLeapYear(2000), daysInMonth(0, 2), daysInMonth(2023, 2),
     daysInMonth(2024, 4), daysInMonth(2024, 0), daysInMonth(2024, 13))
}
export fn decode(text: string) -> Option<Payload> { jsonDecode(text) }
export fn lookup(text: string, path: List<string>) -> Option<string> { jsonDecodeAt(text, path) }
export fn root(text: string) -> Option<int> { jsonDecodeAt(text, []) }
export fn nested(text: string) -> Option<Payload> { jsonDecodeAt(text, ["data"]) }
export fn encode() -> Option<string> {
    let m: Map<string, (int, Option<bool>)> = mapEmpty();
    jsonEncode(Payload { events: [Action.Add(2), Action.Stop], meta: mapSet(m, "a", (3, Option.Some(false))) })
}
export fn ints(text: string) -> Option<List<int>> { jsonDecode(text) }
export fn scores(text: string) -> Option<Map<string, int>> { jsonDecode(text) }
export fn padded(padding: string) -> Option<List<int>> { jsonDecode("[]" + padding + padding) }
"#;
    let payload = json!({
        "events":[{"tag":"Add","values":[2]},{"tag":"Stop","values":[]}],
        "meta":[["a",[3,{"tag":"Some","value":false}]]]
    });
    let none = json!({"tag":"None"});
    let cases = json!([
        ["strings", [], ["İÄaz","ßéAZ","b🦀a",1,-1,0]],
        ["lists", [], [[-2,-2,3,10],[10,-2,3,-2],["b","a"]]],
        ["dates", [], [false,true,29,28,30,0,0]],
        ["decode", [payload.to_string()], {"tag":"Some","value":payload}],
        ["lookup", [r#"{"users":[{"name":"Jo","extra":1}]}"#, ["users","0","name"]], {"tag":"Some","value":"Jo"}],
        ["lookup", [r#"{"":{"01":"ok"}}"#, ["","01"]], {"tag":"Some","value":"ok"}],
        ["lookup", [r#"{"__proto__":"ok"}"#, ["__proto__"]], {"tag":"Some","value":"ok"}],
        ["lookup", [r#"["x"]"#, ["00"]], none],
        ["lookup", [r#"["x"]"#, ["+0"]], none],
        ["lookup", [r#"["x"]"#, ["1"]], none],
        ["lookup", [r#""abc""#, ["0"]], none],
        ["lookup", [r#"{"x":3}"#, ["x"]], none],
        ["lookup", ["{}", ["missing"]], none],
        ["lookup", [r#"{"x":"ok"}!"#, ["x"]], none],
        ["root", ["42"], {"tag":"Some","value":42}],
        ["nested", [json!({"data":payload,"version":1}).to_string()], {"tag":"Some","value":payload}],
        ["nested", [r#"{"data":{"events":[],"meta":[],"extra":1}}"#], none],
        ["lookup", [r#"{"name":"Jo","other":1e999}"#, ["name"]], none],
        ["decode", ["{"], none],
        ["decode", [r#"{"meta":[]}"#], none],
        ["decode", [r#"{"events":[],"meta":[],"extra":1}"#], none],
        ["decode", [r#"{"events":[{"tag":"Add","values":[false]}],"meta":[]}"#], none],
        ["decode", [r#"{"events":[],"meta":[["k",[1,{"tag":"Some"}]]]}"#], none],
        ["ints", ["[1.0,1e0]"], {"tag":"Some","value":[1,1]}],
        ["ints", ["[1,2.5]"], none],
        ["scores", [r#"[["a",1],["b",2]]"#], {"tag":"Some","value":[["a",1],["b",2]]}],
        ["scores", [r#"[["a",1],["b",2],["a",3]]"#], none],
        ["ints", [format!("[{}0]", "0,".repeat(100_000))], none],
        ["padded", [" ".repeat(2 * 1024 * 1024)], none],
        ["encode", [], {"tag":"Some","value":payload}]
    ]);
    let mut compiler = Compiler::new();
    compiler.add_source("main.ubi", source).unwrap();
    let runtime = compiler.runtime().unwrap();
    for case in cases.as_array().unwrap() {
        let name = case[0].as_str().unwrap();
        let mut value = runtime
            .invoke("main.ubi", name, case[1].as_array().unwrap())
            .unwrap();
        if name == "encode" {
            value["value"] = serde_json::from_str(value["value"].as_str().unwrap()).unwrap();
        }
        assert_eq!(value, case[2], "{name}");
    }
    let p = Project::new();
    p.write("cases.json", &cases.to_string());
    p.node(
        source,
        r#"
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import * as m from "./.ubi-build/main.mjs";
for (const [name, args, expected] of JSON.parse(readFileSync("cases.json", "utf8"))) {
  if (name === "lookup") args[1] = JSON.stringify(args[1]);
  const result = m[name](...args);
  const actual = name === "encode" ? {...result, value:JSON.parse(result.value)} : result;
  assert.deepEqual(actual, expected, name);
}
"#,
    );
}

#[test]
fn json_decode_requires_a_concrete_type_even_with_equatable() {
    let p = Project::new();
    for (target, status) in [("int", 0), ("List<int>", 0), ("T", 1), ("List<T>", 1)] {
        p.write(
            "main.ubi",
            &format!(
                "fn decode<T: Equatable>(x: T, text: string) -> Option<{target}> {{ jsonDecode(text) }}"
            ),
        );
        p.run(&["check", "main.ubi"], status);
    }
}

#[test]
fn checker_requires_json_context_and_http_authority_effect_and_await() {
    let p = Project::new();
    for source in [
        r#"fn f() -> bool { let x = jsonDecode("0"); true }"#,
        r#"fn f() -> bool { let x = jsonDecodeAt("0", []); true }"#,
        r#"fn f() -> Option<int> { jsonDecodeAt("0", [0]) }"#,
        r#"fn f() -> Option<int> { jsonDecodeAt("0") }"#,
        r#"fn f() -> Option<Http> { jsonDecodeAt("{}", []) }"#,
        r#"fn f() -> Option<Http> { jsonDecode("{}") }"#,
        r#"fn f() -> List<int> { sortedInts(["a"]) }"#,
        r#"async fn f(h: Http) -> unit { await httpRequest(h,"GET","url","{}",""); }"#,
        r#"async fn f(h: Storage) -> unit effects(http) { await httpRequest(h,"GET","url","{}",""); }"#,
        r#"async fn f(h: Http) -> unit effects(http) { httpRequest(h,"GET","url","{}",""); }"#,
        r#"async fn f(h: Http) -> unit effects(http) { await httpRequest(h,"GET","url",1,""); }"#,
    ] {
        p.write("main.ubi", source);
        p.run(&["check", "main.ubi"], 1);
    }
}

#[test]
fn http_callbacks_and_opt_in_fetch_enforce_authority_and_limits() {
    Project::new().node(r#"
export async fn get(h: Http, url: string) -> Result<string, HostError> effects(http) {
    await httpGet(h, url)
}
export async fn send(h: Http, method: string, url: string, headers: string, body: string) -> Result<(int, string, string), HostError> effects(http) {
    await httpRequest(h, method, url, headers, body)
}
"#, r#"
import assert from "node:assert/strict";
import {get, send} from "./.ubi-build/main.mjs";
import {createHttpCapability, createFetchCapability} from "./.ubi-build/.ubi-host.mjs";
const url = "https://allowed.test/items";
const args = ["POST",url,'{"X-Test":"yes"}',"data"];
const ok = value => ({tag:"Ok",values:[value]});
const controller = new AbortController();
const {signal} = controller;
const cap = createHttpCapability(async (...received) => {
  assert.deepEqual(received,[url,signal]);
  return JSON.stringify(ok("old"));
}, {signal, request:async (...received) => {
  assert.deepEqual(received,[...args,signal]);
  return JSON.stringify(ok([403,"{}","no"]));
}});
assert.deepEqual(await get(cap,url), ok("old"));
assert.deepEqual(await send(cap,...args), ok([403,"{}","no"]));
let legacyCalls = 0;
const legacy = createHttpCapability(async () => {
  legacyCalls++;
  return JSON.stringify(ok("old"));
});
const unsupported = await send(legacy,"GET",url,"{}","");
assert.equal(unsupported.tag,"Err");
assert.equal(unsupported.values[0].tag,"Failure");
assert.equal(legacyCalls,0);
const malformed = createHttpCapability(async()=>"",{request:async()=>JSON.stringify(ok([200,"{}"]))});
assert.equal((await send(malformed,...args)).values[0].tag,"Decode");
await assert.rejects(async()=>send({},...args),TypeError);
let calls = 0;
globalThis.fetch = async (input,init) => {
  calls++;
  const req = new Request(input,init);
  assert.equal(req.credentials,"omit");
  assert.notEqual(req.redirect,"follow");
  if (req.method === "POST") {
    assert.equal(req.headers.get("X-Test"),"yes");
    assert.equal(await req.text(),"data");
  }
  if (req.url.endsWith("/slow")) return new Promise((_,reject) => {
    req.signal.addEventListener("abort",()=>reject(req.signal.reason),{once:true});
  });
  return new Response(req.url.endsWith("/big") ? "🦀🦀" : "no", {status:404,headers:{"X-Info":"missing"}});
};
const options = {origins:["https://allowed.test"],signal,timeoutMs:1000,maxBytes:5};
const http = createFetchCapability(options);
for (const denied of [
  ["GET","https://allowed.test.evil.test/","{}",""],
  ["GET","https://allowed.test:8443/","{}",""],
  ["GET","http://allowed.test/","{}",""],
  ["TRACE",url,"{}",""], ["GET",url,"[]",""], ["GET",url,'{"a":1}',""]
]) assert.equal((await send(http,...denied)).tag,"Err");
assert.equal(calls,0);
const response = await send(http,...args);
assert.equal(response.tag,"Ok");
const [status,headers,body] = response.values[0];
assert.equal(status,404);
assert.equal(JSON.parse(headers)["x-info"],"missing");
assert.equal(body,"no");
assert.equal((await send(http,"GET",url+"/big","{}","")).tag,"Err");
const short = createFetchCapability({...options,timeoutMs:20});
assert.equal((await send(short,"GET",url+"/slow","{}","")).tag,"Err");
const pending = send(http,"GET",url+"/slow","{}","");
controller.abort();
assert.equal((await pending).values[0].tag,"Cancelled");
const before = calls;
assert.equal((await send(http,...args)).values[0].tag,"Cancelled");
assert.equal(calls,before);
"#);
}

#[test]
fn test_runner_reports_every_export_in_order_and_continues_after_errors() {
    let p = Project::new();
    p.write(
        "app/tests/main.ubi",
        r#"
fn test_private() -> bool { false }
export fn unrelated() -> bool { false }
export fn test_z() -> bool { false }
export fn test_fault() -> bool { 1 / 0 == 0 }
export fn test_arg(n: int) -> bool { true }
export fn test_wrong() -> int { 1 }
export async fn test_async() -> bool { true }
export fn test_effect() -> bool effects(http) { true }
export fn test_generic<T>(x: T) -> bool { true }
export fn test_a() -> bool { true }
"#,
    );
    let output = p.run(&["test", "--root", "app", "--json"], 1);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["passed"], 1);
    assert_eq!(report["failed"], 7);
    let tests = report["tests"].as_array().unwrap();
    let names = [
        "test_z",
        "test_fault",
        "test_arg",
        "test_wrong",
        "test_async",
        "test_effect",
        "test_generic",
        "test_a",
    ];
    assert_eq!(tests.len(), names.len());
    let list = p.run(&["test", "--root", "app", "--list", "--json"], 0);
    let listed: Value = serde_json::from_slice(&list.stdout).unwrap();
    assert_eq!(listed["tests"], json!(names));
    let fast = p.run(&["test", "--root", "app", "--fail-fast", "--json"], 1);
    let stopped: Value = serde_json::from_slice(&fast.stdout).unwrap();
    assert_eq!(stopped["tests"], json!([tests[0]]));
    assert_eq!(stopped["failed"], 1);
    p.run(&["test", "--list", "--fail-fast"], 2);
    let subset = p.run(
        &["test", "--root", "app", "--list", "--filter", "test_a"],
        0,
    );
    assert_eq!(
        String::from_utf8(subset.stdout).unwrap(),
        "test_arg\ntest_async\ntest_a\n"
    );
    p.run(&["test", "--root", "app", "--filter", "TEST_A"], 1);
    p.run(&["test", "--filter", "a", "--function", "test_a"], 2);
    for (test, name) in tests.iter().zip(names) {
        assert_eq!(test["name"], name);
        assert_eq!(test["passed"], name == "test_a");
    }
    assert!(tests[1]["error"].is_string());
    let one = p.run(
        &["test", "--root", "app", "--function", "test_a", "--json"],
        0,
    );
    let report: Value = serde_json::from_slice(&one.stdout).unwrap();
    assert_eq!(report["tests"], serde_json::json!([tests[7]]));
    for name in ["test_private", "test_", "test_fault", "test_arg"] {
        p.run(&["test", "--root", "app", "--function", name], 1);
    }
    p.run(&["test", "--args", "[]"], 2);
    p.write("ok.ubi", "export fn test_ok() -> bool { true }");
    p.run(&["test", "ok.ubi"], 0);
    p.write("empty.ubi", "fn test_hidden() -> bool { true }");
    p.run(&["test", "empty.ubi"], 1);
    p.write("bad.ubi", "export fn test_bad() -> bool { 0 }");
    p.run(&["test", "bad.ubi"], 1);
    p.run(&["test", "--invalid-option"], 2);
}

#[test]
fn local_packages_pin_reachable_sources_restore_and_protect_edits() {
    let p = Project::new();
    let original = "export fn answer() -> int { 42 }";
    p.write(
        "app/vendor/lib.ubi",
        r#"import { answer } from "./inner.ubi"; export fn value() -> int { answer() }"#,
    );
    p.write("app/vendor/inner.ubi", original);
    p.write("app/vendor/unrelated.ubi", "invalid");
    p.write("app/main.ubi",r#"import { value } from "./ubi_modules/math/lib.ubi"; export fn main() -> int { value() }"#);
    assert!(!p
        .cli(&["add", "../bad", "vendor", "--root", "app"])
        .status
        .success());
    p.run(&["add", "math", "vendor", "--root", "app"], 0);
    let lock = fs::read_to_string(p.0.join("app/ubi.lock.json")).unwrap();
    let _: Value = serde_json::from_str(&lock).unwrap();
    // SHA-256 of the exact UTF-8 inner.ubi fixture, without trailing newline.
    assert!(lock
        .to_ascii_lowercase()
        .contains("2341781ff7dd5aba71bce70bf3aae028955f6a62ed42cc0042853e4554b4a8be"));
    let installed = p.0.join("app/ubi_modules/math");
    let inner = installed.join("inner.ubi");
    assert!(!installed.join("unrelated.ubi").exists());
    let list = p.run(&["list", "--root", "app"], 0);
    assert!(String::from_utf8_lossy(&list.stdout).contains("math"));
    let run = p.run(&["run", "main.ubi", "--root", "app"], 0);
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "42");
    fs::remove_dir_all(&installed).unwrap();
    p.write("app/vendor/inner.ubi", "export fn answer() -> int { 43 }");
    assert!(!p.cli(&["install", "--root", "app"]).status.success());
    assert!(!inner.exists());
    assert_eq!(
        fs::read_to_string(p.0.join("app/ubi.lock.json")).unwrap(),
        lock
    );
    p.write("app/vendor/inner.ubi", original);
    p.run(&["install", "--root", "app"], 0);
    assert_eq!(fs::read_to_string(&inner).unwrap(), original);
    fs::write(&inner, "local edits").unwrap();
    assert!(!p.cli(&["install", "--root", "app"]).status.success());
    p.run(&["remove", "math", "--root", "app"], 0);
    assert_eq!(fs::read_to_string(inner).unwrap(), "local edits");
    assert_eq!(
        fs::read_to_string(p.0.join("app/vendor/inner.ubi")).unwrap(),
        original
    );
    let list = p.run(&["list", "--root", "app"], 0);
    assert!(!String::from_utf8_lossy(&list.stdout).contains("math"));
}

#[test]
fn lsp_uses_unsaved_buffers_utf16_and_framed_stdio() {
    let p = Project::new();
    let disk = "export fn main() -> int { 0 }";
    p.write("main.ubi", disk);
    let path = p.0.to_str().unwrap().replace('\\', "/").replace(' ', "%20");
    let root = format!("file:///{}", path.trim_start_matches('/'));
    let uri = format!("{root}/main.ubi");
    let prefix = r#"export fn main()->int{let s="🦀🦀🦀";"#;
    let shadow = "fn f(x: int, opt: Option<int>) -> int { match (opt) { Option.Some(x) => x, Option.None => 0 } }";
    let good = format!("fn answer()->int{{42}}\n{prefix}answer()}}\n{shadow}");
    let arm_use = json!({"line":2,"character":shadow.find("x,").unwrap()});
    let binding = json!({"line":2,"character":shadow.find("x)").unwrap()});
    let position = json!({"line":1,"character":prefix.encode_utf16().count()+1});
    let doc = json!({"uri":uri});
    let cursor = json!({"textDocument":doc,"position":position});
    let messages = [
        json!({"id":1,"method":"initialize","params":{"processId":null,"rootUri":root,"capabilities":{}}}),
        json!({"method":"initialized","params":{}}),
        json!({"method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":"ubi","version":1,"text":good.replace("answer()}", "missing()}")}}}),
        json!({"method":"textDocument/didChange","params":{"textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":good}]}}),
        json!({"id":2,"method":"textDocument/hover","params":cursor}),
        json!({"id":3,"method":"textDocument/definition","params":cursor}),
        json!({"id":4,"method":"textDocument/completion","params":cursor}),
        json!({"id":5,"method":"textDocument/formatting","params":{"textDocument":doc,"options":{"tabSize":4,"insertSpaces":true}}}),
        json!({"id":6,"method":"textDocument/definition","params":{"textDocument":doc,"position":arm_use}}),
        json!({"id":7,"method":"textDocument/documentSymbol","params":{"textDocument":doc}}),
        json!({"id":8,"method":"shutdown","params":null}),
        json!({"method":"exit","params":null}),
    ];
    let mut child = Command::new(env!("CARGO_BIN_EXE_ubi"))
        .arg("lsp")
        .current_dir(&p.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for mut message in messages {
        message["jsonrpc"] = json!("2.0");
        let text = message.to_string();
        write!(stdin, "Content-Length: {}\r\n\r\n{text}", text.len()).unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let mut frames = std::str::from_utf8(&output.stdout).unwrap();
    let mut replies = Vec::<Value>::new();
    while !frames.is_empty() {
        let (header, body) = frames.split_once("\r\n\r\n").unwrap();
        let len = header
            .lines()
            .find_map(|line| line.strip_prefix("Content-Length:"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let (message, rest) = body.split_at(len);
        let reply: Value = serde_json::from_str(message).unwrap();
        assert_eq!(reply["jsonrpc"], "2.0");
        assert!(reply.get("error").is_none(), "{reply}");
        replies.push(reply);
        frames = rest;
    }
    let result = |id: i32| &replies.iter().find(|v| v["id"] == id).unwrap()["result"];
    assert!(result(1)["capabilities"].is_object());
    let diagnostics: Vec<_> = replies
        .iter()
        .filter(|v| v["method"] == "textDocument/publishDiagnostics" && v["params"]["uri"] == uri)
        .map(|v| &v["params"]["diagnostics"])
        .collect();
    assert!(
        diagnostics.iter().any(|d| d[0]["range"]["start"]
            == json!({"line":1,"character":prefix.encode_utf16().count()})),
        "{diagnostics:?}"
    );
    assert_eq!(diagnostics.last().unwrap(), &&json!([]));
    assert!(!result(2)["contents"].is_null());
    let definition = |id| {
        if result(id).is_array() {
            &result(id)[0]
        } else {
            result(id)
        }
    };
    assert_eq!(definition(3)["uri"], uri);
    assert_eq!(definition(3)["range"]["start"]["line"], 0);
    assert!(result(4).to_string().contains("answer"));
    assert!(result(5)[0]["newText"].is_string());
    assert_eq!(definition(6)["uri"], uri);
    assert_eq!(definition(6)["range"]["start"], binding);
    assert_eq!(result(1)["capabilities"]["documentSymbolProvider"], true);
    let symbols = result(7).as_array().unwrap();
    assert_eq!(
        symbols
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["answer", "main", "f"]
    );
    assert_eq!(
        symbols[1]["selectionRange"],
        json!({"start":{"line":1,"character":10},"end":{"line":1,"character":14}})
    );
    assert_eq!(
        symbols[1]["range"]["end"],
        json!({"line":1,"character":prefix.encode_utf16().count() + "answer()}".len()})
    );
    assert!(result(8).is_null());
    assert_eq!(fs::read_to_string(p.0.join("main.ubi")).unwrap(), disk);
}

#[test]
fn compiling_without_rust_says_how_to_install_it() {
    let project = Project::new();
    fs::write(
        project.0.join("main.ubi"),
        "export fn main(args: List<string>) -> int { 0 }",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ubi"))
        .current_dir(&project.0)
        .args(["build", "main.ubi", "--backend", "native"])
        .env("PATH", "")
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{error}");
    for hint in ["rustc was not found", "ubi setup", "https://rustup.rs"] {
        assert!(error.contains(hint), "{hint}\n{error}");
    }
}
