# Build an HTTP API in Ubi

Use a CLI built from this checkout and Node.js 22.23.4 or newer.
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
resolve from your current working directory. Node may warn that SQLite is experimental.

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
  Handle HTTP methods explicitly. Use `json(status, value)` or `text(status, body)`.
- This preview runs compiled JavaScript on Node's HTTP server, bound to
  `127.0.0.1`. It rejects foreign Host and Origin headers. Any local process
  can access it. Keep it local. It provides no authentication or TLS.
