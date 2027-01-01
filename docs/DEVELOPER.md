# Building and testing Ubi projects

Build with `cargo build --locked`. In PowerShell at the repository root, add
the debug directory to the current shell and try the sample.

```powershell
$env:Path = "$PWD\target\debug;$env:Path"
ubi test --root examples/developer
ubi build lib.ubi --root examples/developer
node examples/developer/loopback.mjs
```

The last command runs a local HTTP server, sends a typed item through the
compiled Ubi code and prints the 201 response and decoded item. It closes
the server on exit. The sample uses Node 22.

## Tests

`ubi test` runs exported functions starting with `test_` in `tests/main.ubi`.
Use `ubi test path/to/suite.ubi` to select another module. Import helpers or
application functions with ordinary relative imports. Imported tests do not
run automatically. Run one exported test with `ubi test --function test_leap_day`.
The name must match exactly. A missing test exits 1.

```ubi
export fn test_leap_day() -> bool {
    daysInMonth(2024, 2) == 29
}
```

In 0.6 development, a test can also take a `Storage` and declare
`effects(storage)`. It gets its own empty store in memory. See
[Test handlers with storage](../examples/api/README.md#test-handlers-with-storage).

Each test must be synchronous, pure, non-generic and take no arguments.
The interpreter applies its [limits](REFERENCE.md#limits) per test and continues after a
fault. Use `--json` for machine-readable outcomes. Compilation errors use the
compiler diagnostic format. Exit 0 means all tests passed, 1 means test or
compile failure (including no tests), and 2 means an operational error.

### Narrow a test run

Run the following commands from the repository root with the current CLI.

```sh
ubi test patterns/tests.ubi --root ubi-ui --list
ubi test patterns/tests.ubi --root ubi-ui --filter retry --list --json
ubi test patterns/tests.ubi --root ubi-ui --filter retry --fail-fast
ubi test patterns/tests.ubi --root ubi-ui --function test_retry
```

`--list` checks the module and prints exported test names in declaration
order without running their bodies. The second command returns
`{"tests":["test_retry"]}`. Discovery can include invalid test signatures,
which fail when run.

`--filter` matches a case-sensitive substring. Use either a filter or an
exact function name. An empty selection exits 1, including in list mode.
`--fail-fast` stops on the first failed case and reports only executed
tests. Combining it with `--list` exits 2.

## Packages and generators

`ubi new NAME` and `ubi init NAME` default to
[`universal`](universal-starter.md). Write the shared UI and logic in
`src/counter.ubi`. On 0.3, specify `--template universal`.

Choose a starter with `ubi new NAME --template KIND`.

| Template | What you get |
| --- | --- |
| `universal` | Shared Ubi UI for desktop, web and mobile previews. It also packages for web. Mobile packaging still requires separate host files. |
| [`desktop`](REFERENCE.md#start-a-desktop-app) | Ubi counter with the bundled UI package. |
| `api` | Ubi HTTP API with server and storage packages. |
| `library` | Ubi library with tests and a package manifest. |
| `cli` | Ubi entry point and a Node launcher in `cli/run.mjs`. |
| `app` | Task list with editable browser, CLI and Capacitor hosts. |
| `mobile` | Task list with browser and Capacitor hosts. |

The library starter includes
a manifest, a pure function, tests and a generator. Try both sides from an
empty directory with the freshly built CLI on PATH.

```powershell
ubi new math --template library
ubi test --root math
ubi new demo --template cli
ubi add @local/math ../math --root demo
ubi generate math-test --dry-run --root demo
ubi generate math-test --root demo
ubi test tests/example.ubi --root demo
```

The generator writes a normal test you can edit. It runs only when requested.
Use `ubi search` for bundled names and `ubi search date` to filter. The CLI
includes offline packages such as the following. A scoped import works from any project directory.

| Package | What it provides |
| --- | --- |
| `@ubi/ui` | Component functions backed by the existing Ubi UI source library |
| `@ubi/router` | Typed screen stacks with `navigate`, `current` and root-preserving `back` |
| `@ubi/web` | [Static pages and HTML helpers](REFERENCE.md#web-pages) |
| `@ubi/state` | Immutable snapshot history with `history`, `commit`, `value`, `undo` and `redo` |
| `@ubi/forms` | `textField(raw, minimum, maximum)` returns trimmed text or a typed field error |
| `@ubi/date` | Calendar validation and ISO dates |
| `@ubi/http` | Typed `getJson` and `sendJson`, response decoding and the original raw `postJson` |
| `@ubi/storage` | Typed synchronous and asynchronous JSON storage with explicit capabilities |
| `@ubi/pattern` | Pattern matching and search |

Run these commands in an app to generate a standalone UI example.

```powershell
ubi add @ubi/ui
ubi generate counter
ubi test tests/counter.ubi
ubi build src/counter.ubi
```

The generator leaves your app entry untouched. The example imports components
from `@ubi/ui` and shared types from `../ubi_modules/@ubi/ui/core.ubi`.
Rendering requires a UI host. Keep screen stacks and history in your model.
The app handles URL changes, rendering, and history limits.

For example, import the date helper in a test module.

```ubi
import { validDate } from "@ubi/date";

export fn test_calendar() bool = validDate(2024, 2, 29)
```

For an editable copy, run `ubi add @ubi/date --source`. Import it from
`./vendor/@ubi/date/lib.ubi` in `src/main.ubi`. This writes to `src/vendor`
without recording a package or its generators. Commit these copies as source.
For managed dependencies commit `ubi.lock.json`, review changes to sources
and recipes, and run `ubi install` after checkout. Restore checks the original
source, including exact versions and file hashes. A newer CLI keeps the released
source of a bundled utility package that has changed, so existing locks still
restore it. In 0.3.0 and earlier, a different CLI with changed bundled source can
fail that check. `ubi remove` leaves files in place.

### Authoring packages

Example `ubi.package.json` beside `lib.ubi`, with an optional dependency
and a generator that creates a consumer test.

```json
{
  "name": "@demo/calendar",
  "version": "0.1.0",
  "exports": "lib.ubi",
  "dependencies": { "@ubi/date": "0.1.0" },
  "generators": {
    "calendar-test": {
      "tests/calendar.ubi": "import { validDate } from \"@ubi/date\";\nexport fn test_date() bool = validDate(2024, 2, 29)\n"
    }
  }
}
```

Add dependencies first in both the author and consumer projects. Versions
are exact numeric triples. One version per name is supported. Use named exports
in `lib.ubi` and relative imports for internal modules. Generator names must
be unique among installed packages. Each generator maps new `src/` or `tests/`
paths to literal Ubi source. Review the manifest before generating. Preview
lists destinations and checks for conflicts. Run `ubi check` or `ubi test`
on the output. No template scripts execute.

### Git and local publishing

For a package at a Git repository root, supply a full commit ID. For example,
given a sibling Git repository named `math` containing the committed library:

```powershell
$commit = git -C ../math rev-parse HEAD
ubi add @local/math "git+../math#$commit"
```

For public HTTPS repositories use `git+https://HOST/OWNER/REPO.git#COMMIT`.
Git must be installed. Restore fetches again. Branches, tags, credentials
in URLs, SSH and submodules are unsupported. Only use trusted repositories.

For a local registry, start in the directory containing `math` above.

```powershell
$env:UBI_REGISTRY = (New-Item -ItemType Directory registry).FullName
ubi publish --root math
ubi search math
ubi new consumer --template cli
ubi add @local/math@0.1.0 --root consumer
ubi generate math-test --root consumer
ubi test tests/example.ubi --root consumer
```

`UBI_REGISTRY` selects an existing absolute directory. Each release is a
create-only JSON file containing the manifest and reachable Ubi sources.
Tests, credentials, native hosts and arbitrary project files are excluded
unless included in source or the manifest. Review both before sharing.
Use a trusted directory and configure it on every restoring machine. No
hosted service, account system, signing or version ranges are provided.

## Local source dependencies

From the repository root, try the [pattern library](../std/pattern/lib.ubi)
in a new directory next to `std`.

```powershell
ubi new sample
cd sample
ubi add pattern ../std/pattern
ubi list
ubi install
```

In `tests/main.ubi`, place the import with the other imports and append the test.

```ubi
import { regexMatch } from "../ubi_modules/pattern/lib.ubi";

export fn test_invoice() -> bool {
    regexMatch("INV-830", "INV-\\d+") == Option.Some(true)
}
```

`ubi add NAME PATH` checks the library's `lib.ubi` and reachable imports.
It copies their bytes into `ubi_modules/NAME` and records the directory and
per-file SHA-256 revisions in `ubi.lock.json`. Paths are relative to the project
root unless absolute. Commit the lock and keep the local library accessible
at the same relative path on other machines. Run `ubi install` to restore
missing files and verify the source pins before building. Builds read the
ordinary installed files directly. An install may leave newly created files
if interrupted. Conflicting files are never overwritten.

`ubi remove NAME` removes the lock entry only. Review any local edits and move
the installed directory aside before adding a different revision. Local path installs
work offline and do not run scripts.
Use `ubi package` separately to distribute an application.

## Portable helpers

- `asciiLower` and `asciiUpper` convert ASCII letters. `reverseString` and
  `indexOf` operate on Unicode scalars. A missing substring gives -1.
- `sortedInts` sorts integers ascending and `reverseList` reverses a list.
  Both return new lists.
- `isLeapYear` and `daysInMonth` use Gregorian rules. Months are 1–12.
- `regexMatch` matches the entire string with literals, escapes, dot, ASCII
  digit class `\d` and postfix `?`, `+`, `*`. It returns None for unsupported
  syntax, patterns over 64 scalars or text over 256 scalars.

## Typed JSON and requests

See [lib.ubi](../examples/developer/lib.ubi) and the
[Node host](../examples/developer/loopback.mjs) for working code.
`jsonDecode(text)` uses the surrounding concrete `Option<T>` type. In 0.6
development, `let task: Task = jsonDecode(text)?` also works in a function that
returns an `Option`. An
incompatible shape or malformed input returns None. Records require exactly
the declared fields. Lists and tuples use arrays. Maps use arrays of key/value
pairs. Options and enums use the tagged host representation in
[SPEC.md](../SPEC.md). `jsonEncode(value)` returns `Option<string>`.
Both directions enforce resource limits, including 4 MiB of JSON text.

### Read one field from a changing response

Use `jsonDecodeAt` when you know the type of a field but the surrounding
response may change. For example, given `{"users":[{"name":"Jo","age":28}]}`,
this function returns `Option.Some("Jo")` when called with `"name"`.

```ubi
fn firstUserField(body: string, field: string) -> Option<string> {
    jsonDecodeAt(body, ["users", "0", field])
}
```

Each path segment is a literal key or a zero-based array index. Use `"0"`
for the first element. An empty path reads the whole document. Missing
fields, malformed JSON and type mismatches return `Option.None`, so asking
for `"age"` here returns `None`. The decoder checks the entire document on
each call. Use `jsonDecode` for a known record you need in full.

`await httpRequest(client, method, url, headersJson, body)` requires an
`Http` capability and `effects(http)`. It returns a Result containing a
tuple of status, response headers encoded as JSON, and response text.
Handle non-2xx status codes explicitly. The optional Fetch adapter accepts
GET, HEAD, POST, PUT, PATCH, DELETE and OPTIONS. GET and HEAD need an empty body.
Headers are a JSON object with string values. Construct the capability in
trusted host code with `createFetchCapability({origins, timeoutMs, maxBytes, signal})`
from the generated `.ubi-host.mjs`. Supply exact HTTP(S) origins including
non-default ports. Defaults are 10 seconds and 4 MiB. Redirects and ambient
credentials are disabled. Existing `createHttpCapability(get)` hosts can add a
`request` callback in the second argument to support more methods.

## Typed HTTP and storage

From a checkout, build the CLI and put it on PATH. Use a Node version with
`node:sqlite` enabled. The example was tested on Node 22.23.4, which marks
that module experimental.

```sh
cd examples/typed-app
ubi install
ubi build main.ubi
node run.mjs
ubi build main.ubi --backend rust
```

The [Ubi module](../examples/typed-app/main.ubi) validates a task list,
stores successful responses and counts open tasks. Its [Node host](../examples/typed-app/run.mjs)
starts a loopback HTTP server and opens an in-memory SQLite database. Expect
one open task and two cached records. The final command emits Rust source.
Supply Rust host callbacks to run the same module outside Node.

In a new project run `ubi add @ubi/http` and `ubi add @ubi/storage`.
New HTTP installs use 0.2.0. Existing 0.1.0 locks restore the original
`postJson` source. Both packages work offline at install time.

```ubi
import { getJson, HttpError } from "@ubi/http";
import { saveJson } from "@ubi/storage";

export record Task { id: int, title: string, done: bool }

fn decodeTasks(body: string) -> Option<List<Task>> { jsonDecode(body) }

export async fn fetchTasks(client: Http, url: string) -> Result<List<Task>, HttpError> effects(http) {
    await getJson(client, url, decodeTasks)
}

export async fn saveTasks(store: Storage, tasks: List<Task>) -> Result<unit, HostError> effects(storage) {
    await saveJson(store, "tasks", tasks)
}
```

The decoder supplies a concrete schema. `sendJson(client, method, url, value, decoder)`
can use a different type for the request and response. Only 2xx responses
reach the decoder. Handle `HttpError.Status(code)`, `InvalidBody`, `Encode`
and `Transport(error)` separately. Transport preserves the original host
error, including cancellation. For a response without a JSON body use
`httpRequest` directly or pass a decoder that accepts empty text.

`insertJson` and `listJson` number and page through records (0.6 development).
See the [API guide](../examples/api/README.md#save-records-without-choosing-keys).
`readJson` and `writeJson` use synchronous Storage. `loadJson` and
`saveJson` use asynchronous Storage. Reads return `Ok(None)` for missing
keys and a decode error for values that fail the supplied decoder. Writes
encode before calling the host. Use a new key for incompatible schemas.

The [SQLite adapter](../std/storage/sqlite.mjs) takes the generated
`createStorageCapability` factory, a host-owned `DatabaseSync`, a namespace
and optional `{readOnly: true}`. Writable hosts create the `ubi_storage`
table. Read-only hosts require an existing table. Keys and values are bound
as UTF-8 bytes, each limited to 4 MiB. Ubi can read, replace and remove
entries in its namespace. The host owns connection lifetime and SQL. This
adapter runs synchronously, so keep large operations off a UI thread.
For async Ubi code, pass `createAsyncStorageCapability` to
`createAsyncSqliteStorage` with the same database and scope. The optional
`signal` cancels before dispatch. The SQLite call itself remains synchronous.

For generated Rust, include [sqlite.rs](../std/storage/sqlite.rs) alongside
`mod api` and add `rusqlite = "0.41"` to the host. Pass
`sqlite_storage(connection, "tasks", false)?` as a Storage argument.
It owns the connection and uses the same table and byte limits as Node.
Both sync and async calls run on the calling thread. See the
[native check](../tests/fixtures/storage_native.rs) after building typed-app
with `--backend rust`.

In browsers, import `openStorageDatabase` and `createIndexedDBStorage` from
[indexeddb.mjs](../std/storage/indexeddb.mjs). Use a dedicated database.
Pass `createIndexedDBStorage(createAsyncStorageCapability, db, "tasks")`
to Ubi's async storage functions. Writes resolve after commit. The host
closes the database. Storage is local to the browser origin.

## Scheduled jobs

Import `sleep(ms, signal)` and `runJob` from [jobs.mjs](../std/background/jobs.mjs)
in a Node or browser host. For example, `await runJob(refresh, {signal,
intervalMs: 60000, retries: 2, retryIf: r => r.tag === "Err"})` calls
`refresh(signal)` immediately, then waits a minute after each success.
Forward the signal into your HTTP capability. Use `delayMs` for a delayed
start, `retryMs` for retry spacing (default 1000), and omit `intervalMs`
for a single job. Only retry safe operations. Exhaustion returns the last
result. Exceptions and cancellation reject the job. Closing the host stops
all jobs. Browsers can throttle timers in inactive tabs.

## Node file storage

Use [the file adapter](../std/files/node.mjs) in a Node host. Pass the
factory from the same generated host module as the compiled app.

```js
import { resolve } from "node:path";
import { createFileStorage } from "./std/files/node.mjs";
import { createAsyncStorageCapability } from "./.ubi-build/.ubi-host.mjs";

const storage = createFileStorage(createAsyncStorageCapability, {
  notes: resolve("notes.txt")
});
```

Pass `storage` to an async Ubi function with `effects(storage)` and use
`await storageGetAsync(storage, "notes")` or
`await storageSetAsync(storage, "notes", text)`. Only the host selects paths.
Use trusted parent directories. Missing files return Ok(None). Writes
replace a file atomically. Deletion is disabled. The adapter accepts up to
4 MiB of UTF-8 data per file.

## Editor

[Build or install the VS Code extension](../editors/vscode/README.md) and
set `ubi.serverPath` to your executable. Other editors can launch `ubi lsp`
over stdio. The server checks open buffers, reports diagnostics and offers
formatting, completion, hover and definition navigation. Navigation uses
lexical declarations and imports, so it cannot infer all expression types.

## Short functions and interfaces

```ubi
type Input { value: int }
interface Mapper<T> { map: fn(T) -> T }

fn twice(x: int) int = x * 2
fn apply<T>(m: Mapper<T>, x: T) T = m.map(x)

export fn main() int {
    let input = Input { value: 21 };
    let mapper = Mapper { map: twice };
    apply(mapper, input.value)
}
```

This returns 42. Construct an interface explicitly with pure functions.
The compiler checks the callback signatures and infers T. Existing record,
arrow and block syntax still works. Exported functions still need result types.

## Waiting for independent calls

```ubi
async fn number() int = 42
async fn label() string = "ready"
export async fn both() (int, string) = await (number(), label())
```

Generated JavaScript overlaps async work and returns results in the written
order. All calls settle before the first thrown fault in source order escapes.
Each Result stays available for separate handling. Use separate awaits for
dependent operations. Interpreter fixtures run sequentially.

Use a list when each call returns the same type.

```ubi
export async fn fetchBoth(client: Http, a: string, b: string) -> List<Result<string, HostError>> effects(http) {
    await [httpGet(client, a), httpGet(client, b)]
}
```

The first result belongs to `a`, even if `b` finishes first. A cancelled
request returns its own `HostError.Cancelled`. Completed results stay
available. The list literal must contain at least one direct async call
and every element must be a direct async call. JavaScript and generated
Rust can overlap the calls. The interpreter can overlap two direct HTTP
requests on a shared client when the host supplies paired dispatch.

In VS Code, open Outline or press Ctrl+Shift+O to jump to a declaration.
The language server uses the open buffer, including unsaved changes.

## Readable control flow

```ubi
type User { name: string, active: bool }

fn greeting(user: User) Result<string, string> {
    if not user.active { fail "Account inactive" }
    Result.Ok(f"Welcome, {user.name}!")
}

export fn main() string {
    var count = 0
    for n in [1, 2, 3] {
        if n > 1 and n < 4 { count = count + 1 }
    }
    let user = User { name: "Ada", active: count == 2 }
    try greeting(user) catch reason { f"Unavailable: {reason}" }
}
```

This returns "Welcome, Ada!". Use `var` for reassignment and `let` otherwise.
Semicolons still separate statements on one line. Operators and calls can
continue onto the next line. A final expression supplies the block value.
Use `not (a or b)` with a space. The adjacent spelling `not(x)` calls a
function named not. In f strings, interpolate a name or field path of type
string, int or bool. Put any other expression in parentheses. In 0.6
development it may contain quotes, as in `f"{(join(names, ", "))}"`. Write
`{{` and `}}` for literal braces.

Use `try operation()` or `operation()?` to return an error to the caller.
The enclosing function must return Result with the same error type.
`await operation()?` waits before propagating. A catch block handles an Err
locally and must produce the same type as the Ok payload. Runtime faults still
stop execution. For `user: Option<User>`, `user?.name` yields Option<string>.
For a Result, the same spelling propagates the error and selects the field.

Use `let n = parseInt(text)?` or `let n = try parseInt(text)` inside a named
function returning Option. Both forms return None immediately on bad input.
Use `match` to convert between Option and Result explicitly.

## Standard packages and host settings

Install a source package with `ubi add date ./std/date` from the checkout,
or supply the corresponding relative path from your project. Import its
exports from `./ubi_modules/date/lib.ubi` relative to a root entry file.

- **date** provides `validDate`, `isoDate` and `parseIsoDate`. Parsing requires exact `YYYY-MM-DD` with years 0001–9999 and returns `Option<(int, int, int)>` in year, month, day order.
  The latter returns `Option.Some("2024-02-29")`. Invalid dates yield None.
- **pattern** provides `regexSearch("box 42", "\\d+")` for substring matching
  with the same bounds as regexMatch.
- **net** provides `await postJson(client, url, body)`. Pass JSON text, for
  example the success value from jsonEncode. Check the returned HTTP status.
- **files** supports `createFileStorage(createAsyncStorageCapability, paths,
  {readOnly: true})` for a read-only file mapping.
- **env** provides a read-only snapshot. Pass the capability to a Ubi function
  with `effects(storage)` and call `storageGet(env, "APP_MODE")`. A missing
  allowed name yields Ok(None). Unlisted names and writes yield Err.

```js
import { createStorageCapability } from "./.ubi-build/.ubi-host.mjs";
import { createEnvStorage } from "./std/env/node.mjs";

const env = createEnvStorage(createStorageCapability, ["APP_MODE"]);
```

## Compiled platforms

Use a CLI built from this checkout. An explicit entry bypasses project
target selection. With a manifest, select `cli` for native or Rust libraries,
`web` or `cli` for Wasm, `desktop` for the compiled UI project, and `mobile`
for the Android or iOS archives. The backend flag applies only to build.
Native, Wasm and mobile builds run an installed `rustc` with optimization.
In 0.6 development, native builds can [skip it](REFERENCE.md#fast-native-builds-06-development).
After changing that route, run `cargo test --features cranelift --test fast_build`
and `cargo test --features cranelift --test conformance fast_`.
They require a synchronous exported zero-argument `main` returning an int,
float, bool, string or unit. Unsupported builtins report UBI0091.

### Browser

Build with `--backend wasm` and copy `ubi.wasm` into a static web host.
The module has no imports. A browser can display a result using this adapter.

```js
const response = await fetch("./ubi.wasm");
if (!response.ok) throw new Error("Cannot load Ubi module");
const { instance } = await WebAssembly.instantiate(await response.arrayBuffer());
const { run, byte } = instance.exports;
const length = run();
const bytes = Uint8Array.from({ length: Math.abs(length) }, (_, i) => byte(i));
const text = new TextDecoder().decode(bytes);
if (length < 0) throw new Error(text);
document.querySelector("output").textContent = text;
```

This interface transfers one UTF-8 result per call. Read it before calling
`run` again. The existing browser UI and dev server still use ES modules.

### ARM64 mobile hosts

```powershell
rustup target add aarch64-linux-android aarch64-apple-ios
ubi build examples/maps/main.ubi --backend android --out-dir target/mobile/android
ubi build examples/maps/main.ubi --backend ios --out-dir target/mobile/ios
```

Link `libubi_android.a` into an Android NDK library or `libubi_ios.a` into
an iOS device target. Include `ubi.h` from C/C++ or a Swift bridging header.
Call `ubi_run()` then `ubi_byte(index)` on the same thread with the same
length convention as Wasm. Apps still supply their UI, lifecycle, SDK,
linker options and signing. The iOS device archive excludes simulators.

For generated hosts, add `--app` and give both commands the same parent
output directory. Ubi creates separate `android/` and `ios/` projects and
refuses to replace either one. To update only Ubi code after editing the
host, rerun the corresponding archive command above without `--app`,
targeting the existing platform folder. Rebuild the host after the update.
The shells display the scalar result or runtime fault and offer a rerun
button. Supply your own application identifiers and distribution signing.
For an unsigned device build on macOS use

```sh
xcodebuild -project target/mobile/ios/UbiApp.xcodeproj -target UbiApp -sdk iphoneos -configuration Debug CODE_SIGNING_ALLOWED=NO build
```

### Compiled mobile UI

Use `--app --ui` with either mobile backend. The compiler builds the same
typed exports as desktop with Cargo, serde and the local `ubi-ui-core`
crate. The host renders validated node data and sends control keys and
values back to Rust. No WebView, JavaScript runtime or network service is
required to run the app. UI work is synchronous, so keep reducers small.
Regenerate into a fresh folder after editing Ubi code. If preserving host
edits, copy the regenerated UI archive and matching header together.

The reading log shows two cards side by side above 680 logical pixels.
`CollapseAt(680)` stacks them at narrower widths. Both hosts render grids,
flex groups, radio choices, accordion controls and selected tabs. Open
dismissible dialogs, menus and listboxes use Android dialogs or SwiftUI
sheets. Mark a tabs group with `Prop.Role("navigation")` for Android system
Back and the SwiftUI Back button. Keep the selected page in your model.
Back selects the previous tab through the reducer. Ordinary tabs stay local.
Flex sizing, animations and advanced widgets still differ from desktop.

Add `--state-key reading-v1` to persist the full model after successful
events outside a modal. Omit it for memory-only state. Use a new key for
incompatible model changes. Android SharedPreferences and iOS UserDefaults
are local plaintext preferences. Keep models small and exclude credentials
and sensitive input. A failed restore preserves the rejected bytes under
the key with a `:rejected` suffix and starts fresh. Navigation history is
session-only. A restored secondary page offers Back to the first tab.
Use distinct app identifiers when installing generated apps side by side.

### Desktop and async hosts

The desktop generator creates a new `desktop` directory and refuses to
overwrite it. Keep the checkout accessible at the path in the generated
manifest. The project inherits the checkout lockfile on creation. Cargo
updates it for the generated root package on first build. Run with
`-- --capture new.png` to render the initial view. The Windows CI step
“Verify compiled desktop event dispatch” generates the button, select,
dialog and gallery apps and appends their `tests/fixtures/compiled_*.rs`
tests to each generated `src/main.rs`. Use a distinct binary name per
app when sharing a Cargo target directory. Otherwise Cargo can reuse a
previous example's test executable. These tests exercise state updates,
event validation and focus changes without opening a window.

Rust library exports return `Result<T, Fault>`. Async exports return futures
for a host executor. A `Console` parameter takes an `Rc` callback receiving
the original text and returning `Result<(), HostError>`. The host controls
line endings. Native CLIs write one line to stdout per call.

Supply a `Host` callback for each Storage or Http capability.
The callback takes the operation name and owned string arguments and returns
a boxed future resolving to `Result<Option<String>, HostError>`. Use
`Some(body)` for httpGet, an optional value for storageGetAsync and
`None` for a successful storageSetAsync or storageRemoveAsync. Keep each
callback scoped to allowed operations and resources. The test host in
`tests/rust_backend.rs` exercises suspension, joined calls and failure
handling without real network requests.

For `storageGet`, `storageSet` and `storageRemove`, use the same arguments
and responses as their async counterparts. Return a ready future such as
`Box::pin(std::future::ready(Ok(None)))` for a missing key. The generated
library polls synchronous operations once and reports a pending response
as `HostError::Failure`. Use the async variants for work that can suspend.

For `httpRequest`, the callback receives four strings in order — method,
URL, request headers JSON and body. Return `Ok(Some(text))` where `text`
is a JSON tuple such as `[404,"{}","missing"]`. Non-2xx responses are data.
Missing or malformed tuples produce `HostError::Decode`. Return
`Err(HostError::Failure(...))` for unsupported operations. The host owns
network access, origin restrictions, deadlines and cancellation.

Generated Rust supports `jsonDecode` and `jsonEncode` on concrete data,
including tagged options and enums, records, lists, maps and tuples.
The compiler emits only the codecs used by the program. See
`examples/developer/lib.ubi` for a typed POST example.

### Preview limitations

The compiled runtime covers a subset of Ubi. Generic JSON encoding with
unresolved type parameters, some host effects and some string helpers remain
unsupported. Generated Rust uses owned values and can copy collections.
It enforces the [nested call limit](REFERENCE.md#limits) and has no work limit. Treat generated Rust and platform projects as trusted build
inputs. Complex generic and UI message types can still fail at Rust
compilation. No speed comparison or full backend parity is claimed.

## CLI releases

Run `cargo build --locked --release --features native-ui --bin ubi` and then
`node scripts/package-cli.mjs` from the repository root with Node 22 and
system tar. The script extracts the archive in a temporary directory and
runs the starter checks, tests, web build and dev server with an empty PATH.
It also creates a universal counter, tests it, checks desktop, web and mobile
targets and runs the counter's initial state through the interpreter.
Verified archives and SHA-256 files land in `target/cli-release/`.

Run **CLI release** manually in GitHub Actions to test all four platforms
without publishing. For a prerelease, push a tag matching the root Cargo
version prefixed with `v` (for example, `v0.1.0`). Only tag pushes publish.
All four packages must pass and their checksums must verify before the
workflow creates a GitHub prerelease. Existing releases are never overwritten.

## Project size limits

A project can have 1,024 modules and 16 MiB of source since Ubi 0.5.
Each source file can be up to 1 MiB.
Packages stay limited to 128 modules and 4 MiB. Larger input reports `UBI0090`.

Run `cargo test --release --test large_project -- --ignored --nocapture` to time
full checks and rechecks after an edit, using generated 50-module and 250-module
projects.

## Measure preview rebuilds

Run `cargo test --release --bin ubi benchmark_preview_rebuild -- --ignored --nocapture`.
The test reports medians over seven fresh preview states and seven edits.
It times source loading through JavaScript generation and UI validation,
excluding file writes, watcher delays and browser rendering.

On Windows the universal counter's median edit took 674 ms before analysis
reuse and 596 and 578 ms in two runs afterward. Fresh builds took 685 ms
before and 622 and 573 ms afterward. The single-file sample stayed below
1 ms with no consistent improvement. Filesystem caches can affect both.
Each edit still loads the import graph again. Checks, builds and inspection
share analysis only within an unchanged compiler instance.
