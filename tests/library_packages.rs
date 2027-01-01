//! Public conformance tests for SPEC §26 portable packages and starter tests.
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use ubi_lang::Compiler;

struct Project(PathBuf);

#[test]
fn web_records_and_helpers_install() {
    let p = Project::new("web-library");
    p.ubi(&["add", "@ubi/web"]);
    p.ubi(&["verify"]);
    fs::write(
        p.0.join("main.ubi"),
        r#"
import { Site, Page, Attribute, Element, page, attr, el, text } from "@ubi/web";
export fn site() Site {
    Site { language: "en", origin: "", pages: [page("/", "Home", "")],
        head: [el("title", [attr("id", "title")], [text("Home")])] }
}
"#,
    )
    .unwrap();
    p.ubi(&["check", "main.ubi"]);
}

#[test]
fn package_info() {
    let p = Project::new("info-cli");
    let info: Value = serde_json::from_slice(&p.ubi(&["info", "@ubi/math"])).unwrap();
    assert_eq!(info["name"], "@ubi/math");
    p.ubi(&["add", "@ubi/math"]);
    let pin: Value = serde_json::from_slice(&p.ubi(&["info", "@ubi/math"])).unwrap();
    assert_eq!(pin["path"], "bundled:");
}

#[test]
fn package_tree() {
    let p = Project::new("tree-cli");
    p.ubi(&["add", "@ubi/slug"]);
    assert_eq!(p.ubi(&["tree"]), b"@ubi/slug 0.1.0\n");
}

#[test]
fn package_verify() {
    let p = Project::new("verify-cli");
    p.ubi(&["add", "@ubi/math"]);
    p.ubi(&["verify"]);
    let path = p.0.join("ubi_modules/@ubi/math/lib.ubi");
    fs::write(&path, "edited").unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_ubi"))
        .current_dir(&p.0)
        .arg("verify")
        .output()
        .unwrap();
    assert_eq!(status.status.code(), Some(2));
    assert_eq!(fs::read_to_string(path).unwrap(), "edited");
}

#[test]
fn a_package_is_limited_by_the_total_size_of_its_files() {
    let p = Project::new("package-size");
    fs::create_dir(p.0.join("vendor")).unwrap();
    let write = |size: usize| {
        let mut entry = String::new();
        for i in 0..5 {
            entry += &format!("import {{ f{i} }} from \"./part{i}.ubi\";\n");
            let code = format!("export fn f{i}() -> int {{ {i} }}\n//{}", "x".repeat(size));
            fs::write(p.0.join(format!("vendor/part{i}.ubi")), code).unwrap();
        }
        entry += "export fn total() -> int { f0() + f1() + f2() + f3() + f4() }\n";
        fs::write(p.0.join("vendor/lib.ubi"), entry).unwrap();
    };

    write(900 * 1024);
    let refused = Command::new(env!("CARGO_BIN_EXE_ubi"))
        .current_dir(&p.0)
        .args(["add", "@demo/big", "vendor"])
        .output()
        .unwrap();
    assert_eq!(refused.status.code(), Some(2));
    let message = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(message.contains("package limit"), "{message}");

    write(700 * 1024);
    p.ubi(&["add", "@demo/big", "vendor"]);
}

impl Project {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ubi-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn ubi(&self, args: &[&str]) -> Vec<u8> {
        let output = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
        output.stdout
    }

    fn node(&self, source: &str, script: &str) {
        fs::write(self.0.join("main.ubi"), source).unwrap();
        self.ubi(&["build", "main.ubi"]);
        fs::write(self.0.join("verify.mjs"), script).unwrap();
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
fn starters_ship_runnable_tests_and_protect_existing_tests() {
    for command in ["new", "init"] {
        let p = Project::new(command);
        p.ubi(&[command, "app"]);
        assert!(p.0.join("app/tests/main.ubi").is_file());
        let report: Value =
            serde_json::from_slice(&p.ubi(&["test", "--root", "app", "--json"])).unwrap();
        assert_eq!(report["failed"], 0);
        assert!(report["passed"].as_u64().unwrap() > 0);
        let existing = p.0.join("existing/tests/main.ubi");
        fs::create_dir_all(existing.parent().unwrap()).unwrap();
        fs::write(&existing, "user tests").unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&p.0)
            .args([command, "existing"])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2), "{result:?}");
        assert_eq!(fs::read_to_string(existing).unwrap(), "user tests");
        assert!(!p.0.join("existing/ubi.json").exists());
    }
}

#[test]
fn pattern_matches_unicode_and_rejects_unsupported_syntax_on_both_backends() {
    let p = Project::new("pattern");
    let path = "std/pattern/lib.ubi";
    let library = fs::read_to_string(path).unwrap();
    fs::create_dir_all(p.0.join("std/pattern")).unwrap();
    fs::write(p.0.join(path), &library).unwrap();
    let source = r#"
import { regexMatch } from "./std/pattern/lib.ubi";
export fn check(text: string, pattern: string) -> Option<bool> { regexMatch(text, pattern) }
"#;
    let yes = json!({"tag":"Some","value":true});
    let no = json!({"tag":"Some","value":false});
    let none = json!({"tag":"None"});
    let mut cases = vec![
        json!(["", "", yes]),
        json!(["x", "", no]),
        json!(["ab", "a", no]),
        json!(["ab", "b", no]),
        json!(["🦀\n", "..", yes]),
        json!(["🦀", "..", no]),
        json!(["é🦀🦀", "é🦀+", yes]),
        json!(["a", "a?a", yes]),
        json!(["aa", "a?", no]),
        json!(["", "a*b?", yes]),
        json!(["", "a+", no]),
        json!(["aaab", "a+ab", yes]),
        json!(["a123", r"a\d+", yes]),
        json!(["١", r"\d", no]),
        json!([r".?+*\", r"\.\?\+\*\\", yes]),
        json!(["🦀".repeat(64), "🦀".repeat(64), yes]),
        json!(["🦀".repeat(65), "🦀".repeat(65), none]),
        json!(["🦀".repeat(256), ".*", yes]),
        json!(["🦀".repeat(257), ".*", none]),
        json!(["a".repeat(30), format!("{}b", "a*".repeat(14)), no]),
    ];
    for pattern in [
        "(a)", "a|b", "^a", "a$", "[ab]", "a{2}", "*", "+a", "?a", "a**", "a+?", "a\\", r"\w",
    ] {
        cases.push(json!(["a", pattern, none]));
    }
    let mut compiler = Compiler::new();
    compiler.add_source(path, library).unwrap();
    compiler.add_source("main.ubi", source).unwrap();
    let runtime = compiler.runtime().unwrap();
    for case in &cases {
        let args = &case.as_array().unwrap()[..2];
        let actual = runtime.invoke("main.ubi", "check", args).unwrap();
        assert_eq!(actual, case[2], "{args:?}");
    }
    fs::write(p.0.join("cases.json"), serde_json::to_vec(&cases).unwrap()).unwrap();
    p.node(
        source,
        r#"
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { check } from "./.ubi-build/main.mjs";
for (const [text, pattern, expected] of JSON.parse(readFileSync("cases.json", "utf8"))) {
  assert.deepEqual(check(text, pattern), expected, pattern);
}
"#,
    );
}

#[test]
fn mapped_file_storage_through_compiled_ubi() {
    let p = Project::new("mapped-files");
    fs::copy("std/files/node.mjs", p.0.join("files.mjs")).unwrap();
    p.node(r#"
export async fn read(s: Storage, key: string) -> Result<Option<string>, HostError> effects(storage) {
    await storageGetAsync(s, key)
}
export async fn write(s: Storage, key: string, text: string) -> Result<unit, HostError> effects(storage) {
    await storageSetAsync(s, key, text)
}
export async fn erase(s: Storage, key: string) -> Result<unit, HostError> effects(storage) {
    await storageRemoveAsync(s, key)
}
"#, r#"
import assert from "node:assert/strict";
import { statSync, readFileSync, symlinkSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { createFileStorage } from "./files.mjs";
import { createAsyncStorageCapability as factory } from "./.ubi-build/.ubi-host.mjs";
import { read, write, erase } from "./.ubi-build/main.mjs";
const file = resolve("data.txt");
const cap = createFileStorage(factory, {note:file, dir:resolve("."), link:resolve("link")});
const failure = result => {
  assert.equal(result.tag, "Err");
  assert.equal(result.values[0].tag, "Failure");
};
assert.deepEqual(await read(cap,"note"), {tag:"Ok",values:[{tag:"None"}]});
assert.equal((await write(cap,"note","old")).tag, "Ok");
const previous = statSync(file,{bigint:true}).ino;
assert.equal((await write(cap,"note","🍊\n")).tag, "Ok");
assert.notEqual(statSync(file,{bigint:true}).ino, previous);
assert.deepEqual(await read(cap,"note"), {tag:"Ok",values:[{tag:"Some",value:"🍊\n"}]});
for (const key of ["unknown","../data.txt",file,"constructor","__proto__","dir"]) {
  failure(await read(cap,key));
  failure(await write(cap,key,"bad"));
}
let linked = false;
try {
  symlinkSync(file,"link","file");
  linked = true;
} catch (error) {
  if (process.platform !== "win32" || error.code !== "EPERM") throw error;
}
if (linked) {
  failure(await read(cap,"link"));
  failure(await write(cap,"link","bad"));
}
failure(await erase(cap,"note"));
const big = "🍊".repeat(1024 * 1024) + "x";
failure(await write(cap,"note",big));
assert.equal(readFileSync(file,"utf8"), "🍊\n");
writeFileSync(file,big);
failure(await read(cap,"note"));
"#);
}

#[test]
fn scoped_imports_run_from_nested_modules() {
    let p = Project::new("scoped");
    fs::create_dir(p.0.join("vendor")).unwrap();
    fs::write(p.0.join("vendor/lib.ubi"), "export fn answer() int = 42").unwrap();
    p.ubi(&["add", "@demo/math", "vendor"]);
    fs::create_dir(p.0.join("src")).unwrap();
    fs::write(
        p.0.join("src/main.ubi"),
        r#"import { answer } from "@demo/math"; export fn main() int = answer()"#,
    )
    .unwrap();
    assert_eq!(
        String::from_utf8(p.ubi(&["run", "src/main.ubi"]))
            .unwrap()
            .trim(),
        "42"
    );
}

impl Project {
    fn refuses(&self, args: &[&str]) {
        let result = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2), "{args:?} {result:?}");
    }
}

#[test]
fn previous_bundled_http_lock_restores_exact_source() {
    let p = Project::new("legacy-http");
    let lock = json!({"dependencies":{"@ubi/http":{
        "path":"bundled:",
        "manifest":{"name":"@ubi/http","version":"0.1.0","exports":"lib.ubi"},
        "files":{"lib.ubi":"sha256:65501bc7e88a59a8bf23bd075afdfad531fc9e16c283d3f0e1c79035d230830b"}
    }}});
    fs::write(p.0.join("ubi.lock.json"), lock.to_string()).unwrap();
    p.ubi(&["install"]);
    assert_eq!(
        fs::read_to_string(p.0.join("ubi_modules/@ubi/http/lib.ubi")).unwrap(),
        include_str!("../std/net/legacy/0.1.0.ubi")
    );
}

/// Written by the released 0.3.0 CLI with every bundled package added. If this
/// fails, keep the released source and list it in PREVIOUS in src/deps.rs.
#[test]
fn released_bundled_locks_still_install() {
    let p = Project::new("released-locks");
    let lock = include_str!("fixtures/bundled-locks-0.3.0.json");
    fs::write(p.0.join("ubi.lock.json"), lock).unwrap();
    let packages: Value = serde_json::from_str(lock).unwrap();
    let mut failures = Vec::new();
    for (name, pin) in packages["dependencies"].as_object().unwrap() {
        let project = p.0.join(name.replace('/', "-"));
        fs::create_dir(&project).unwrap();
        let mut dependencies = json!({ name: pin });
        if let Some(required) = pin["manifest"]["dependencies"].as_object() {
            for dep in required.keys() {
                dependencies[dep] = packages["dependencies"][dep].clone();
            }
        }
        fs::write(
            project.join("ubi.lock.json"),
            json!({ "dependencies": dependencies }).to_string(),
        )
        .unwrap();
        for command in ["install", "verify"] {
            let output = Command::new(env!("CARGO_BIN_EXE_ubi"))
                .current_dir(&project)
                .arg(command)
                .output()
                .unwrap();
            if !output.status.success() {
                failures.push(format!(
                    "{name} {command}: {}",
                    String::from_utf8_lossy(&output.stderr)
                ));
                break;
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    p.ubi(&["install"]);
    p.ubi(&["verify"]);
}

#[test]
fn serve_ubi_api() {
    let p = Project::new("serve-api");
    fs::copy("examples/api/ubi.lock.json", p.0.join("ubi.lock.json")).unwrap();
    fs::copy("examples/api/main.ubi", p.0.join("main.ubi")).unwrap();
    p.ubi(&["install"]);
    let output = Command::new("node")
        .arg(
            std::env::current_dir()
                .unwrap()
                .join("tests/fixtures/serve.mjs"),
        )
        .arg(env!("CARGO_BIN_EXE_ubi"))
        .current_dir(&p.0)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn original_server_lock_still_installs() {
    let p = Project::new("legacy-server");
    let lock = json!({"dependencies":{"@ubi/server":{
        "path":"bundled:","manifest":{"name":"@ubi/server","version":"0.1.0","exports":"lib.ubi"},
        "files":{"lib.ubi":"sha256:d0f0942319a1b8ac3f44ae5309636aaffadfc00547ea6994938752e550d78d98"}
    }}});
    fs::write(p.0.join("ubi.lock.json"), lock.to_string()).unwrap();
    p.ubi(&["install"]);
    assert_eq!(
        fs::read_to_string(p.0.join("ubi_modules/@ubi/server/lib.ubi")).unwrap(),
        include_str!("../std/server/legacy/0.1.0.ubi")
    );
}

#[test]
fn storage_locks_from_0_5_keep_their_source() {
    let p = Project::new("legacy-storage");
    let lock = json!({"dependencies":{"@ubi/storage":{
        "path":"bundled:","manifest":{"name":"@ubi/storage","version":"0.1.0","exports":"lib.ubi"},
        "files":{"lib.ubi":"sha256:39e94d38102a38770c0dbb6bf02412f26e3b16862c2f1db08e83599b97b854f7"}
    }}});
    fs::write(p.0.join("ubi.lock.json"), lock.to_string()).unwrap();
    p.ubi(&["install"]);
    assert_eq!(
        fs::read_to_string(p.0.join("ubi_modules/@ubi/storage/lib.ubi")).unwrap(),
        include_str!("../std/storage/legacy/ubi-0.5.0.ubi")
    );
}

#[test]
fn storage_tests_start_empty_and_never_open_a_file() {
    let p = Project::new("storage-tests");
    fs::copy("std/storage/lib.ubi", p.0.join("lib.ubi")).unwrap();
    fs::copy("std/storage/tests.ubi", p.0.join("tests.ubi")).unwrap();
    p.ubi(&["test", "tests.ubi"]);
    assert_eq!(fs::read_dir(&p.0).unwrap().count(), 2);
    fs::write(
        p.0.join("bad.ubi"),
        "export fn test_a(store: Storage, n: int) -> bool effects(storage) { true }\nexport fn test_b(store: Storage) -> bool effects(storage) { storageGet(store, \"a\") == Result.Ok(Option.Some(\"x\")) }\n",
    )
    .unwrap();
    let bad = Command::new(env!("CARGO_BIN_EXE_ubi"))
        .current_dir(&p.0)
        .args(["test", "bad.ubi"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&bad.stdout);
    assert_eq!(bad.status.code(), Some(1), "{text}");
    assert!(
        text.contains("FAIL test_a — expected a synchronous test"),
        "{text}"
    );
    assert!(text.contains("FAIL test_b — returned false"), "{text}");
}

#[test]
fn server_drains_pending_requests_without_node() {
    let p = Project::new("server-drain");
    fs::copy("examples/api/ubi.lock.json", p.0.join("ubi.lock.json")).unwrap();
    fs::copy("examples/api/main.ubi", p.0.join("main.ubi")).unwrap();
    p.ubi(&["install"]);
    p.ubi(&["build", "main.ubi", "--backend", "server"]);
    assert!(p.0.join(".ubi-build/server/src/main.rs").exists());
    let run = Command::new("node")
        .arg(
            std::env::current_dir()
                .unwrap()
                .join("tests/fixtures/server_shutdown.mjs"),
        )
        .arg(env!("CARGO_BIN_EXE_ubi"))
        .arg("serve")
        .current_dir(&p.0)
        .output()
        .unwrap();
    assert!(run.status.success(), "{run:?}");
}

#[test]
fn sqlite_tasks_preserve_cached_data_on_failed_refresh() {
    let p = Project::new("sqlite-cache");
    fs::write(
        p.0.join("ubi.lock.json"),
        include_str!("../examples/typed-app/ubi.lock.json"),
    )
    .unwrap();
    p.ubi(&["install"]);
    fs::copy("std/storage/sqlite.mjs", p.0.join("sqlite.mjs")).unwrap();
    p.node(
        include_str!("../examples/typed-app/main.ubi"),
        include_str!("fixtures/sqlite_cache.mjs"),
    );
}

#[test]
fn generated_cli_checks_refined_fields() {
    let p = Project::new("refined-flags");
    fs::write(
        p.0.join("model.ubi"),
        include_str!("../examples/refinements.ubi"),
    )
    .unwrap();
    p.ubi(&["generate", "cli", "model.ubi", "Profile"]);
    let rejected = Command::new(env!("CARGO_BIN_EXE_ubi"))
        .current_dir(&p.0)
        .args(["run", "Profile_cli.ubi", "--engine", "interpreter"])
        .args(["--args", "[[]]"])
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(2));
    assert!(rejected.stdout.is_empty());
    let help = String::from_utf8(rejected.stderr).unwrap();
    assert!(help.contains("Age: 0..=150") && help.contains("Username: 3..=24 characters"));
    let parse = |name: &str, age: &str| -> Value {
        let args = json!([["--age", age, "--name", name]]);
        serde_json::from_slice(&p.ubi(&[
            "run",
            "Profile_cli.ubi",
            "--engine",
            "interpreter",
            "--function",
            "parseProfile",
            "--args",
            &args.to_string(),
        ]))
        .unwrap()
    };
    assert_eq!(
        parse("Ada", "150"),
        json!({"tag":"Some","value":{"age":{"value":150},"name":{"value":"Ada"}}})
    );
    for (name, age) in [("A💧", "10"), ("Ada", "151"), ("Ada", "-1"), ("Ada", "bad")] {
        assert_eq!(parse(name, age), json!({"tag":"None"}));
    }
}

#[test]
fn record_generators() {
    let p = Project::new("record-generators");
    fs::create_dir(p.0.join("src")).unwrap();
    let model = "src/model.ubi";
    fs::write(p.0.join(model), "export record Task { title: string, done: bool, count: int, price: float }\nrecord Hidden { n: int }\nexport record Group { tasks: List<Task> }").unwrap();
    for name in ["Missing", "Hidden", "../Task"] {
        p.refuses(&["generate", "json", model, name]);
    }
    p.refuses(&["generate", "json", "../model.ubi", "Task"]);
    p.refuses(&["generate", "cli", model, "Group"]);
    p.refuses(&["generate", "http", model, "Task"]);
    assert!(!p.0.join("src/Task_http.ubi").exists());
    p.ubi(&["add", "@ubi/server"]);
    for kind in ["json", "cli", "http"] {
        let file = format!("src/Task_{kind}.ubi");
        let path = p.0.join(&file);
        assert_eq!(
            p.ubi(&["generate", kind, model, "Task", "--dry-run"]),
            format!("{file}\n").as_bytes()
        );
        assert!(!path.exists());
        p.ubi(&["generate", kind, model, "Task"]);
        p.ubi(&["check", &file]);
        let old = fs::read(&path).unwrap();
        p.refuses(&["generate", kind, model, "Task"]);
        assert_eq!(fs::read(path).unwrap(), old);
    }
    let invoke = |kind: &str, function: &str, args: Value| -> Value {
        let bytes = p.ubi(&[
            "run",
            &format!("src/Task_{kind}.ubi"),
            "--engine",
            "interpreter",
            "--function",
            function,
            "--args",
            &args.to_string(),
        ]);
        serde_json::from_slice(&bytes).unwrap()
    };
    let task = json!({"title":"Buy tea","done":false,"count":3,"price":2.5});
    let some = json!({"tag":"Some","value":task});
    let none = json!({"tag":"None"});
    let encoded = invoke("json", "encodeTask", json!([task]));
    assert_eq!(
        invoke("json", "decodeTask", json!([encoded["value"]])),
        some
    );
    assert_eq!(invoke("json", "decodeTask", json!(["{}"])), none);
    let args = json!(["--count", "3", "--done", "false", "--title", "Buy tea", "--price", "2.5"]);
    assert_eq!(invoke("cli", "parseTask", json!([args])), some);
    assert_eq!(invoke("cli", "main", json!([args])), task);
    for (index, value) in [
        (0, "--title"),
        (0, "--unknown"),
        (1, "3.5"),
        (3, "yes"),
        (7, "oops"),
    ] {
        let mut bad = args.clone();
        bad[index] = json!(value);
        assert_eq!(invoke("cli", "parseTask", json!([bad])), none);
    }
    assert_eq!(invoke("cli", "parseTask", json!([["--title"]])), none);
    let request = |method: &str, path: &str, body: &str| {
        invoke(
            "http",
            "handle",
            json!([{
                "method":method,"path":path,"body":body,"headers":[],"query":[],"params":[]
            }]),
        )
    };
    let response = request("POST", "/task", &task.to_string());
    assert_eq!(response["status"], 200);
    assert_eq!(
        serde_json::from_str::<Value>(response["body"].as_str().unwrap()).unwrap(),
        task
    );
    assert_eq!(request("POST", "/task", "{}")["status"], 400);
    let refused = request("GET", "/task", "");
    assert_eq!(refused["status"], 405);
    assert_eq!(
        refused["headers"],
        json!([{"name": "Allow", "value": "POST"}])
    );
    assert_eq!(request("POST", "/other", "")["status"], 404);
    p.node(
        r#"import { Task } from "./src/model.ubi";
import { postTask } from "./src/Task_http.ubi";
export async fn send(client: Http) -> Result<(int, string, string), HostError> effects(http) {
    await postTask(client, "https://example.test/task", Task { title: "Tea", done: false, count: 3, price: 2.5 })
}"#,
        r#"import assert from "node:assert/strict";
import {send} from "./.ubi-build/main.mjs";
import {createHttpCapability} from "./.ubi-build/.ubi-host.mjs";
const client = createHttpCapability(async () => "", {request: async (method, url, headers, body) => {
    assert.equal(method, "POST");
    assert.equal(url, "https://example.test/task");
    assert.equal(JSON.parse(headers)["Content-Type"], "application/json");
    assert.deepEqual(JSON.parse(body), {title:"Tea", done:false, count:3, price:2.5});
    return JSON.stringify({tag:"Ok",values:[[201,"{}","created"]]});
}});
assert.deepEqual(await send(client), {tag:"Ok",values:[[201,"{}","created"]]});"#,
    );
}

#[test]
fn bundled_packages_and_generators_work_offline() {
    let parent = Project::new("catalog");
    parent.ubi(&["new", "app"]);
    let p = Project(parent.0.join("app"));
    assert_eq!(
        String::from_utf8(p.ubi(&["search", "date"]))
            .unwrap()
            .trim(),
        "@ubi/date 0.1.0"
    );
    for name in ["@ubi/http", "@ubi/storage", "@ubi/date", "@ubi/pattern"] {
        p.ubi(&["add", name]);
    }
    let path = p.0.join("tests/date.ubi");
    p.ubi(&["generate", "date-test", "--dry-run"]);
    assert!(!path.exists());
    p.ubi(&["generate", "date-test"]);
    fs::remove_dir_all(p.0.join("ubi_modules")).unwrap();
    p.ubi(&["install"]);
    p.ubi(&["test", "tests/date.ubi"]);
    let source = include_str!("fixtures/application_api.ubi")
        .replace("./http.ubi", "@ubi/http")
        .replace("./storage.ubi", "@ubi/storage");
    p.node(&source, include_str!("fixtures/application_api.mjs"));
    p.ubi(&["build", "main.ubi", "--backend", "rust"]);
    fs::write(&path, "user edits").unwrap();
    p.refuses(&["generate", "date-test"]);
    assert_eq!(fs::read_to_string(path).unwrap(), "user edits");
}

#[test]
fn exact_dependencies_and_recipe_paths_are_checked_before_writes() {
    let p = Project::new("recipes");
    fs::create_dir(p.0.join("vendor")).unwrap();
    fs::write(
        p.0.join("vendor/lib.ubi"),
        r#"import { validDate } from "@ubi/date"; export fn valid() bool = validDate(2024,2,29)"#,
    )
    .unwrap();
    let file = p.0.join("vendor/ubi.package.json");
    let mut m = json!({"name":"@demo/cal","version":"1.0.0","exports":"lib.ubi","dependencies":{"@ubi/date":"0.1.0"},"generators":{"cal":{"src/a.ubi":"a","src/z.ubi":"z"}}});
    fs::write(&file, m.to_string()).unwrap();
    let add = ["add", "@demo/cal", "vendor"];
    p.refuses(&add);
    p.ubi(&["add", "@ubi/date"]);
    for bad in [
        "src/../escape.ubi",
        "tests/con.ubi",
        "src/.git/x.ubi",
        "foo.ubi",
        "src/evil.cmd",
    ] {
        m["generators"]["cal"] = json!({(bad):"x"});
        fs::write(&file, m.to_string()).unwrap();
        p.refuses(&add);
    }
    m["generators"]["cal"] = json!({"src/a.ubi":"a","src/z.ubi":"z"});
    fs::write(&file, m.to_string()).unwrap();
    p.ubi(&add);
    p.refuses(&["remove", "@ubi/date"]);
    fs::remove_dir_all(p.0.join("ubi_modules")).unwrap();
    p.ubi(&["install"]);
    fs::create_dir(p.0.join("src")).unwrap();
    fs::write(p.0.join("src/z.ubi"), "existing").unwrap();
    p.refuses(&["generate", "cal"]);
    assert!(!p.0.join("src/a.ubi").exists());
    fs::write(&file, "{}").unwrap();
    p.refuses(&["install"]);
}

#[test]
fn template_library_installs_into_a_cli_project() {
    let p = Project::new("templates");
    p.refuses(&["new", "bad", "--template", "missing"]);
    assert!(!p.0.join("bad").exists());
    for (dir, kind) in [
        ("math", "library"),
        ("app", "cli"),
        ("phone", "mobile"),
        ("api", "api"),
    ] {
        p.ubi(&["new", dir, "--template", kind]);
        p.ubi(&["test", "--root", dir]);
        p.refuses(&["new", dir, "--template", kind]);
    }
    p.ubi(&["verify", "--root", "api"]);
    p.ubi(&["check", "main.ubi", "--root", "api"]);
    p.ubi(&["add", "@local/math", "../math", "--root", "app"]);
    p.ubi(&["generate", "math-test", "--root", "app"]);
    p.ubi(&["test", "tests/example.ubi", "--root", "app"]);
    for (dir, target) in [("app", "cli"), ("phone", "mobile")] {
        p.ubi(&["package", "--target", target, "--root", dir]);
    }
}

#[test]
fn git_install_reads_only_committed_sources() {
    let p = Project::new("git-snapshot");
    p.ubi(&["new", "math", "--template", "library"]);
    let dir = p.0.join("math");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(&dir)
            .args([
                "-c",
                "core.hooksPath=disabled-hooks",
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    git(&["init", "--template="]);
    git(&["add", "lib.ubi", "ubi.package.json"]);
    git(&["commit", "-m", "fixture"]);
    let commit = git(&["rev-parse", "HEAD"]);
    fs::write(dir.join("lib.ubi"), "uncommitted").unwrap();
    let add = |url: &str| p.refuses(&["add", "@local/math", url]);
    add("git+math#main");
    add(&format!(
        "git+https://user:token@example.invalid/math#{}",
        commit.trim()
    ));
    p.ubi(&["add", "@local/math", &format!("git+math#{}", commit.trim())]);
    fs::remove_dir_all(p.0.join("ubi_modules")).unwrap();
    p.ubi(&["install"]);
    p.ubi(&["generate", "math-test"]);
    p.ubi(&["test", "tests/example.ubi"]);
}

#[test]
fn registry_round_trip_and_editable_copies() {
    let p = Project::new("ubi-registry");
    let registry = p.0.join("registry");
    fs::create_dir(&registry).unwrap();
    let run = |args: &[&str], code: i32| {
        let result = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&p.0)
            .args(args)
            .env("UBI_REGISTRY", &registry)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code), "{args:?}: {result:?}");
        String::from_utf8(result.stdout).unwrap()
    };
    p.ubi(&["new", "math", "--template", "library"]);
    fs::write(p.0.join("math/private.ubi"), "unrelated").unwrap();
    let publish = ["publish", "--root", "math"];
    assert_eq!(run(&publish, 0).trim(), "@local/math@0.1.0");
    run(&publish, 2);
    assert_eq!(
        run(&["search", "math"], 0).trim(),
        "@local/math 0.1.0\n@ubi/math 0.1.0"
    );
    let release = registry.join("@local+math@0.1.0.json");
    let original = fs::read_to_string(&release).unwrap();
    assert!(!original.contains("unrelated"));
    run(&["add", "@local/math@0.2.0"], 2);
    run(&["add", "@local/math@0.1.0", "--source"], 0);
    assert!(!p.0.join("ubi.lock.json").exists());
    let file = p.0.join("src/vendor/@local/math/lib.ubi");
    fs::write(&file, "edited").unwrap();
    run(&["add", "@local/math@0.1.0", "--source"], 2);
    run(&["add", "@local/math@0.1.0"], 0);
    fs::remove_dir_all(p.0.join("ubi_modules")).unwrap();
    fs::write(&release, original.replace("value * 2", "value * 3")).unwrap();
    run(&["install"], 2);
    fs::write(&release, original).unwrap();
    run(&["install"], 0);
    assert!(run(&["outdated"], 0).is_empty());
    fs::create_dir(p.0.join("client")).unwrap();
    run(&["add", "@local/math@^0.1.0", "--root", "client"], 0);
    let manifest = p.0.join("math/ubi.package.json");
    fs::write(
        &manifest,
        fs::read_to_string(&manifest)
            .unwrap()
            .replace("0.1.0", "0.1.1"),
    )
    .unwrap();
    let source = p.0.join("math/lib.ubi");
    fs::write(
        &source,
        fs::read_to_string(&source)
            .unwrap()
            .replace("value * 2", "value * 3"),
    )
    .unwrap();
    run(&publish, 0);
    assert!(run(&["outdated"], 0).contains("wanted 0.1.0 latest 0.1.1"));
    assert!(run(&["outdated", "--root", "client"], 0).contains("wanted 0.1.1"));
    let installed = p.0.join("client/ubi_modules/@local/math/lib.ubi");
    let old = fs::read(&installed).unwrap();
    let lock = p.0.join("client/ubi.lock.json");
    let before = fs::read(&lock).unwrap();
    assert!(run(&["update", "--dry-run", "--root", "client"], 0)
        .contains("registry:0.1.0 -> registry:0.1.1"));
    assert_eq!(fs::read(&lock).unwrap(), before);
    assert_eq!(fs::read(&installed).unwrap(), old);
    fs::write(&installed, "edited").unwrap();
    run(&["update", "--root", "client"], 2);
    assert_eq!(fs::read_to_string(&installed).unwrap(), "edited");
    fs::write(&installed, old).unwrap();
    run(&["update", "@local/math", "--root", "client"], 0);
    assert!(fs::read_to_string(installed).unwrap().contains("value * 3"));
    run(&["install", "--root", "client"], 0);
    p.ubi(&["generate", "math-test"]);
    p.ubi(&["test", "tests/example.ubi"]);
    assert_eq!(fs::read_to_string(file).unwrap(), "edited");
}

#[test]
fn bundled_ui_counter_builds_and_updates() {
    let p = Project::new("ui-package");
    p.ubi(&["add", "@ubi/ui"]);
    p.ubi(&["generate", "counter"]);
    p.ubi(&["test", "tests/counter.ubi"]);
    p.ubi(&["build", "src/counter.ubi"]);
    assert!(p
        .0
        .join("ubi_modules/@ubi/ui/components/button.ubi")
        .is_file());
}

#[test]
fn application_libraries_work_in_tests_and_javascript() {
    let p = Project::new("application-libraries");
    for name in ["@ubi/router", "@ubi/state", "@ubi/forms"] {
        p.ubi(&["add", name]);
    }
    fs::write(
        p.0.join("main.ubi"),
        r#"
import { navigate, current, back } from "@ubi/router";
import { history, commit, undo, redo, value } from "@ubi/state";
import { textField, FieldError } from "@ubi/forms";

export fn test_router() bool {
    let stack = navigate(["home"], "edit")
    let empty: List<string> = []
    current(stack) == Option.Some("edit") and current(back(back(stack))) == Option.Some("home")
        and current(back(empty)) == Option.None
}
export fn test_state() bool {
    let edited = commit(history(1), 2)
    let before = undo(edited)
    value(undo(before)) == Option.Some(1) and value(redo(before)) == Option.Some(2)
        and value(redo(commit(before, 3))) == Option.Some(3)
}
export fn test_forms() bool {
    textField("  hi  ", 2, 2) == Result.Ok("hi")
        and textField(" ", 1, 4) == Result.Err(FieldError.Required)
        and textField("a", 2, 4) == Result.Err(FieldError.TooShort(2))
        and textField("abc", 1, 2) == Result.Err(FieldError.TooLong(2))
        and textField("ok", 3, 1) == Result.Err(FieldError.InvalidBounds)
}
export fn main() bool = test_router() and test_state() and test_forms()
"#,
    )
    .unwrap();
    p.ubi(&["test", "main.ubi"]);
    assert_eq!(
        String::from_utf8(p.ubi(&["run", "main.ubi"]))
            .unwrap()
            .trim(),
        "true"
    );
}
