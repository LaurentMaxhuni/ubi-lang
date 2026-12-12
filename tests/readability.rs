//! Public SPEC §28 CLI and generated JavaScript checks.
use std::{fs, path::PathBuf, process::Command};

struct Project(PathBuf);

impl Project {
    fn new(name: &str, source: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ubi-readable-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        fs::write(path.join("main.ubi"), source).unwrap();
        Self(path)
    }

    fn ubi(&self, command: &str, code: i32) -> Vec<u8> {
        let out = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&self.0)
            .args([command, "main.ubi"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        if code == 0 {
            out.stdout
        } else {
            out.stderr
        }
    }

    fn node(&self, script: &str) {
        self.ubi("build", 0);
        fs::write(self.0.join("probe.mjs"), script).unwrap();
        let out = Command::new("node")
            .current_dir(&self.0)
            .arg("probe.mjs")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn readable_syntax_round_trips_on_both_backends() {
    let p = Project::new(
        "syntax",
        r#"
type User { name: string }
fn lookup(ok: bool) Result<User, string> {
    let err = "missing"
    if not (ok) { fail (err) }
    Result.Ok(User { name: "Ada" })
}
fn name(ok: bool) Result<string, string> {
    let user = try lookup(ok)
    Result.Ok(user.name)
}
fn legacy(ok: bool) Result<string, string> { Result.Ok(lookup(ok)?.name) }
fn mapped(user: Option<User>) Option<string> { user?.name }
export fn main() int {
    var n = 0
    for x in [1, 2] { n = n + x }
    while n < 4 { n = n + 1 }
    let user = User { name: "Ada" }
    let yes = true or false and 1 / 0 == 0
    let text = f"{{{user.name}}} {n} {yes}"
    let good = try legacy(true) catch err { err }
    let bad = try name(false) catch err { err }
    let present = match (mapped(Option.Some(user))) { Option.Some(s) => s, Option.None => "" }
    let absent = match (mapped(Option.None)) { Option.Some(s) => false, Option.None => true }
    if (absent or false) and good == present and bad == "missing"
        and text == "{Ada} 4 true" and "{n}" != "4" { 42 } else { 0 }
}
"#,
    );
    for _ in 0..2 {
        assert_eq!(p.ubi("run", 0), b"42\n");
        p.node("import {main} from './.ubi-build/main.mjs'; if (main() !== 42) throw Error();");
        p.ubi("fmt", 0);
    }
}

#[test]
fn recovery_requires_matching_types_and_does_not_catch_faults() {
    for source in [
        "fn f() int { fail 1 }",
        "fn f() Result<int, string> { fail 1 }",
        "fn f(r: Result<int, string>) int { try r catch err { err } }",
        "fn f(r: Result<int, string>) Result<int, bool> { Result.Ok(try r) }",
        "fn f(x: Option<int>) Option<int> { x?.name }",
        r#"fn f(x: int) string { f"{x + 1}" }"#,
    ] {
        assert!(!Project::new("invalid", source).ubi("check", 1).is_empty());
    }
    let p = Project::new(
        "fault",
        r#"
fn fault() Result<int, int> { Result.Ok(1 / 0) }
export fn main() int { try fault() catch err { 42 } }
"#,
    );
    assert!(String::from_utf8_lossy(&p.ubi("run", 1)).contains("UBI-R0002"));
    p.node("import {main} from './.ubi-build/main.mjs'; import assert from 'node:assert/strict'; assert.throws(main);");
}

#[test]
fn standard_helpers_and_read_only_hosts() {
    let p = Project::new(
        "helpers",
        r#"
import { validDate, isoDate } from "./date.ubi";
import { regexSearch } from "./pattern.ubi";
import { postJson } from "./net.ubi";
export fn date(y: int) Option<string> { isoDate(y, 2, 29) }
export fn valid(y: int) bool { validDate(y, 1, 1) }
export fn search(pattern: string) Option<bool> { regexSearch("abc123xyz", pattern) }
export async fn send(h: Http) Result<(int, string, string), HostError> effects(http) {
    Result.Ok(await postJson(h, "https://example.test", "{}")?)
}
export fn read(s: Storage, k: string) Result<Option<string>, HostError> effects(storage) { storageGet(s, k) }
export fn write(s: Storage) Result<unit, HostError> effects(storage) { storageSet(s, "key", "bad") }
export async fn save(s: Storage) Result<unit, HostError> effects(storage) { await storageSetAsync(s, "key", "bad") }
"#,
    );
    for lib in ["date", "pattern", "net"] {
        fs::copy(format!("std/{lib}/lib.ubi"), p.0.join(format!("{lib}.ubi"))).unwrap();
    }
    for lib in ["files", "env"] {
        fs::copy(
            format!("std/{lib}/node.mjs"),
            p.0.join(format!("{lib}.mjs")),
        )
        .unwrap();
    }
    p.node(r#"
import assert from "node:assert/strict";
import {resolve} from "node:path";
import {writeFileSync, readFileSync} from "node:fs";
import {createEnvStorage} from "./env.mjs";
import {createFileStorage} from "./files.mjs";
import * as host from "./.ubi-build/.ubi-host.mjs";
import * as app from "./.ubi-build/main.mjs";
assert.equal(app.date(2000).value, "2000-02-29");
assert.equal(app.date(1900).tag, "None");
assert.deepEqual([0,1,9999,10000].map(y => app.valid(y)), [false,true,true,false]);
assert.equal(app.search("\\d+").value, true);
assert.equal(app.search("zzz").value, false);
assert.equal(app.search("*").tag, "None");
const env = {key:"old", secret:"private"};
const cap = createEnvStorage(host.createStorageCapability, ["key","missing"], env);
env.key = "new";
assert.equal(app.read(cap,"key").values[0].value, "old");
assert.equal(app.read(cap,"missing").values[0].tag, "None");
assert.equal(app.read(cap,"secret").tag, "Err");
assert.equal(app.write(cap).tag, "Err");
const key = resolve("note.txt");
writeFileSync(key, "old");
const files = createFileStorage(host.createAsyncStorageCapability, {key}, {readOnly:true});
assert.equal((await app.save(files)).tag, "Err");
assert.equal(readFileSync(key,"utf8"), "old");
let response = {tag:"Ok", values:[[201,"{}","done"]]};
const client = host.createHttpCapability(async () => "", {request:async (method,url,headers,body) => {
    assert.deepEqual([method,url,body], ["POST","https://example.test","{}"]);
    assert.equal(JSON.parse(headers.toLowerCase())["content-type"], "application/json");
    return JSON.stringify(response);
}});
assert.deepEqual(await app.send(client), response);
response = {tag:"Err", values:[{tag:"Failure", values:["offline"]}]};
assert.deepEqual(await app.send(client), response);
"#);
}
