# Ubi Tasks

The [shared reducer and view](../ubi-ui/examples/tasks.ubi) support adding, completing, reopening and deleting tasks. The example limits the list to 100 tasks with up to 200 characters each. The [mobile entry point](../ubi-ui/examples/tasks-mobile.ubi) also enables Tools. State stays on each device. There is no account or synchronization.

## Run from the checkout

Build the current Ubi CLI and put it on PATH. Use a fresh destination for each native build. The Android and iOS archives require the corresponding ARM64 Rust targets.

```sh
cargo build --bin ubi
ubi build examples/tasks.ubi --root ubi-ui --out-dir target/tasks-web
node scripts/tasks-web.mjs target/tasks-web
ubi build examples/tasks.ubi --root ubi-ui --backend desktop --state-key tasks-v2 --out-dir target/tasks
cargo run --manifest-path target/tasks/desktop/Cargo.toml
ubi build examples/tasks-mobile.ubi --root ubi-ui --backend android --app --ui --mobile-config ubi-ui/examples/tasks.json --state-key tasks-v2 --out-dir target/tasks
ubi build examples/tasks-mobile.ubi --root ubi-ui --backend ios --app --ui --mobile-config ubi-ui/examples/tasks.json --state-key tasks-v2 --out-dir target/tasks
```

The web packaging script needs Node and an esbuild executable on PATH or in `ESBUILD`. Open `target/tasks-web/Tasks.html` for a self-contained offline build. Browser storage follows the page origin. For stable persistence, serve the page at a consistent localhost URL. Storage for file URLs varies by browser.

For hot reload with the current checkout, run `ubi dev examples/tasks.ubi --root ubi-ui --web` and visit the printed URL. Replace `--web` with `--desktop`, `--android --native` or `--ios --native` to use the same Ubi entry with native controls. See [development prerequisites](REFERENCE.md#native-mobile-hot-reload). Compatible source edits preserve the model. A page refresh or process restart resets it. Use the mobile build commands above to test the Tools actions.

Desktop builds with `--state-key` store JSON in `.ubi-state/app-KEY.json` under LOCALAPPDATA on Windows or HOME on other desktop systems. Invalid files stop loading and remain untouched. Move the file aside or choose a new key when changing the model schema. Use one instance per key.

## Mobile actions and links

Pass a JSON profile explicitly with `--mobile-config`. Relative paths use the command's working directory. Review profiles like source code. [The example profile](../ubi-ui/examples/tasks.json) declares a unique app ID, route names and actions keyed by control ID. Choose your own ID before distribution. Without a profile, generated UI hosts have no registered device actions or incoming links.

An enabled button sends its normal `Activate` event. Register `Prop.Input(message)` on the same key to receive the result string. Keep the control mounted and enabled until completion. Hosts allow one outstanding action, skip work while a modal remains open and drop replies to unmounted controls. The sample requests these actions only on the Tools page.

| Action | Behavior |
| --- | --- |
| Fixed HTTPS URL | Asynchronous GET when tapped. Returns up to 16 KiB of UTF-8 text, an HTTP status or an error. No redirects or model data in the request. The demo displays sample JSON. |
| backup, restore | One manual snapshot per state key in Android SQLite or an iOS Application Support file. The demo asks before replacing current tasks. Restore validates a fresh screen before swapping handles. |
| restoreAuto | Enables a separate automatic snapshot of the last persisted state. Choose Restore automatic snapshot and confirm to replace the task list. Requires a state key. |
| camera | Launches the platform camera. Saves the most recent JPEG privately as capture.jpg. Android receives a thumbnail. |
| location | Requests foreground location on demand and displays coordinates rounded to two decimal places. The user can decline. |
| notify | Requests notification access when needed. Posts a local Android notification or schedules an iOS notification after five seconds. |

Automatic preference storage is separate from manual snapshots. The model includes drafts and the last visible result, which may contain coordinates or downloaded text. Keep sensitive data out of this example. Data is local plaintext and may be included in platform backups. The snapshot interface does not provide a general query API. Pending actions are transient and may be interrupted by activity recreation or process termination.

Open `dev.ubi.tasks://open/inbox/1` after adding the first task. The native host selects the registered tab. An optional second segment goes through the navigation group's Input binding. The example checks task ID and completion status before displaying details. Treat URL input as untrusted. Custom schemes do not authenticate the sender.

## Android development and release

With the Tasks profile, Android JobScheduler requests a snapshot every
six hours. iOS requests a BGAppRefreshTask no earlier than six hours after
scheduling. Both are best effort. Device settings, lock state and OS budgets
can delay or prevent a snapshot. Android reschedules on launch after reboot.
Manual snapshots remain separate. Neither job sends data over the network.

On a disposable Android test install, add a task, press Home and run
`adb shell cmd jobscheduler run -f dev.ubi.tasks 7811`. Once the job finishes,
delete the task, save a manual snapshot, then restore the automatic one.
Check that the task returns.

With a configured Android SDK, NDK 27.1.12297006, CMake 3.22.1, JDK 21, Gradle 8.14.3, adb and rtk, run the following in PowerShell. Replace the serial with an ARM64-capable test device.

```powershell
./scripts/android-dev.ps1 -Serial emulator-5580 -Watch
./scripts/android-dev.ps1 -Serial emulator-5580 -Logs
```

Watch builds, reinstalls and launches a fresh debug APK after Ubi or profile edits. It preserves compatible saved state across restarts. Each build leaves a new project in target/android-dev. Logs follows the launched process. Installations replace an existing debug app with the same ID and signing key.

```sh
gradle -p target/tasks/android assembleDebug
gradle -p target/tasks/android assembleRelease bundleRelease
```

Release outputs under `build/outputs` are unsigned by default. To sign, supply `UBI_KEYSTORE` (absolute path), `UBI_STORE_PASSWORD`, `UBI_KEY_ALIAS` and `UBI_KEY_PASSWORD` through a trusted local environment. Keep credentials out of the repo and command history. Run the following with your own version numbers.

```sh
gradle --no-daemon -p target/tasks/android -PubiSign=true -PubiVersionCode=2 -PubiVersionName=1.1 assembleRelease bundleRelease
```

Verify the APK with apksigner and the bundle with jarsigner. Distribution requires your established key and application ID.

## iOS archive

On macOS open `target/tasks/ios/UbiApp.xcodeproj` with Xcode and verify on an ARM64 device. Configure your signing team, bundle ID, version, profiles and export options. For a local export, use an ExportOptions.plist configured to export locally.

```sh
sh scripts/ios-archive.sh target/tasks/ios TEAM_ID /path/to/ExportOptions.plist
```

The script creates a fresh archive and export directory. The macOS CI job builds the unsigned project. Device validation, production signing and store submission remain separate steps.
