# Build an HTTP API in Ubi

Use a CLI built from this checkout. The Rust host runs Ubi handlers with no Node.js dependency.
The starter includes both bundled packages, [the handler](main.ubi) and [route tests](tests/main.ubi).

```sh
ubi new my-api --template api
cd my-api
ubi test
ubi serve --db tasks.sqlite
```

To run the example directly from the repository root, use these commands instead.

```sh
cargo run --bin ubi -- install --root examples/api
cargo run --bin ubi -- serve --root examples/api --db examples/api/tasks.sqlite
```

In a second terminal, try the API. Use `curl.exe` in PowerShell.

```sh
curl http://127.0.0.1:3000/health
curl -i -X PUT http://127.0.0.1:3000/tasks/42 -H 'Content-Type: application/json' -d '{"title":"Ship API","done":false}'
curl http://127.0.0.1:3000/tasks/42
curl -i -X DELETE http://127.0.0.1:3000/tasks/42
```

PUT creates or replaces a task. A malformed record returns 400. GET returns 404
for a missing task. DELETE returns 204. Stop with Ctrl+C and restart after edits.
Without `--db`, storage is in memory and resets on exit. Relative database paths
resolve from your current working directory.

## Create a stateless endpoint

Run `ubi add @ubi/server` in an existing project. Save this as `hello.ubi`,
then run `ubi serve hello.ubi --port 8080`. Open `http://127.0.0.1:8080/?name=Sam`.

```ubi
import { Request, Response, text } from "@ubi/server";

export fn handle(req: Request) -> Response {
    let name = mapGet(req.query, "name") ?? "world";
    text(200, "Hello " + name)
}
```

`ubi serve` defaults to `main.ubi` and port 3000. Port 0 selects a free port.
The exported handler can be synchronous or async. To enable storage, add
`store: Storage` after the request and declare `effects(storage)`.

- Requests expose `method`, decoded `path`, `query` (last value wins), lowercase
  `headers`, and a UTF-8 `body` up to 1 MiB. Encoded slashes in paths are rejected.
- `route(req.path, "/tasks/:id")` returns an optional map of path parameters.
  Give each parameter its own name, as in `/events/:event/bookings/:booking`.
  If a name repeats, the last value wins. A `routes()` table rejects repeats at startup.
  Use `json(status, value)` or `text(status, body)`.
- Check the path before the method. Answer a known path with an unsupported
  method with 405 and an `Allow` header, and keep 404 for unknown paths.
  The starter does this in `notAllowed` (since 0.6; the 0.5 starter sends
  404 for `POST /health` and no `Allow` header).
- The server binds to `127.0.0.1`. Any local process can reach it. It provides
  no authentication or TLS. For external traffic use an appropriately configured
  reverse proxy with an upstream Host matching the loopback address and port.

## Typed routes in @ubi/server 0.2

Save this as `routes.ubi` in the starter and run `ubi serve routes.ubi`.
Old 0.1 lockfiles still restore their original handler API.

```ubi
import { Request, Response, Route, endpoint, json, text, header } from "@ubi/server";

export record Item { title: string }

export fn routes() -> List<Route> {
    [endpoint("GET", "/items/:id", "getItem"),
     endpoint("POST", "/items", "createItem"),
     endpoint("WS", "/echo", "echo")]
}

export fn getItem(req: Request, id: int, details: Option<bool>) -> Response {
    text(200, toString(id) + ":" + toString(details ?? false))
}

export fn createItem(req: Request, body: Item) -> Response {
    json(201, body).header("X-App", "Ubi")
}

export fn echo(req: Request) -> Response { text(200, req.body) }
```

Routes match in declaration order. Put literals before overlapping captures.
If a path matches but its method does not, the server answers 405. Since 0.6
the reply also lists the supported methods in `Allow`.
The server checks handler names at startup. It supplies the request, then
named `int`, `bool` or `string` values (path before query), then an optional
final `Storage` capability. Use `Option<T>` for absent values.
`GET /items/42?details=true` returns `42:true`. A parameter named `body`
decodes JSON. Send `Content-Type: application/json`. Invalid JSON or type
mismatches return 400 and unsupported media types return 415.

- Use `requireField(issues, valid, field, message)` to accumulate a
  `List<Issue>`. Return `invalid(issues)` for a 422 JSON response.
- Use `redirect("/items/42")` for a local 303 and
  `reply.cookie("theme", "dark")` for a Secure, HttpOnly cookie.
- Export a pure `middleware() -> List<string>` of exported function names.
  Guards take a Request and return Option<Response> in list order.
  Some stops dispatch. Response transforms take and return Response in
  reverse order, including for a guard's early response.
- `WS` routes receive one text frame per call as `req.body`. The response
  body becomes the reply. Guards run at upgrade. Idle connections expire
  after 60 seconds. In a native client, import `socketText` and use
  `await socketText(client, "http://127.0.0.1:3000/echo", "hello")` for
  one exchange. Grant the matching HTTP(S) origin. HTTPS selects WSS.
- Use repeated `--allow-origin https://app.example` flags for exact CORS
  origins. Preflight allows Content-Type and Authorization. Use
  `--max-body 65536` to cap HTTP bodies and WebSocket messages in bytes
  (default 1 MiB, maximum 4 MiB). Use `--max-steps N` to change how much work
  one handler or middleware call may do before the request fails with 500
  (default 100,000,000 expressions, statements and calls). Handlers run on
  worker threads. Handlers that take `Storage` run one at a time.
- A body over the limit gets `413`. The server first discards
  the rest of the upload for up to two seconds so the client can read the reply,
  and a body that breaks off partway gets `400`.
- Storage writes made by one handler call are saved together. If the handler
  faults, none of them are kept. Returning an error response is not a fault,
  so earlier writes stay.
- Several servers on one machine can share a `--db` file since 0.6.
  Each handler that takes `Storage` holds SQLite's write lock from start to
  finish, so its reads, decision and writes happen as one step. Others wait up
  to five seconds. After that the server answers 503 with `Retry-After: 1` and
  saves nothing, so the client can send the same request again. Keep these
  handlers short. In 0.5, run one server per file: two can read at the same
  time, and then one fails to write. Do not put the file on a network drive.

## Test handlers with storage

Since 0.6, a test can take a `Storage`. Each one gets its own empty
store in memory, so tests cannot see each other's data or your `--db` file. Call
`handle` as often as you need in one test:

```ubi
import { Request, Response } from "@ubi/server";
import { handle } from "../main.ubi";

fn send(store: Storage, method: string, path: string, body: string) -> Response effects(storage) {
    handle(Request { method: method, path: path, body: body, query: mapEmpty(), headers: mapEmpty(), params: mapEmpty() }, store)
}

export fn test_rejected_tasks_change_nothing(store: Storage) -> bool effects(storage) {
    let rejected = send(store, "PUT", "/tasks/42", "{\"title\":1}");
    let read = send(store, "GET", "/tasks/42", "");
    rejected.status == 400 && read.status == 404
}
```

These tests call your function directly. They do not run routing, middleware or
the rollback after a fault.

## Save records without choosing keys

Since 0.6, `@ubi/storage` can number records for you. `insertJson`
returns the new ID, and `listJson` reads one page, oldest first:

```ubi
import { SavedPage, insertJson, listJson } from "@ubi/storage";

export record Lead { email: string }
fn decodeLead(body: string) -> Option<Lead> { jsonDecode(body) }

export fn add(store: Storage, lead: Lead) -> Result<int, HostError> effects(storage) {
    insertJson(store, "leads", lead)
}
export fn page(store: Storage, after: int) -> Result<SavedPage<Lead>, HostError> effects(storage) {
    listJson(store, "leads", after, 20, decodeLead)
}
```

Start with `after` 0, then pass `next` until it is `None`. Use
`recordKey("leads", id)` with `readJson`, `writeJson` or `storageRemove` for one
record. IDs count up from 1 and are not reused, so they reveal how many records
exist. Check who is asking before you return a list.

To get these functions in a project made with 0.5:

1. Run `ubi remove @ubi/storage`. This keeps the installed files.
2. Move `ubi_modules/@ubi/storage` out of the project, or delete it if you
   haven't edited it.
3. Run `ubi add @ubi/storage`.

## Release build

From your app directory, write one executable. Rust is not required.

```powershell
ubi package --target server --standalone
.\.ubi-dist\server\standalone\ubi-server.exe --port 3000 --db tasks.sqlite
```

To customize the Rust host, use `ubi build main.ubi --backend server --out-dir build`
with a CLI built from a local checkout. It generates a Cargo project instead.

The binary embeds the reachable Ubi sources and the Rust interpreter.
Keep secrets outside source. Stop with Ctrl+C, SIGTERM on Unix, or use
`--shutdown-stdin` and close stdin. The server stops accepting requests,
drains HTTP requests and signals WebSockets to close with code 1001.

To reproduce the release benchmark, install this example's dependencies
from the compiler checkout, then run
`cargo test --release --test server_benchmark -- --ignored --nocapture`.
It alternates 15 measured pairs of 64 sequential loopback requests with
a fresh TCP connection each. The Rust reference uses Axum and in-memory
SQLite. This measures client-observed latency including connection setup.
