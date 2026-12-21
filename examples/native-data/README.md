# Native Ubi screen with HTTP and SQLite

[main.ubi](main.ubi) loads a saved task on startup. Refresh requests task 42,
decodes the JSON and writes a valid response to the local cache. Clear cache
removes that copy. A failed refresh leaves the previous title intact.

Use Node.js 22.23.4 and a Rust toolchain. In PowerShell at the compiler repo root,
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
