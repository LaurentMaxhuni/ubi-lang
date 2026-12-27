//! Independent SPEC section 27 CLI and generated JavaScript checks.
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Project(PathBuf);

impl Project {
    fn new(name: &str, source: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("ubi-ergonomics-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        fs::write(path.join("main.ubi"), source).unwrap();
        Self(path)
    }

    fn ubi(&self, command: &str, code: i32) -> Output {
        let output = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&self.0)
            .args([command, "main.ubi"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        output
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn short_functions_and_generic_callback_fields_survive_formatting() {
    let p = Project::new(
        "callbacks",
        r#"
type Input { value: int }
interface Mapper<T> { map: fn(T) -> T }
fn twice(x: int) int = x * 2
fn apply<T>(m: Mapper<T>, x: T) -> T = m.map(x);
export fn main() int {
    let type = Input { value: 21 };
    let interface = Mapper { map: twice };
    apply(interface, type.value)
}
"#,
    );
    assert_eq!(p.ubi("run", 0).stdout, b"42\n");
    p.ubi("fmt", 0);
    assert_eq!(p.ubi("run", 0).stdout, b"42\n");
}

#[test]
fn interfaces_require_callbacks_and_joins_require_async_calls() {
    for source in [
        "interface Empty {}",
        "interface Bad<T> { map: fn(T) -> T, value: T }",
        "async fn one() int = 1; async fn bad() (int, int) = await (one(), 2)",
        "async fn one() int = 1; async fn bad() List<int> = await [one(), 2]",
        "async fn bad() List<int> = await []",
        "async fn one() int = 1; async fn two() bool = true; async fn bad() List<int> = await [one(), two()]",
        "async fn bad(h: Http) List<Result<string, HostError>> = await [httpGet(h, \"url\")]",
        "async fn one() int = 1; fn bad() List<int> = await [one()]",
    ] {
        let p = Project::new("invalid", source);
        assert!(!p.ubi("check", 1).stderr.is_empty(), "{source}");
    }
}

#[test]
fn joined_calls_overlap_and_return_in_source_order() {
    let p = Project::new(
        "join",
        r#"
async fn answer() int = 42
export async fn batch(h: Http) List<Result<string, HostError>> effects(http) {
    await [httpGet(h, "https://example.test/a"), httpGet(h, "https://example.test/b")]
}
export async fn pair(h: Http) (Result<string, HostError>, int, Result<string, HostError>) effects(http) {
    await (httpGet(h, "https://example.test/a"), answer(), httpGet(h, "https://example.test/b"))
}
"#,
    );
    p.ubi("build", 0);
    fs::write(
        p.0.join("probe.mjs"),
        r#"
import assert from "node:assert/strict";
import {pair, batch} from "./.ubi-build/main.mjs";
import {createHttpCapability} from "./.ubi-build/.ubi-host.mjs";
const ok = value => ({tag:"Ok", values:[value]});
const events = [];
let release;
const gate = new Promise(resolve => { release = resolve; });
const host = createHttpCapability(async url => {
    const key = url.at(-1);
    events.push(key);
    if (key === "a") await gate;
    else release();
    events.push("done " + key);
    return JSON.stringify(ok(key));
});
assert.deepEqual(await pair(host), [ok("a"), 42, ok("b")]);
assert.deepEqual(events, ["a", "b", "done b", "done a"]);
events.length = 0;
let finish;
const blocked = new Promise(resolve => { finish = resolve; });
const controller = new AbortController();
const client = createHttpCapability(async url => {
    events.push(url.at(-1));
    if (url.endsWith("/a")) await blocked;
    return JSON.stringify(ok(url.at(-1)));
}, {signal: controller.signal});
const pending = batch(client);
await new Promise(resolve => setImmediate(resolve));
assert.deepEqual(events, ["a", "b"]);
controller.abort();
const results = await pending;
finish();
assert.equal(results[0].values[0].tag, "Cancelled");
assert.deepEqual(results[1], ok("b"));
assert.ok(Object.isFrozen(results));
"#,
    )
    .unwrap();
    let output = Command::new("node")
        .current_dir(&p.0)
        .arg("probe.mjs")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}
