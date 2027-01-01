import assert from "node:assert/strict";
import {spawn, spawnSync} from "node:child_process";
import {once} from "node:events";
import {mkdirSync, writeFileSync} from "node:fs";
import {createInterface} from "node:readline";

const ubi = process.argv[2];
async function serve(args, test) {
  const child = spawn(ubi, ["serve", "--port", "0", ...args], {stdio: ["ignore", "pipe", "inherit"]});
  const closed = once(child, "close");
  const timer = setTimeout(() => child.kill(), 15000);
  try {
    const output = createInterface({input: child.stdout});
    const [line] = await Promise.race([once(output, "line"), closed]);
    assert.match(line, /^Ubi listening on http:\/\/127\.0\.0\.1:\d+\/$/);
    const url = line.split(" ").at(-1);
    await test(async (path, status, init, inspect) => {
      const response = await fetch(url + path, {...init, signal: AbortSignal.timeout(5000)});
      const body = await response.text();
      assert.equal(response.status, status, path + " " + body.slice(0, 100));
      inspect?.(response.headers);
      return body && response.headers.get("content-type").startsWith("application/json")
        ? JSON.parse(body) : body;
    }, url);
  } finally {
    clearTimeout(timer);
    child.kill();
    await closed;
  }
}

const db = ["--db", "tasks.sqlite"];
const task = {title: "Publish λ", done: false};
await serve(db, async request => {
  assert.equal(await request("health", 200), "ok");
  await request("tasks/", 404);
  const allow = methods => headers => assert.equal(headers.get("allow"), methods);
  await request("tasks/a", 405, {method: "POST"}, allow("GET, PUT, DELETE"));
  await request("health", 405, {method: "POST"}, allow("GET"));
  await request("missing", 404, {method: "POST"}, allow(null));
  await request("tasks/a", 400, {method: "PUT", body: '{"title":1}'});
  await request("tasks/a", 413, {method: "PUT", body: "x".repeat(1048577)});
  await request("tasks/a", 413, {method: "PUT", duplex: "half", body: (async function* () {
    yield Buffer.alloc(1048576);
    yield Buffer.from("a");
  })()});
  // The refusal must arrive even while the client is still sending.
  for (let i = 0; i < 20; i++) {
    await request("tasks/a", 413, {method: "PUT", body: "x".repeat(4194304)});
  }
  await request("tasks/a", 403, {method: "DELETE", headers: {Origin: "https://example.org"}});
  assert.deepEqual(await request("tasks/a", 200, {method: "PUT", body: JSON.stringify(task)}), task);
});
await serve(db, async request => {
  assert.deepEqual(await request("tasks/a", 200), task);
  assert.equal(await request("tasks/a", 204, {method: "DELETE"}), "");
  await request("tasks/a", 404);
});
writeFileSync("echo.ubi", `
import { Request, Response, text } from "@ubi/server";
export fn handle(req: Request) -> Response {
    if (req.path == "/bad") { return text(999, "internal"); };
    text(200, (mapGet(req.query, "q") ?? "") + (mapGet(req.headers, "x-test") ?? "") + req.body)
}`);
await serve(["echo.ubi"], async request => {
  await request("bad", 500);
  await request("%zz", 400);
  await request("", 400, {method: "POST", body: Buffer.from([255])});
  assert.equal(await request("?q=a&q=hi+there", 200, {
    method: "POST", headers: {"X-Test": "!"}, body: "λ"
  }), "hi there!λ");
});
writeFileSync("bad.ubi", "export fn handle() -> int { 0 }");
const invalid = spawnSync(ubi, ["serve", "bad.ubi"], {encoding: "utf8", timeout: 5000});
assert.equal(invalid.status, 2);
assert.match(invalid.stderr, /serve expects export fn handle/);

function cli(...args) {
  const result = spawnSync(ubi, args, {encoding:"utf8", timeout:10000});
  assert.equal(result.status, 0, result.stderr);
}
mkdirSync("current");
process.chdir("current");
cli("add", "@ubi/server");
writeFileSync("routes.ubi", `
import { Request, Response, Route, endpoint, text, Issue, requireField, invalid, header, cookie, redirect } from "@ubi/server";
export fn routes() -> List<Route> {
    [endpoint("GET", "/users/:id", "user"), endpoint("POST", "/users", "user"),
     endpoint("GET", "/items/:id", "item"), endpoint("POST", "/items", "create"),
     endpoint("WS", "/chat", "echo")]
}
export fn echo(req: Request) -> Response {
    text(200, "Hello " + req.body)
}
export fn middleware() -> List<string> { ["guard", "decorate"] }
export fn guard(req: Request) -> Option<Response> {
    if (req.path == "/users/private") { Option.Some(text(403, "Denied")) } else { Option.None }
}
export fn decorate(reply: Response) -> Response { reply.header("X-App", "Ubi") }
export record Input { name: string, count: int }
export fn create(req: Request, body: Input) -> Response {
    let empty: List<Issue> = [];
    let issues = empty.requireField(trim(body.name) != "", "name", "Required")
        .requireField(body.count > 0, "count", "Must be positive");
    if (length(issues) > 0) { return invalid(issues); };
    text(201, body.name + ":" + toString(body.count))
}
export fn item(req: Request, id: int, active: Option<bool>) -> Response {
    text(200, toString(id) + ":" + toString(active ?? false))
}
export fn user(req: Request) -> Response {
    if (req.path == "/users/me") { return redirect("/users/1").cookie("pref","dark").header("X-Page","1"); };
    if (req.path == "/users/bad") { return text(200,"").header("X-Test","abc\\r\\nInjected: no"); };
    text(200, mapGet(req.params, "id") ?? "new")
}`);
await serve(["routes.ubi"], async (request,url) => {
  const ws = new WebSocket(url.replace("http:", "ws:") + "chat");
  await once(ws,"open");
  for(const name of ["Sam","λ"]) {
    const message = once(ws,"message");
    ws.send(name);
    assert.equal((await message)[0].data, "Hello " + name);
  }
  ws.close();
  assert.equal(await request("users/Sam%20Lee", 200), "Sam Lee");
  await request("users/me",303,{redirect:"manual"},h=>{
    assert.equal(h.get("location"),"/users/1");
    assert.equal(h.get("x-page"),"1");
    assert.match(h.get("set-cookie"),/^pref=dark; .*HttpOnly; SameSite=Lax; Secure$/);
  });
  await request("users/bad",500);
  assert.equal(await request("users/private",403,{},h=>assert.equal(h.get("x-app"),"Ubi")),"Denied");
  await request("users/public",200,{},h=>assert.equal(h.get("x-app"),"Ubi"));
  assert.equal(await request("users", 200, {method:"POST"}), "new");
  await request("users/1", 405, {method:"DELETE"}, h => assert.equal(h.get("allow"), "GET"));
  await request("other", 404);
  assert.equal(await request("items/42?id=2&active=true", 200), "42:true");
  assert.equal(await request("items/0", 200), "0:false");
  await request("items/2147483648", 400);
  assert.equal((await request("items/1?active=no", 400)).issues[0].field, "active");
  const post = body => ({method:"POST", headers:{"content-type":"application/json; charset=utf-8"},body});
  assert.equal(await request("items",201,post('{"name":"λ","count":2}')), "λ:2");
  await request("items",400,post("{"));
  assert.deepEqual((await request("items",422,post('{"name":"","count":0}'))).issues,
    [{field:"name",message:"Required"},{field:"count",message:"Must be positive"}]);
  await request("items",400,post('{"name":"λ","count":false}'));
  await request("items",415,{method:"POST",body:"{}"});
});
const site = "https://app.example";
const draining=spawn(ubi,["serve","routes.ubi","--port","0","--shutdown-stdin"],{stdio:["pipe","pipe","inherit"]});
const exited=once(draining,"close");
const timeout=setTimeout(()=>draining.kill(),10000);
try {
  const [line]=await Promise.race([once(createInterface({input:draining.stdout}),"line"),exited]);
  const ws=new WebSocket(line.split(" ").at(-1).replace("http:","ws:")+"chat");
  await once(ws,"open");
  const closed=once(ws,"close");
  draining.stdin.end();
  assert.equal((await closed)[0].code,1001);
  assert.equal((await exited)[0],0);
} finally {
  clearTimeout(timeout);
  draining.kill();
}
await serve(["routes.ubi","--allow-origin",site,"--max-body","4"],async request=>{
  const allowed = h => assert.equal(h.get("access-control-allow-origin"),site);
  await request("users",204,{method:"OPTIONS",headers:{Origin:site,"Access-Control-Request-Method":"POST"}},allowed);
  await request("users",200,{method:"POST",headers:{Origin:site},body:"1234"},allowed);
  await request("users",413,{method:"POST",headers:{Origin:site},body:"12345"},allowed);
  await request("users",403,{method:"POST",headers:{Origin:site+".invalid"}});
});
writeFileSync("faults.ubi", `
import { Request, Response, Route, endpoint, text } from "@ubi/server";
export fn routes() -> List<Route> {
    [endpoint("POST", "/partial", "partial"), endpoint("POST", "/rejected", "rejected"),
     endpoint("GET", "/read", "read"), endpoint("GET", "/slow", "slow"), endpoint("GET", "/ping", "ping"),
     endpoint("POST", "/spin", "spin")]
}
export fn ping(req: Request) -> Response { text(200, "ok") }
export fn slow(req: Request) -> Response {
    var n = 0;
    while (true) { n = (n + 1) % 1000; };
    text(200, toString(n))
}
export fn spin(req: Request, store: Storage) -> Response effects(storage) {
    let saved = storageSet(store, "a", "spinning");
    while (true) {};
    text(200, "never")
}
export fn partial(req: Request, store: Storage) -> Response effects(storage) {
    let saved = storageSet(store, "a", "debited");
    let zero = 0;
    text(200, toString(1 / zero))
}
export fn rejected(req: Request, store: Storage) -> Response effects(storage) {
    let saved = storageSet(store, "a", "kept");
    text(422, "no")
}
export fn read(req: Request, store: Storage) -> Response effects(storage) {
    match (storageGet(store, "a")) { Result.Ok(v) => text(200, v ?? "none"), Result.Err(_) => text(500, "err") }
}`);
await serve(["faults.ubi", "--max-steps", "1000000"], async request => {
  // A faulting handler keeps none of its writes, and the next request still works.
  await request("partial", 500, {method: "POST"});
  assert.equal(await request("read", 200), "none");
  await request("rejected", 422, {method: "POST"});
  await request("partial", 500, {method: "POST"});
  assert.equal(await request("read", 200), "kept");
  // A runaway storage handler is stopped, rolled back and does not block storage.
  await request("spin", 500, {method: "POST"});
  assert.equal(await request("read", 200), "kept");
});
// Two servers can share one file. A handler reads, decides and saves before
// the other server's handler reads, so a seat is never lost or sold twice.
writeFileSync("seats.ubi", `
import { Request, Response, text } from "@ubi/server";
export fn handle(req: Request, store: Storage) -> Response effects(storage) {
    match (storageGet(store, req.path)) {
        Result.Err(_) => text(500, "read"),
        Result.Ok(Option.Some(_)) => text(409, "taken"),
        Result.Ok(Option.None) => match (storageSet(store, req.path, req.body)) {
            Result.Ok(_) => text(201, "yours"), Result.Err(_) => text(500, "write")
        }
    }
}`);
const seats = ["seats.ubi", "--db", "seats.sqlite"];
const urls = [];
await serve(seats, (_, first) => serve(seats, async (_, second) => {
  urls.push(first, second);
  for (let seat = 0; seat < 20; seat++) {
    const replies = await Promise.all(urls.map(url => fetch(url + "seat" + seat,
      {method: "PUT", body: "me", signal: AbortSignal.timeout(10000)})));
    assert.deepEqual(replies.map(r => r.status).sort(), [201, 409], "seat " + seat);
  }
}));
// The slow handler runs until its budget ends. Other requests finish first.
// Its budget is large so a busy machine can't finish it during the wait.
await serve(["faults.ubi", "--max-steps", "20000000"], async request => {
  let slowDone = false;
  const slow = request("slow", 500).then(() => { slowDone = true; });
  await new Promise(resolve => setTimeout(resolve, 20));
  assert.equal(await request("ping", 200), "ok");
  assert.equal(slowDone, false);
  await slow;
});
