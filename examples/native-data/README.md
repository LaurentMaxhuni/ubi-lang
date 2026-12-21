# Native Ubi screen with HTTP and SQLite

[main.ubi](main.ubi) loads a saved task on startup. Refresh requests task 42,
decodes the JSON and writes a valid response to the local cache. Clear cache
removes that copy. A failed refresh leaves the previous title intact.

The native screen uses Rust HTTP and bundled SQLite. Only the example API
server currently needs Node.js 22.23.4. In PowerShell at the compiler repo root,
start the [Ubi API](../api/main.ubi) in the first terminal.

```powershell
cargo build --locked --features native-ui --bin ubi
$ubi = "$PWD\target\debug\ubi.exe"
& $ubi install --root examples/api
& $ubi install --root examples/native-data
& $ubi serve --root examples/api
```

In a second PowerShell terminal at the same root, create a task and launch the screen.

```powershell
$ubi = "$PWD\target\debug\ubi.exe"
$url = "http://127.0.0.1:3000/tasks/42"
Invoke-RestMethod -Method Put -Uri $url -ContentType 'application/json' -Body '{"title":"Ship Ubi","done":false}'
& $ubi ui main.ubi --root examples/native-data --db examples/native-data/cache.sqlite --allow-origin http://127.0.0.1:3000
```

Press **Refresh** and wait for **Updated and saved**. Close the app, stop the
server with Ctrl+C and repeat the last command. The title persists in SQLite.
The server uses a separate in-memory database and loses its data on exit.

See the [app guide](../../docs/APP-GUIDE.md#connect-the-native-screen-to-your-api)
to bring this screen into another repo or change its HTTP and storage permissions.

## Reproduce the native benchmark

Run from the compiler checkout with no API server running.

```powershell
cargo test --release --locked --features native-ui --bin ubi native_refresh_benchmark -- --ignored --nocapture
```

Each run starts a local server and alternates four workloads. Each refresh
fetches a changing task, decodes it and writes to the same SQLite database.
The service comparison runs the Ubi update directly against handwritten Rust.
The UI comparison also dispatches a button event, uses a worker and reconciles
the six-node tree. The Rust UI reuses the fixed layout and edits its two labels.
The last ratio compares the full Ubi UI against the Rust service alone.
The benchmark excludes startup, GPU presentation and input latency. It reports
the median of 15 ratios after one warmup round, with ten requests per sample.

On Windows x86-64, three consecutive optimized runs measured 1.088–1.098×
Rust for matched UI and 1.011–1.027× for the service. Rerun on the target
machine before relying on the 1.10× threshold. SQLite write latency varies.

Run `cargo test --features native-ui --bin ubi ui_service_tests` for correctness.
The interoperability test uses Node.js to verify that the JavaScript and
native hosts can read each other's saved data. The native screen itself
does not start a JavaScript runtime.
