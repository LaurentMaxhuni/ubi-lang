# Ubi reference

New to Ubi? Start with the [README](../README.md).

**Building an app in a separate repo?** Follow the [Ubi app guide](APP-GUIDE.md)
for a native screen, UI tests and an optional local API.

Native Rust-powered UI is available through the optional `native-ui` feature:
`cargo run --locked --features native-ui -- ui examples/gallery.ubi --root ubi-ui`.
Try the [native task screen](../examples/native-data/README.md) to fetch a task
from a Ubi API and save it for offline use in SQLite.
See [Ubi UI native core](../ubi-ui/README.md) for the source package, component gallery,
architecture, documentation portal and current limitations.

Build shared applications for web, CLI, desktop, and mobile. The compiler emits
JavaScript ES modules by default. [Rust and WebAssembly builds](#compiled-backends)
are available as previews. Explicit host adapters provide storage and network access.
V1 integration includes async/await, project creation, formatting, and production
host packages. Release readiness and unexecuted platform checks are tracked in
[platform evidence](PLATFORMS.md).

Build a [local HTTP API](../examples/api/README.md) with `ubi new my-api --template api`.
Run `ubi serve` inside it for typed JSON routes and optional SQLite persistence.
The native Rust server listens on loopback. HTTP, WebSocket and SQLite support
run without Node.js. See [building a release server](../examples/api/README.md#release-build).

Try the [typed application example](../examples/typed-app/main.ubi) to fetch
tasks, decode records, count open items and cache the list in SQLite.
The [walkthrough](DEVELOPER.md#typed-http-and-storage) runs entirely
on localhost with the current checkout.

[Field notes](../examples/offline-notes/README.md) saves notes offline in
IndexedDB and syncs them with a loopback SQLite server.

## Install the CLI

Windows x64 (PowerShell):

```powershell
irm https://raw.githubusercontent.com/LaurentMaxhuni/ubi-lang/main/scripts/install.ps1 | iex
```

macOS or Linux x64:

```sh
curl -fsSL https://raw.githubusercontent.com/LaurentMaxhuni/ubi-lang/main/scripts/install.sh | sh
```

No GitHub account or development tools are required. The scripts check the
archive's SHA-256 digest. Builds are unsigned.

In the setup menu, use ↑/↓ to move, Space to toggle, Enter to review and Enter
again to install. Keep PATH enabled. For a first web or desktop project, select
**Create a starter project** and enter a new folder, preferably an absolute path
outside Downloads. This creates the universal counter. Skip Android and compiled
builds unless you need them. Check each result even when the installer exits
successfully.

Open a **new terminal** in the starter folder. If you skipped the starter,
first run `ubi new my-app` and `cd my-app` from your projects directory.

```sh
ubi --version
ubi check --target web
ubi test
ubi dev --web
```

If the version is not the one you installed, check `Get-Command ubi -All` in
PowerShell or `type -a ubi` in Bash for a different installation. Open the
printed URL, click **Count: 0** and check that it changes to **Count: 1**. Stop
with Ctrl+C. Try `ubi dev --desktop` separately.
See [building an app with an agent](AI.md#build-a-first-app) for next steps.

The scripts install the newest release to `%LOCALAPPDATA%\Programs\ubi` on
Windows or `~/.local/bin` elsewhere. From Ubi 0.4 they open the setup menu when
run in a terminal. Without one, or with an older release, they install Ubi only.
Windows then adds the folder to your user PATH. On macOS and Linux the script
prints the line to add if one is needed.

| Variable | Effect |
| --- | --- |
| `UBI_VERSION` | Install a release tag such as `v0.5.0`. |
| `UBI_INSTALL_DIR` | Use another folder. |
| `UBI_NO_MODIFY_PATH=1` | Leave the user PATH alone. |
| `UBI_NO_MENU=1` | Skip the menu. A `CI` variable does the same. |
| `UBI_WITH=android,rust,vscode` | Add extras without the menu, from Ubi 0.4. |

### `ubi setup`

Opens the menu again to update Ubi, add tools or uninstall. Working tools are
left alone. Every download is checked against its published SHA-256.

| Choice | What it installs |
| --- | --- |
| Android apps | JDK 21 (Temurin) and Gradle 9.7.1 in Ubi's own folder, and the Android SDK in `ANDROID_HOME` or its usual place. For `ubi dev --android --native`, which also needs a phone or emulator. |
| Compiled builds | Rust, through its own installer. It still needs a system linker, and setup tells you when one is missing. |
| VS Code extension | The extension published with the same release. |
| Starter project | The universal counter, in a folder you name. |

Setup shows Google's Android SDK license before downloading the SDK. Type
`accept` to accept it. iPhone apps need Xcode from the App Store.

Ubi's own folder is `%LOCALAPPDATA%\ubi` on Windows and `~/.local/share/ubi`
elsewhere. Set `UBI_HOME` to move it. Your `JAVA_HOME` does not change.

| Option | Effect |
| --- | --- |
| `--yes` | Install without the menu. |
| `--with android,rust,vscode` | Preselect extras. |
| `--dir <folder>` | Install Ubi there. |
| `--no-path` | Leave PATH alone, for Rust too. Otherwise its installer puts Rust on PATH. |
| `--dry-run` | List what would happen and change nothing. |
| `--uninstall` | Remove what setup installed. Add `--yes` to skip the menu. |

Setup exits with 0 once Ubi is installed, even if an extra failed, 1 if Ubi was
not installed, 2 for bad options and 130 if you cancelled.

Uninstalling keeps the Android SDK and Rust, because other programs may use
them. To remove Ubi 0.3 or older, delete `ubi` from its folder.

To install by hand, check [GitHub Releases](https://github.com/LaurentMaxhuni/ubi-lang/releases)
for a prebuilt CLI. Choose Windows x64 (.zip), Linux x64 (.tar.gz), or
macOS arm64 (Apple silicon) or x64 (Intel) (.tar.gz). Download the matching
`.sha256` file and compare it with `Get-FileHash` on Windows or run
`shasum -a 256 -c <archive>.sha256` on macOS or Linux. Extract the archive
and put the directory containing `ubi` or `ubi.exe` on your PATH.
Preview builds are unsigned and include native UI. If your OS blocks an
unsigned binary, review the source and build locally or use an approved
installation method.

If no matching release is available, build from this checkout with
`cargo install --locked --path . --features native-ui` for a CLI with setup.

Create a project. On 0.3, use
`ubi new my-app --template universal` for the same starter.

```powershell
ubi --version
ubi new my-app
cd my-app
ubi dev --web
```

Edit `src/counter.ubi` for web, desktop and mobile. Ubi serves the browser
runtime automatically. Choose `--template app` for the older task list with
editable platform hosts. Existing template files are never overwritten.
`ubi init my-app` remains an alias. Run `ubi test` in the new directory for
the starter tests. See the [developer guide](DEVELOPER.md) for local packages,
typed JSON, HTTP requests, file storage and the VS Code extension.
Native packages need their documented tooling. Scaffolding leaves dependency
installation and startup to you.

## Try expressions and scripts

Run `ubi repl`. Enter a binding, then use it in another expression.

```text
ubi> let scores = [2, 4, 6]
ubi> scores.map(x => x * 2)
[4,8,12]
```

Open parentheses, brackets or braces continue input on the next line.
Use `:cancel` to discard unfinished input, `:reset` to clear bindings,
`:help` for a reminder and `:quit` to exit. Failed submissions leave the
last successful state in place. The interpreter replays saved statements
for each submission, so long sessions can slow down.

Save the following as `scores.ubi` and run `ubi script scores.ubi`.
Use `ubi script -` to read the whole script from standard input.

```ubi
let scores = [2, 4, 6]
scores.fold(0, (sum, score) => sum + score)
```

The result is `12`. Both commands accept a pure Ubi function body. They
print the final data value as JSON and leave unit results silent. Each
evaluation has a one-million-step budget and the normal compiler source
and JSON limits. Use `ubi run` with an exported function for imports,
named declarations, arguments or explicit file access.

## Validate values with refinement types

Use a refinement to keep invalid values out of a function or record.

```ubi
export type Age = int where 0 <= value && value <= 150
export type Username = string where length(value) >= 3

export fn readAge(years: int) -> Option<Age> {
    refine(years)
}

export fn main() -> int {
    let age = Age { value: 36 }
    age.value
}
```

Change `36` to `-5` to get a compile-time error. For a calculation or user
input, use `let age: Option<Age> = refine(years)`. Check for `Option.None`
before using the value. Age and other integer refinements are distinct
types, even when they share the same bounds.

Try [the profile example](../examples/refinements.ubi) from the checkout.

```sh
ubi run examples/refinements.ubi --engine interpreter --function profile --args '["Ada",36]'
```

The profile contains `{"age":{"value":36},"name":{"value":"Ada"}}`.
JSON decoding checks each wrapper. For a flat response, use
`jsonDecodeAt` to read the primitive and then call `refine`.
String length counts Unicode scalar values. This preview supports ranges
and lengths combined with `&&`. It does not evaluate arbitrary predicates.

## Develop with hot reload

Release builds include the native UI that `--desktop` and `--native` need. To
build your own, run `cargo build --locked --features native-ui --bin ubi`.

| Command | Behavior on save |
| --- | --- |
| `ubi dev` | Uses web when declared, otherwise the first configured target. API starters use server. |
| `ubi dev --desktop` | Keeps the current model and reconciles keyed controls in the native window. Requires a pure UI. |
| `ubi dev --web` | Runs the web host or a built-in renderer for UI projects without web/index.html. It also serves [web pages](#web-pages). |
| `ubi dev --android` | Opens the web preview in a connected device browser via adb. Select one device with ANDROID_SERIAL. |
| `ubi dev --ios` | Opens the web preview in a booted iOS Simulator with xcrun on macOS. |
| `ubi dev --cli` | Reruns main in the interpreter when the entry or an import changes. |
| `ubi dev --server` | Reloads handlers on the same port. Add `--db tasks.sqlite` to persist data between runs. |

Use one target per process. Start from a desktop starter to try all four UI
previews. Run `ubi dev examples/tasks.ubi --root ubi-ui --web` from the checkout
to try a larger example. Use `--port 0` for an available loopback port.
`--target mobile` starts the browser preview without launching a device.

The embedded renderer keeps the live model. Fix a broken edit and save again.
Refresh the page or restart desktop to rerun init after changing the model shape.
Desktop dev does not grant service access. Use `ubi ui` for effects and background
workers. Running API requests keep their original code. Restart to add storage to
a server started without it. Config changes also require a restart.

The default Tasks web host preserves its draft and filter. Other custom hosts
can assign a synchronous `window.ubiHotReload = next => { ... }` handler to validate
and replace their module. Without that hook, or after web asset edits, the page
reloads. Keep local changes outside the module if they need to survive a reload.

### Terminal and piped output

Commands lay out their output when they write to a terminal. `ubi dev --web` shows the project, address, entry and target, then
reports each rebuild:

```text
  Local    http://127.0.0.1:3000/
  Entry    src/counter.ubi
  Target   web
  Ready    in 326 ms

  Save a file to reload. Press Ctrl+C to stop.

✓ Rebuilt in 317 ms
```

`ubi check`, `ubi build`, `ubi package` and `ubi fmt` also confirm what they did.
Set `NO_COLOR` to any nonempty value to remove color and keep the layout.

Pipes and files keep the v0.3.0 text. The first line from `ubi dev --web` is
still the address, tests still print `PASS` and `FAIL`, and successful checks and
builds stay silent. What a program prints under `ubi run` and all `--json`
output are the same everywhere. Scripts that read a terminal through a
pseudo-terminal should use a pipe or `--json`.

### Keep a draft in a custom web host

In a new directory, save these two files and run `ubi dev main.ubi --web`.
Open the printed URL. The dev server injects the reload client and calls
the hook with the first successful build and each successful source edit.

`main.ubi`

```ubi
export fn preview(draft: string) -> string { "Draft: " + draft }
```

`web/index.html`

```html
<!doctype html>
<html lang="en">
<meta charset="utf-8">
<title>Live draft</title>
<label>Draft <input id="draft"></label>
<output for="draft"></output>
<script>
  const field = document.querySelector('#draft');
  const result = document.querySelector('output');
  let current;
  function render(module) {
    const text = module.preview(field.value);
    if (typeof text !== 'string') throw new Error('Expected preview to return text');
    result.textContent = text;
  }
  window.ubiHotReload = next => {
    render(next);
    current = next;
  };
  field.addEventListener('input', () => {
    if (current) render(current);
  });
</script>
</html>
```

Type a draft, then change `Draft: ` to `Note: ` in `main.ubi`. The output
updates without replacing the input. Rename `preview` to `other` and save.
The hook throws before changing the output or active module. Press Escape
to dismiss the error and keep typing with the previous version. Restore
`preview` to resume updates. This example relies on the development client.
Editing the HTML itself reloads the page and clears the in-memory draft.

### Native mobile hot reload

From a desktop starter with a pure UI, run one of these commands.

```sh
ubi dev --android --native
ubi dev --ios --native
```

These commands build, install and open a debug app named Ubi Preview
(`dev.ubi.preview`). Later runs replace that preview app. Android needs a
connected device or emulator, Gradle on PATH, a JDK and SDK 36.
Browser and native previews look for adb under `ANDROID_HOME`, then
`ANDROID_SDK_ROOT`, then the standard user SDK directory, falling back to PATH.
On iOS, Xcode's active toolchain supplies the simulator SDK. If several iOS
simulators are booted, set `UBI_IOS_UDID` to one of the listed IDs.
The preview uses Android Gradle Plugin 9.4.1. On Windows it was tested with
Gradle 9.7.1 and JDK 21. Select the device with `ANDROID_SERIAL` when several
are connected. iOS needs Xcode on macOS and a booted simulator.

The SwiftUI preview has a simulator check. It builds and opens the preview in
an iPhone simulator, activates a button and edits the source. It then checks
that the control and its new action update without losing the count, and that
an invalid edit keeps the previous screen. It passed for 0.3.0 in
[run 52133876973](https://github.com/LaurentMaxhuni/ubi-lang/actions/runs/52133876973).
To run it, start the `Compiler and portable packages` workflow by hand with
`live_reload` enabled. The macOS job runs `node scripts/live-reload.mjs ios`
on an instrumented checkout, so the script is not meant for a local clone.
The check does not cover a physical iPhone.

Android widgets and SwiftUI controls render the screen. The development
machine runs init, update and view. A loopback connection with a per-run
token carries snapshots and control events. Android uses an adb reverse
mapping. A valid edit updates the screen against the current model, without
reinstalling. Invalid edits leave the previous controls and code active.
The terminal reports errors. Stop with Ctrl+C. The preview app stays installed
and the session ends. Use native builds for device services, persistence,
offline operation and on-device performance testing.

## Start a desktop app

With a native UI build from this checkout, create a counter offline.

```powershell
ubi new my-counter --template desktop
cd my-counter
ubi test
ubi ui src/counter.ubi
ubi package --target desktop --services
```

Close the preview window before packaging. Edit `src/counter.ubi` and
`tests/main.ubi`. The starter includes `@ubi/ui` and pins its sources in
`ubi.lock.json`. After cloning the project, run `ubi install` to restore
`ubi_modules`. See [standalone packaging](#package-a-standalone-app) for the output path.

## Install a library or generate editable code

From a new app directory, try a bundled package offline.

```powershell
ubi search
ubi add @ubi/date
ubi generate date-test --dry-run
ubi generate date-test
ubi test tests/date.ubi
```

Import `{ validDate }` from `"@ubi/date"` anywhere in the project.

### Generate code from a record

Save an exported record in `model.ubi`.

```ubi
export record Task { title: string, done: bool }
```

Run any generator independently. Only HTTP needs the bundled server package.

```sh
ubi generate json model.ubi Task --dry-run
ubi generate json model.ubi Task
ubi generate cli model.ubi Task
ubi add @ubi/server
ubi generate http model.ubi Task
```

| Generated file | What you can use |
| --- | --- |
| `Task_json.ubi` | `encodeTask(value)` returns `Option<string>` and `decodeTask(body)` returns `Option<Task>`. |
| `Task_cli.ubi` | `parseTask(args)` returns `Option<Task>`. `main` prints JSON for valid arguments. Otherwise it prints usage to stderr and exits with code 2. |
| `Task_http.ubi` | `handle(req)` validates and echoes a `POST /task` body. `postTask(client, url, value)` uses an explicit HTTP capability and returns the status, headers and body or a host error. |

Try `ubi serve Task_http.ubi` and send `{"title":"Buy tea","done":false}`
to `/task` at the printed address. Replace the echo with your application logic.
Build and run the CLI on Windows with these commands.

```powershell
ubi package Task_cli.ubi --target cli --standalone --out-dir out
.\out\ubi-app.exe --done false --title "Buy tea"
```

Each CLI field takes one flag and one value, in any order. The supported
field types are `string`, `int`, `float` and `bool` (`true` or `false`).
The CLI also validates integer and string refinements exported by the
same module as the record. Pass the raw flag value, for example
`--age 36`. Usage text shows the allowed ranges. Files generated by early 0.4
development builds print usage to stdout and exit with code 0. Move the old file aside and
generate it again to get exit code 2.
JSON and HTTP also support nested JSON-compatible records.

Use a project-relative source path and a non-generic record. The generator
checks the new module before writing it beside the source. `--dry-run`
checks and lists the destination without writing. Generated files are yours
to edit. The generator refuses to overwrite them, so after a schema change
review and update the generated code or move it aside before regenerating.

### Utility packages

Use `ubi add @ubi/text` to install a package from the compiler's bundled
sources. Import only the functions you use. Commit `ubi.lock.json` and run
`ubi install` in a fresh checkout. The [reading report](../examples/reading-report/README.md)
uses all six packages in a single program.

| Package | Exports | Useful behavior |
| --- | --- | --- |
| `@ubi/lists` | `partition`, `compact`, `enumerate`, `flatten` | Split groups, drop absent values, pair items with zero-based indices, or join one level of nested lists. All preserve input order. |
| `@ubi/text` | `stripPrefix`, `stripSuffix`, `lines` | Missing affixes return None. CRLF, CR and LF split consistently, including a final empty line. |
| `@ubi/numbers` | `parseBounded`, `pageCount` | Bounds are inclusive. Negative counts and nonpositive page sizes return None. |
| `@ubi/option` | `valueOrElse`, `mapOption` | Compute a fallback only for None and transform only present values. |
| `@ubi/result` | `mapResult`, `mapError` | Transform one branch and preserve the other. |
| `@ubi/maps` | `frequencies`, `groupBy` | Group by string keys in first-seen order. |

The development version of `@ubi/lists` adds `enumerate` and `flatten`.
Existing locks keep their original source. In a new project, run
`ubi add @ubi/lists` with the development CLI to try both functions:

```ubi
import { enumerate, flatten } from "@ubi/lists";

export fn test_indexed_names() -> bool {
    let groups: List<List<string>> = [["Ada"], [], ["Bo", "Ada"]];
    enumerate(flatten(groups)) == [(0, "Ada"), (1, "Bo"), (2, "Ada")]
}
```

```ubi
import { lines, stripPrefix } from "@ubi/text";

export fn test_heading() -> bool {
    let parts = lines("# Example\r\nBody");
    parts == ["# Example", "Body"] && stripPrefix("# Example", "# ") == Option.Some("Example")
}
```
Create your own library with `ubi new math --template library`.
See the [package guide](DEVELOPER.md#packages-and-generators) for editable
copies, Git pins, generators, and publishing to a local directory.

From this compiler repository, use Cargo or run the persistent reference app:

```powershell
cargo run -- new my-app
cargo run -- dev --root my-app
# Or use the checked-in reference app:
cargo run -- dev --root examples/v1
```

The [portable app](../examples/v1/README.md) shares task creation, validation,
completion, deletion, and filtering in Ubi. Hosts preserve saved and visible data
on failed writes and corrupt reads. Package each host:

```powershell
cargo run -- package --root examples/v1 --target web
cargo run -- package --root examples/v1 --target cli
node examples/v1/.ubi-dist/cli/run.mjs add "Try portable Ubi"
node examples/v1/.ubi-dist/cli/run.mjs list
cargo run -- package --root examples/v1 --target mobile
cargo run -- fmt --root examples/v1 --check
cargo run -- --version
```

### Web pages

In a project with a web target, run `ubi add @ubi/web`. The [two-page example](../examples/web-pages/README.md)
includes a fresh-directory walkthrough.

Import `Site`, `Page`, `Element`, `Attribute` and the helpers from `@ubi/web`.
Export both functions from the entry, without type parameters, async or effects.

- `site() Site` returns `origin`, nonempty `language`, shared `head` elements and
  `pages`. Use an HTTP or HTTPS origin without a path, such as `https://example.com`,
  or an empty string.
- `page(path, title, description)` creates a `Page` with empty `head`, `body`
  attributes and `scripts`. Override fields with a record spread, for example
  `Page { ...page("/", "Home", "News"), scripts: ["/home.js"] }`.
- `view(path: string) List<Element>` returns the body children for one declared
  address. Build them with `el(tag, attributes, children)`, `attr(name, value)`
  and `text(value)`. A local record named `Site` does not select this host.

Run `ubi dev` to preview or `ubi package --target web` to write complete pages
to `.ubi-dist/web/` without Node. The optional `web/` folder holds public assets.
Existing script import rewriting applies. The previous build stays available
in preview after compilation errors. A failure inside `view` affects only that
address. Keep private sources out of `web/` because the website preview serves
`.ubi` files there as plain text.

| Address | Output |
| --- | --- |
| `/` | `index.html` |
| `/about.html` | `about.html` |
| `/about/` | `about/index.html` |

Start paths with `/` and end with `/` or `.html`. Avoid empty segments, segments
starting with a dot, query strings, fragments, percent escapes, backslashes,
colons, control characters and the reserved `/__ubi/` and `/modules/` prefixes.
Use literal Unicode, such as `/café.html`. Generated URLs percent-encode it.
Pages and assets cannot share an output name, differ only in case or use the
same path as both file and directory. Remove leftover host files that conflict
with generated pages. Packaging preserves old files, so use a new `--out-dir`
after removing or renaming pages.

Two options are new in 0.6 development:

- `ubi package --target web --static` leaves out the compiled modules under
  `modules/`, which a site without scripts never loads. Packaging stops and names
  the file if a page or script does load one.
- `ubi package --target web --check-links` stops if a link such as `#team` has no
  element with that ID on its page, or if an ID is used twice. It reads the
  rendered pages and makes no requests. Leave it out if scripts create the
  targets. Links to other pages are not checked.

The head contains UTF-8 charset, viewport, title, description, canonical link,
`og:title`, `og:description`, `og:url`, `og:type`, shared head, page head and
module scripts, in order. Empty origin omits canonical, `og:url`, `sitemap.xml`
and `robots.txt`. Exact `web/sitemap.xml` and `web/robots.txt` files override
generated copies.

Keep tag names, attributes and script sources under author control. Use
`text` for data. Text and attribute values are escaped. Unsafe names, duplicate
attributes ignoring case, `on*`, `srcdoc`, JavaScript URLs, style elements,
scripts without a source, children of scripts or void elements, and mixed
text and tag fields are rejected. Each call has 10 million interpreter steps,
100,000 returned values, 4 MiB of string data and 32 aggregate levels.
Allow about 14 nested elements around a text node.

### Package a UI without web host files

A UI that runs in `ubi dev --web` without `web/index.html`
also packages for web. From the checkout, run

```powershell
cargo run -- package examples/tasks.ubi --root ubi-ui --target web
python -m http.server 3046 --bind 127.0.0.1 --directory ubi-ui/.ubi-dist/web
```

Open http://127.0.0.1:3046/, add a task and mark it done. The package contains the page,
renderer, styles and compiled modules, and loads nothing from other sites. Opening
`index.html` as a file does not work because browsers block module imports there.
The page title is the `ubi.json` name, or the entry name without a project file.

The entry must export pure `init`, `view` and `update` functions. To control the page
yourself, add all of `web/index.html`, `web/app.js`, `web/style.css` and `web/storage.js`.
Packaging stops and names the missing files if you add only some of them. The v0.3.0
CLI always requires all four.

### Import generated modules in a custom host

Web and mobile packages point `/__ubi/modules/` imports at the packaged modules in
every `.js` and `.mjs` file under `web/`, including helpers in subdirectories. Write
the path directly inside `import`, `export ... from` or `import(...)`. Paths held in
variables and scripts written inline in HTML are not rewritten.

The v0.3.0 CLI only rewrites the entry module's path in `web/app.js`. With that release,
import the entry there and pass what helpers need from it. It also replaced that path in
any `app.js` text. When upgrading, move paths held in variables or passed to `new URL`
or `new Worker` directly into an import.

Outputs live in the project's `.ubi-dist/<target>`. Mobile
bundles use Capacitor and native Preferences storage. Native dependency
versions are pinned with per-target lockfiles. Follow the example's commands to
install dependencies and create native packages. Node 22.12+ and npm 10+ are
required for native package tooling. Android and iOS additionally need their
SDKs/build hosts. Packages remain unsigned; no store release is claimed.

## Package a standalone app

These commands need only the Ubi CLI. Each writes one executable for the
current OS and CPU. The result needs no Ubi, Rust or Node.js installation.

```powershell
ubi package src/counter.ubi --target desktop --services
ubi package main.ubi --target server --standalone
ubi package main.ubi --target cli --standalone
```

The `cli` command needed `rustc` in v0.3.0. It now embeds your sources like the
other two.

The executable is a copy of the CLI with your checked Ubi sources embedded,
run by the Rust interpreter. Keep secrets out of source. Outputs are
`.ubi-dist/desktop/standalone/ubi-app`, `.ubi-dist/server/standalone/ubi-server`
and `.ubi-dist/cli/standalone/ubi-app` (`.exe` on Windows). Use `--app-name` to rename them or `--out-dir DIR` to write
elsewhere. Desktop apps need graphics support and a CLI with native UI, which
release builds include. Grant `--db FILE` and `--allow-origin ORIGIN` at launch.

A desktop package that uses `Storage` starts without
`--db`. It keeps its data in `ubi-apps/NAME/data.sqlite` inside `%LOCALAPPDATA%`
on Windows, `~/Library/Application Support` on macOS and `$XDG_DATA_HOME` or
`~/.local/share` on Linux. NAME is `--app-name`, or `name` from `ubi.json`. Two
apps with the same name share this file, and a renamed app starts with a new one.
`ubi new` names a project after its folder. Projects still called `ubi-desktop`
or `ubi-universal` by the 0.4 starters need `--app-name`, a new `name` or `--db`.
On Windows, a double-clicked app shows startup errors in a message box. No console
appears on Windows 11 24H2 and newer. Older versions may show one for a moment.
Started from a terminal, the app prints there and returns its exit code as usual. Apps that use `Http` still need `--allow-origin` at launch.

Servers also accept `--port`, `--max-body`, `--max-steps` and `--shutdown-stdin`.

CLI packages pass every argument to your program. The one exception is
`--licenses` on its own, which prints the notices for the embedded runtime. A
release build of Ubi makes a CLI of about 26 MB. For a much smaller and faster
program, install Rust and add `--backend native`, which compiles it instead.
`--icon` compiles CLI packages too.

Desktop packages without `--services` compile the app when the CLI was
built from a checkout that still exists, and otherwise embed sources as above.
`--icon` always needs that checkout. The first compiled desktop build can take
several minutes.

Later desktop packages reuse that work. On one
Windows PC, a one-line edit repackaged in 5 seconds instead of 65. The cache
takes about 1.2 GB in `%LOCALAPPDATA%\ubi\cache\desktop` on Windows or
`~/.local/share/ubi/cache/desktop` elsewhere. Set `UBI_HOME` to move it, or
delete the folder to free the space. Simultaneous packages take turns.
`CARGO_TARGET_DIR` still chooses where compiled dependencies go.

Antivirus software can scan every executable a build writes. In 0.6, which is in
development, Windows builds no longer rewrite a finished executable. Bitdefender
then scans it once per build instead of twice. On one Windows PC, a native build
fell from 0.90 to 0.83 seconds, and a desktop package that embeds its sources
from 0.48 to 0.28. The first launch takes as long as before.

While developing, add `--fast` to skip optimizing your app's own code:

```powershell
ubi package src/main.ubi --target desktop --fast
```

On a busy Windows PC, a one-line edit took about 7 seconds with it and 9.5
without. The app behaves the same but runs slower, so leave `--fast` off for
releases. It can't be combined with `--msi`. Packages that embed sources compile
nothing, so it changes nothing there.

`--standalone` is implied for desktop. Without it, `--target cli` packages the
JavaScript host.

Web, CLI and mobile packages copy the files in `web/`, `cli/` and `mobile/`.
Names starting with a dot, such as `.env`, are skipped with a notice.
`.well-known` is still copied.

## Compiled backends

Use `ubi build --backend` to compile checked Ubi functions through Rust.
The preview supports records, enums, generic functions, pattern matching,
collections, closures, loops, and a subset of standard library and async calls.
Compiled programs support Unicode `slice` and `replace`, checked `toInt`,
decimal `parseFloat`, and float `min`, `max`, `clamp` and `pow`.
See [SPEC §§30–33](../SPEC.md#30-experimental-rust-library-backend).

| Backend | Output | Entry point |
| --- | --- | --- |
| `rust` | Standalone `ubi.rs` library | Exported functions |
| `native` | Local `ubi-app` executable | Optional argument list and Console, or explicit file grants for `main(string, Storage)` |
| `wasm` | `ubi.wasm` with `run` and `byte` exports | Synchronous scalar `main()` |
| `android`, `ios` | ARM64 library and header, or a native project with `--app` | Synchronous scalar `main()` |
| `desktop` | Cargo project using the native UI renderer | `init`, `update`, `view` |

From a checkout with Rust installed, try the same Ubi program on two targets.

```powershell
ubi build examples/maps/main.ubi --backend native
./.ubi-build/ubi-app
rustup target add wasm32-unknown-unknown
ubi build examples/maps/main.ubi --backend wasm
```

### Fast native builds (0.6 development)

`ubi build --backend native --fast` skips rustc and turns the program into machine
code with Cranelift. It is an experiment for development builds, and released CLIs
do not include it. In a checkout, save this as `main.ubi`:

```ubi
fn factorial(n: int) -> int { if n <= 1 { 1 } else { n * factorial(n - 1) } }
export fn main() -> int { factorial(10) }
```

Then build the CLI with the `cranelift` feature and use it. The program prints
`3628800`:

```powershell
cargo build --release --features cranelift --bin ubi
./target/release/ubi build main.ubi --backend native --fast
./.ubi-build/ubi-app
```

It supports `int`, `bool`, `string` and `unit` values, records, tuples, enums,
`Option` and `Result`. It also supports `match`, `?`, `??`, `if`, `while`, `for` over
ranges and strings, variables and calls. These built-in functions work on strings and
numbers: `length`, `toString`, `parseInt`, `contains`, `startsWith`, `endsWith`,
`indexOf`, `lastIndexOf`, `trim`, `asciiLower`, `asciiUpper`, `reverseString`,
`replace` and `slice`. Only functions that `main` can reach count. If they use
anything else, such as lists, maps, floats, generic functions or `Console`, the whole
program compiles through Rust as usual and a note on stderr says why:

```text
Compiled with Rust instead: main.ubi:3: `length`
```

Values, faults and exit codes are the same either way. Cranelift optimizes less
than rustc, so leave `--fast` off for releases.

On one Windows PC, a build after a one-line edit took this long:

| Program | `--backend native` | With `--fast` |
| --- | ---: | ---: |
| 500 integer functions | 2.84 s | 0.24 s |
| 2,000 integer functions | 10.13 s | 0.44 s |
| 500 string functions | 14.00 s | 0.30 s |
| 2,000 string functions | 48.71 s | 0.67 s |
| 500 functions with records and `match` | 11.01 s | 0.37 s |
| 2,000 functions with records and `match` | 45.34 s | 1.02 s |

The first fast build also compiles a small runtime with rustc, which takes about
half a second, and keeps it in `cache/native` under Ubi's data folder. It links with
Microsoft's linker on Windows and `cc` elsewhere, both of which Rust needs too.
macOS has not been tested.

For desktop builds, use a CLI built from a local checkout and a fresh output
directory. The generated project depends on that checkout.

```powershell
ubi build examples/components/button.ubi --root ubi-ui --backend desktop --out-dir target/button
cargo run --manifest-path target/button/desktop/Cargo.toml
```

See the [host integration guide](DEVELOPER.md#compiled-platforms)
for browser and mobile examples, toolchain requirements and limitations.

From the repository root, build the existing factorial example as Rust:

```powershell
ubi build examples/core/control.ubi --backend rust --out-dir target/ubi-rust
rustc --edition 2021 --crate-type lib -O target/ubi-rust/ubi.rs --out-dir target/ubi-rust
```

The first command writes standalone Rust source. The second uses an installed
Rust toolchain to produce a library. A Rust host can call
`ubi::ubi_factorial(5)` and receive `Ok(120)`. Each exported function returns
a `Result` so the host can handle runtime faults such as integer overflow.
For library builds use an explicit source file or a project with `--target cli`. The preview
does not change `ubi run`, `ubi dev`, or application packaging.

Inspect a checked public interface without running code or generating artifacts:

```powershell
cargo run -- inspect main.ubi --root examples/foundations --json
```

The versioned JSON lists reachable modules and exact source revisions, imports,
exported functions/records/enums, resolved types, generic constraints, async flags,
declared effects and adjacent `///` documentation. Private implementations are
omitted. Invalid programs return the existing compiler diagnostics instead of
partial summaries. Nominal types include their defining source ID. The library's
filesystem-independent `Compiler::inspect()` returns the same serializable summary.
See [the summary contract](../SPEC.md#checked-module-summaries-2026-10-29).

Preview a checked function-body edit, then save it explicitly:

```powershell
cargo run -- edit main.ubi --root my-app --request body-edit.json --json
cargo run -- edit main.ubi --root my-app --request body-edit.json --apply --json
```

Create `body-edit.json` with the module revision returned by `inspect`:

```json
{
  "schemaVersion": 1,
  "sourceId": "main.ubi",
  "function": "answer",
  "sourceRevision": "sha256:<copy the current 64-digit hash>",
  "body": "{ 42 }"
}
```

Preview returns a unified diff without writing files. Apply checks the entire
candidate graph and rechecks source revisions before saving; stale requests,
invalid blocks and compiler errors leave the proposed edit unapplied. Bytes
outside the selected body stay unchanged. Requests replace one complete block;
signatures, renames and multi-file edits remain outside this command's scope.
For library integrations use `Compiler::prepare_function_body_edit()`.
See [the edit contract](../SPEC.md#revision-checked-function-body-edits-2026-10-29).

Current support includes typed variables/functions, records, immutable tuples/lists,
`Option`/`Result`, generics, immutable maps, user-defined enums and exhaustive matching, loops/ranges, snapshot
closures, collection helpers, and pure string/math/conversion utilities. Record fields and collection
elements stay immutable; updates create new values:

```ubi
record Task { title: string, completed: bool }
fn complete(task: Task) -> Task {
    Task { ...task, completed: true }
}
```

The example project includes `createTask` and `completeTask`. JavaScript hosts
pass record arguments as JSON text and receive frozen field objects:

```js
import { createTask, completeTask } from "./.ubi-build/web/src/main.mjs";
const task = createTask(1, "Try Ubi");
const done = completeTask(JSON.stringify(task));
// task.completed remains false; done.completed is true.
```

Primitive arguments pass directly. Record, list, Option, and enum arguments use
serialized JSON; returned aggregates are frozen. See [host encoding](../SPEC.md#15-programming-foundations-2026-10-03)
for validation and representation; [enum encoding](../SPEC.md#16-user-defined-enums-2026-10-04)
uses exact `tag`/`values` envelopes. Console/storage host access uses opaque
capabilities and checked function effects. Async functions support immediate
await with checked storage/HTTP effects. Immutable tuples support destructuring;
see the [tuple example](../examples/tuples/README.md). Classes remain a future slice.

```powershell
cargo run -- check main.ubi --root path/to/project
cargo run -- build main.ubi --root path/to/project
```

## Programming foundations

Run the [foundation example](../examples/foundations/README.md):

```powershell
cargo run -- run main.ubi --root examples/foundations
```

```ubi
export fn main() -> int {
    let values = [1, 2, 3, 4];
    let doubled = map(values, (value: int) => value * 2);
    let selected = filter(doubled, (value: int) => value > 4);
    let mut total = 0;
    for (value in selected) {
        total = total + value;
    }
    total
}
```

The result is `14`. Indexing returns `Option<T>`; handle both outcomes:

```ubi
fn firstOrZero(values: List<int>) -> int {
    match (values[0]) {
        Option.Some(value) => value,
        Option.None => 0,
    }
}
```

Use `let values: List<int> = [];` for an empty list. `append` and `set` create new
lists; `map`, `filter`, `find`, and `fold` process them with typed callbacks.
`for` accepts lists, Unicode scalar strings, and lazy `range(start, end)` values.
`while`, `break`, and `continue` support ordinary iterative programs.

String helpers include `length`, `contains`, `startsWith`, `endsWith`, `trim`,
`split`, `join`, `replace`, and scalar-indexed `slice`, `indexOf` and `lastIndexOf`. Math includes `abs`,
`min`, `max`, `clamp`, rounding, square roots, powers, trig, `log`, and `exp`.
Conversions are explicit: `toFloat`, `toInt`, `parseInt`, `parseFloat`, `toString`.
Parsing and float-to-int conversion return Option; `toString` accepts int, bool,
or string. See [the contracts](../SPEC.md#15-programming-foundations-2026-10-03).

In a function returning Option, `?` unwraps Some or returns None immediately.
For example, this function accepts two integer strings and returns their sum.

```ubi
export fn sum(a: string, b: string) Option<int> {
    Option.Some(parseInt(a)? + parseInt(b)?)
}
```

For dates, `parseIsoDate("2024-02-29")` from `@ubi/date` returns
`Option.Some((2024, 2, 29))`. Invalid dates and noncanonical input return None.

## User-defined enums

Declare typed variants and handle every case:

```ubi
enum Shape { Point, Rectangle(int, int) }
fn area(shape: Shape) -> int {
    match (shape) {
        Shape.Point => 0,
        Shape.Rectangle(width, height) => width * height,
    }
}
```

Enums support imports, nested patterns, immutable payloads, and structural
equality. Run the [enum example](../examples/enums/README.md):

```powershell
cargo run -- run main.ubi --root examples/enums
```

It prints `enums: rectangle=12, total=22`.

## Generics, errors, maps, and host access

```ubi
record Box<T> { value: T }
fn identity<T>(value: T) -> T { value }
fn parsed(text: string) -> Result<int, string> {
    match (parseInt(text)) {
        Option.Some(value) => Result.Ok(value),
        Option.None => Result.Err("Invalid integer"),
    }
}
fn doubled(text: string) -> Result<int, string> {
    let value = parsed(text)?;
    Result.Ok(value * 2)
}
```

Generic arguments follow inputs and expected types; generic bodies cannot assume
arithmetic/equality support for T. `?` unwraps Ok or returns Err from its named
function with the same error type. Concrete exported wrappers define JavaScript
host argument types.

`Map<K,V>` accepts int/bool/string keys. `mapEmpty`, `mapSet`, `mapGet`,
`mapHas`, `mapRemove`, `mapKeys`, `mapValues`, and `length` preserve immutable
values and insertion order. Large maps find keys by hash since 0.6. Map host
arguments use serialized entry arrays;
Result uses the enum tag/values envelope.

Run focused examples:

```powershell
cargo run -- run main.ubi --root examples/generics
cargo run -- run main.ubi --root examples/results
cargo run -- run main.ubi --root examples/maps
cargo run -- build main.ubi --root examples/host
node examples/host/run.mjs
```

The [host example](../examples/host/README.md) grants console output and an
in-memory string store. Ubi receives `Console`/`Storage` tokens explicitly;
named functions declare `effects(console, storage)`. Trusted adapters return
typed Result JSON. Missing effects, effectful callbacks, and capability escapes
are compile errors. CLI JSON never grants authority. See [contracts](../SPEC.md#17-basic-generics-2026-10-05).

## Chaining calls

Write `values.filter(...).map(...)` to read transformations in order.
The value before the dot becomes the first argument of the call.

```ubi
fn scaledTotal(values: List<int>, scale: int) -> int {
    values
        .filter(value => value > 0)
        .map(value => value * scale)
        .fold(0, (total, value) => total + value)
}
```

`[3, -2, 5].scaledTotal(scale: 2)` gives `16`.
`"  Ubi  ".trim().asciiUpper()` gives `"UBI"`.
Chaining works with builtins and functions declared or imported in the module.
If a record has a callback field with the same name as a function,
`record.callback(x)` calls the field. Existing `|>` expressions remain valid.

## Typed function values

Use JavaScript-style arrows when Ubi knows the input types. One parameter
can omit parentheses. Multiple parameters use parentheses, and a block
body can use `return`.

```ubi
record User { name: string, active: bool }

fn activeNames(users: List<User>) -> string {
    users
        .filter(user => user.active)
        .map(user => user.name)
        .join(", ")
}

fn total(values: List<int>) -> int {
    let double: fn(int) -> int = n => { return n * 2; };
    values.map(double).fold(0, (sum, n) => sum + n)
}
```

For a standalone arrow without an expected signature, annotate the parameter
as in `let double = (n: int) => n * 2;`. Ubi checks arrows at compile time.

Use `fn(int) -> int` to annotate pure callbacks, return captured functions, or
store functions in records, lists, Options, Results and map values:

```ubi
fn add(amount: int) -> fn(int) -> int {
    (value: int) => value + amount
}

fn twice(transform: fn(int) -> int, value: int) -> int {
    transform(transform(value))
}
```

Ubi modules can export/import these signatures. Public host calls require
signatures without function values; use a concrete Ubi wrapper for host entry.
Captures remain snapshots, calls share runtime budgets, and effectful/async
functions cannot become callbacks. Run the [function-values example](../examples/function-values/README.md)
with `cargo run -- run main.ubi --root examples/function-values`; it returns `28`.
See [the function-value contract](../SPEC.md#23-typed-pure-function-values-2026-10-14).

Tuples group different types without a record declaration: `(int, string)` and
`(3, "ready")`. Destructure with `let (count, label) = pair;` or nested match
patterns. A singleton needs a trailing comma; `()` remains unit. The
[tuple example](../examples/tuples/README.md) combines generic imported functions,
destructuring and Result tuple payloads:

```powershell
cargo run -- run main.ubi --root examples/tuples
```

`T: Equatable` permits equality in generic functions and aggregates while
rejecting function/capability-containing instantiations:

```ubi
fn equal<T: Equatable>(left: T, right: T) -> bool {
    left == right
}
```

`T: Comparable` adds numeric comparisons to equality. This works for both
`[3, 1, 2].atLeast(2)` and `[0.5, 1.5].atLeast(1.0)`. Each call uses one
numeric type throughout.

```ubi
fn atLeast<T: Comparable>(values: List<T>, minimum: T) -> List<T> {
    values.filter(value => value >= minimum)
}
```

The [constrained collection example](../examples/constraints/README.md) shares list
membership, deduplication and frequency counting across element types. Run it
with `cargo run -- run main.ubi --root examples/constraints`.

## Run a program

Async named functions declare their resolved return type. `run` awaits async
exports; Ubi callers immediately await direct async calls:

```ubi
async fn twice(value: int) -> int { value * 2 }
export async fn main() -> int { await twice(21) }
```

Use `(await operation())?` to propagate a Result. Async storage and HTTP require
explicit capabilities and declared effects; cancellation comes from the host's
AbortSignal. See the [async example](../examples/async/README.md) and
[language contract](../SPEC.md#21-v1-asynchronous-application-profile-2026-10-09).

Define an exported entry function in `main.ubi`:

```ubi
export fn main() -> string {
    "Hello from Ubi!"
}
```

Compile and execute it with Node.js installed on PATH:

```powershell
cargo run -- run main.ubi
```

The command prints `Hello from Ubi!`. After installing the CLI with
`cargo install --path .`, use `ubi run main.ubi` directly.
Select another exported function or pass JSON arguments:

```powershell
cargo run -- run --root examples/project --target cli --function greeting
cargo run -- run --root examples/project --target cli --function createTask --args '[1,"Try Ubi"]'
```

`run` builds fresh modules before invoking the function. Config selection works
like `build`; omit the entry to use `ubi.json`. Strings print as text, other
values print as JSON, and unit prints nothing. Record inputs use serialized JSON
strings inside the argument array. Compiler/runtime failures exit nonzero.

## Limits

A program that exceeds a limit stops with `UBI-R0005` and a message naming it.

| Host | Nested calls | Work limit |
| --- | --- | --- |
| `ubi run`, `ubi test`, `ubi ui`, packaged desktop and CLI apps | 1,000 | none |
| JavaScript and compiled Rust/Wasm output | 1,000 | none |
| Compiled Android and iOS output | 250 | none |
| `ubi serve` and packaged servers | 1,000 | 100,000,000 steps per handler or middleware call; `--max-steps N` changes it |
| Website playground | 32 | 1,000,000 steps |

Each active function or closure counts as one nested call. A step is one evaluated
expression, statement, collection item or function call. Values returned to the
interpreter's host, including CLI output, are limited to 4 MiB of text. Without a work limit, an
infinite loop runs until you stop it, and in a desktop app it freezes the window.

Lists, records, maps, tuples, options and enums can nest 32 levels deep on every host.

Native executables, Windows desktop apps and phone code built by `ubi` run on a
64 MiB stack. Desktop apps on macOS and Linux use the system's main stack, usually
8 MiB, and Wasm modules reserve 8 MiB. If you compile generated `ubi.rs` yourself, call it from a thread
with 64 MiB of stack, in release builds too. On a smaller stack, deep recursion
can crash the process before it reaches the limit. So can functions that hold
very large records, on any fixed stack. JavaScript engines with a small stack
can stop earlier, with the same error.

## Run without Node.js

Choose the built-in interpreter when only the Ubi CLI is available. The
following commands use Bash or PowerShell 7.3+ with its default native argument
passing:

```powershell
ubi run main.ubi --engine interpreter
ubi run main.ubi --engine interpreter --function greeting --args '["Ada"]'
```

No JavaScript is generated or run. The interpreter applies its
[nested call](#limits) and JSON size limits. Pass JSON objects and arrays directly for aggregate
arguments. The default engine remains Node for existing projects.

The file report example grants only named files. From the checkout root, choose
a new output filename each time:

```powershell
ubi run examples/node-free/report.ubi --engine interpreter --args '["Daily report"]' --read-file input=examples/node-free/notes.txt --create-file output=report.txt
```

On Windows PowerShell 5.1, use stop-parsing mode to preserve the JSON quotes:

```powershell
ubi --% run examples/node-free/report.ubi --engine interpreter --args "[\"Daily report\"]" --read-file input=examples/node-free/notes.txt --create-file output=report.txt
```

A `Storage` parameter is supplied by the host; don't include it in `--args`.
File paths are relative to the current directory. A read grant accepts UTF-8
regular files up to 1 MiB; a create grant can write up to 1 MiB to a new file.
Existing files aren't overwritten. Unlisted keys and removal are denied. The
interpreter CLI does not grant console or network capabilities.


### Read terminal errors

Compiler errors include a short name, a stable code, and a source location:

```text
[error UBI0010: Unknown name]
Unknown name: missing
  --> src/main.ubi:7:9
```

In 0.6 development, errors for misspelled names and fields suggest the closest
one, for example ``Unknown name: totla. Did you mean `total`?``. An incomplete
`match` names the missing cases.

In a terminal, the message also shows the source line:

```text
✗ error: Unknown name (UBI0010)
  Unknown name: missing
  --> src/main.ubi:7:17

  7 │     let total = missing;
    │                 ^^^^^^^
```

Line and column start at 1. The built-in interpreter also shows the Ubi
location of runtime faults when available. The Node runner reports the fault
without guessing a location in the original source. Use `--json` for the
unchanged machine-readable compiler diagnostics with UTF-8 byte offsets.

### Generate a native Android app

```sh
rustup target add aarch64-linux-android
ubi build examples/node-free/mobile.ubi --backend android --app --out-dir target/phone
gradle -p target/phone/android assembleDebug
```

Open the generated Android project in Android Studio or use Gradle 8.14.3
with JDK 21, Android SDK 36, NDK 27.1.12297006 and CMake 3.22.1.
Install the debug APK from `android/build/outputs/apk/debug/` on a device
supporting arm64-v8a. Change the application ID before distributing it.
The native Activity runs scalar `main()` at launch and on demand. It displays
the UTF-8 result or fault code, up to 4 MiB. Use a fresh output directory
for regeneration. Without `--app`, the compiler still emits the archive and header.

### Render Ubi UI on Android and iOS

```sh
rustup target add aarch64-linux-android aarch64-apple-ios
ubi build examples/mobile.ubi --root ubi-ui --backend android --app --ui --state-key reading-v1 --out-dir target/reading
gradle -p target/reading/android assembleDebug
ubi build examples/mobile.ubi --root ubi-ui --backend ios --app --ui --state-key reading-v1 --out-dir target/reading
```

The [reading log](../ubi-ui/examples/mobile.ubi) uses Ubi's synchronous
`init`, `view` and `update` exports. Build from a local checkout with Cargo
and the Rust target installed. The generated app contains a compiled Rust
reducer and native Android or SwiftUI controls. Switch pages, change the
reading increment and reopen the app to see the saved model. Omit
`--state-key` to keep the model in memory. Preferences store the entire
model in plaintext, so keep secrets out of persisted models.
Open `target/reading/ios/UbiApp.xcodeproj` on a Mac to build for an iOS
device. The example includes a responsive grid, radio choices, disclosure,
format picker and reset confirmation. See [mobile UI support](DEVELOPER.md#compiled-mobile-ui).

Try [Ubi Tasks](TASKS.md) for an offline task list on web, desktop,
Android and iOS. Its mobile profile adds task links, local snapshots,
an asynchronous HTTPS example, camera capture, location and notifications.
The walkthrough includes web hot reload, Android deployment and release builds.

### Generate a native iOS app

```sh
rustup target add aarch64-apple-ios
ubi build examples/node-free/mobile.ubi --backend ios --app --out-dir target/phone
```

Open `target/phone/ios/UbiApp.xcodeproj` on a Mac. Set a unique bundle ID
in `App.xcconfig`, choose a signing team in Xcode and run on an iOS 16+
device. The SwiftUI shell shares the Android result and rerun behavior.
The archive targets physical ARM64 devices. Simulator builds are unsupported.

### Write to the native console

```sh
ubi build examples/node-free/console.ubi --backend native
./.ubi-build/ubi-app "hello world" second
```

Declare `console: Console` as the last parameter of `main` and add
`effects(console)`. Each `consoleLog(console, text)?` writes one line.
Return `Result.Ok(())` to finish without printing an extra line.
See [console.ubi](../examples/node-free/console.ubi) for the complete program.

### Build a standalone CLI that accepts arguments

Export a synchronous `main(args: List<string>)` returning a scalar (int, float,
bool, string, or unit) or `Result<string, string>`. The executable passes
arguments in order, including empty strings and flags; your program owns their
meaning. Invalid UTF-8 arguments exit with code 2. This entry point does not grant file access.

```powershell
ubi build examples/node-free/argv.ubi --backend native --out-dir argv-build
.\argv-build\ubi-app.exe 'two words' --help
```

The example prints `two words|--help`. On Linux or macOS, run
`./argv-build/ubi-app` instead.

Return `Result<string, string>` to reject bad input.
`Result.Ok(text)` prints to stdout and exits with code 0. `Result.Err(text)`
prints to stderr and exits with code 2. `ubi run` follows the same rule for
`main`.

```ubi
export fn main(args: List<string>) -> Result<string, string> {
    if (length(args) == 1) {
        Result.Ok("Hello, " + join(args, ""))
    } else {
        Result.Err("Usage: hello NAME")
    }
}
```

### Build the report as a standalone executable

From the checkout root on Windows:

```powershell
ubi build examples/node-free/report.ubi --backend native --out-dir report-build
.\report-build\ubi-app.exe 'Daily report' --read-file input=examples/node-free/notes.txt --create-file output=report.txt
```

On Linux or macOS, use `./report-build/ubi-app` in the second command.
Build on the target OS with Rust installed. Only the generated executable is
needed at runtime; it does not need Ubi, Node.js, or Rust.

The native report entry point is an exported synchronous
`main(string, Storage) -> Result<string, HostError>`. Pass the title as
the first argument, then repeat file-grant flags as needed. Read and create
grants are separate: a create grant cannot read an existing file. The output
must be new. On success the executable prints the returned string; runtime
or host errors exit with code 1 and invalid arguments with code 2.

## Develop a web app

Start the clickable task demo:

```powershell
cargo run -- dev --root examples/project
```

Open `http://127.0.0.1:3000/` in your browser. Add a task and complete it;
both operations call compiled Ubi functions. Edits to `.ubi`, HTML, CSS, and
JavaScript rebuild and reload the page. Compilation errors appear in the page;
fixing them restores the app. Press Ctrl+C to stop. Use `--port 3001` if needed.
Node.js is not required for `dev`.

For your own project, put the interface in `web/index.html`, with CSS/JavaScript
alongside it. Import generated Ubi modules using
`/__ubi/modules/<source-path>.mjs`. For example, `src/main.ubi` becomes
`/__ubi/modules/src/main.mjs`. Run `ubi dev` after installing the updated CLI,
or `cargo run -- dev main.ubi` for an explicit entry.

The server listens only on localhost and serves public web assets and current
generated modules. The demo's list lives in browser memory and resets on reload;
Ubi creates/updates each record; this demo keeps its collection in JavaScript.
Config changes require restarting the server.

## Project config

For a complete animated landing page with a live Ubi-powered orbit demo, run:

```powershell
cargo run -- dev --root examples/landing-page --port 3017
```

Open `http://127.0.0.1:3017/`. See the [landing page example](../examples/landing-page/README.md)
for source and interaction details.

Put `ubi.json` in an application's root to declare where its shared logic runs:

```json
{
  "schemaVersion": 1,
  "name": "hello-ubi",
  "entry": "src/main.ubi",
  "targets": ["web", "mobile", "desktop", "cli"]
}
```

Declare one or several targets. Select one when the project has multiple targets:

```powershell
cargo run -- check --root examples/project --target web
cargo run -- build --root examples/project --target web
```

The runnable [example](../examples/project/ubi.json) emits its shared modules to
`.ubi-build/web/`. With a single declared target, `--target` is optional. Running
`ubi check` or `ubi build` inside a project reads its `ubi.json`; `--out-dir` can
override the build directory. Explicit source commands above still work.

API projects made with `--template api` have no `ubi.json`, because `server` is a
package and preview target, not a project target. In 0.6 development, `ubi check`,
`ubi inspect` and `ubi fmt` use `main.ubi` there. In 0.5, name the file, as in
`ubi check main.ubi`.

By default all targets produce JavaScript ES modules. `build` emits shared logic; `package`
adds the project's public interface and selected web, CLI or mobile host. Desktop
packages are native executables.
`init` supplies complete hosts for a new application. The config validates target
names, source paths, and schema version.
See [the config contract](../SPEC.md#13-project-configuration) for details.

## Windows file recognition

Run once from the repository:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/register-windows.ps1
```

Windows recognizes `.ubi` as **Ubi source file**, uses the editor's icon, and
opens files in installed VS Code (or Notepad when VS Code is unavailable).
Choose another editor with `-EditorPath 'C:\path\editor.exe'`; preview registration
with `-WhatIf`. Registration applies to the current user and requires no admin
access. Existing default choices are preserved; use **Open with > Choose another
app** if you want to change them. Opening a file edits source; compile with the
commands above.

Registration follows Microsoft's [file association guidance](https://learn.microsoft.com/en-us/windows/win32/shell/fa-file-types).

## Development commands

`ubi help` lists every command, and `ubi check --help` shows the options of one
with an example. Both work outside a project, print to stdout and exit with
code 0 (0.6 development). In 0.5, `ubi` lists the commands but `--help` after a
command is an error.

`ubi doc lib.ubi > API.md` writes checked export signatures and doc comments.
`ubi test --watch` reruns the selected suite when the entry or its imported
sources change. Add `--filter NAME` to narrow the suite. Ctrl+C stops polling.

## Connect an AI agent

`ubi skill` and `ubi mcp` need Ubi 0.5 or newer.

### `ubi skill`

An agent skill is a folder of instructions that an AI agent opens when a task needs it. `ubi skill` writes the Ubi skill into the current project, once for each place agents look:

| Folder | Read by |
| --- | --- |
| `.agents/skills/ubi` | Codex, Cursor, GitHub Copilot, Gemini CLI, Cline, OpenCode, Windsurf, Zed and other agents that share this folder |
| `.claude/skills/ubi` | Claude Code |

| Option | Effect |
| --- | --- |
| `--global` | Installs into your home folder, so every project has it |
| `--dir <folder>` | Installs into another skills folder, for agents that use their own, such as `.continue/skills` |
| `--force` | Replaces copies that you edited or that came from another version |

Without `--force`, Ubi stops before changing anything if an installed file differs. After updating Ubi, run `ubi skill --force` to update the skill.

The skill is plain Markdown in [`skills/ubi`](../skills/ubi/SKILL.md). It follows the open [Agent Skills format](https://agentskills.io), so you can also copy the folder by hand. That works with Ubi 0.4.0 too.

### `ubi mcp`

`ubi mcp` is a server for the [Model Context Protocol](https://modelcontextprotocol.io). It gives an agent these tools:

| Tool | What it does |
| --- | --- |
| `ubi_docs` | Finds how something is written, with examples |
| `ubi_check` | Finds errors in a project or in a piece of code |
| `ubi_run` | Runs a function and returns its result |
| `ubi_test` | Runs a project's tests |
| `ubi_api` | Shows real signatures from a project and its packages |
| `ubi_format` | Formats files. The only tool that changes your project. |
| `ubi_packages` | Lists packages by name |

Your agent's program starts the server. You don't run it yourself.

```sh
# Claude Code
claude mcp add ubi -- ubi mcp

# Codex
codex mcp add ubi -- ubi mcp
```

Most other programs use a JSON file, such as `.cursor/mcp.json` for Cursor:

```json
{
  "mcpServers": {
    "ubi": { "command": "ubi", "args": ["mcp"] }
  }
}
```

VS Code uses `.vscode/mcp.json` and calls the outer key `servers`.

- The server runs on your computer and talks only to the program that started it. It has no network port.
- Tools take `root`, the absolute path of a project. Without it they use the folder the server was started in, except `ubi_format`, which always needs it.
- Programs run in the interpreter without files, network or console access. They stop after 30 seconds, or after `timeout_seconds`, up to 600. Your agent's program may have a shorter limit of its own.
- `source` runs one file on its own. For code with packages or other files, pass `root` and `file`.
- It supports protocol version 2026-07-28 and the older versions that start with `initialize`, from 2024-11-05 to 2025-11-25.

## Registry updates

With `UBI_REGISTRY` set, `ubi add @local/math@^1.2.3` accepts compatible
releases up to the next major version. For zero majors the first nonzero
component stays fixed. Use `~1.2.3` for patch updates only. Installs restore
the exact lock. Run `ubi outdated` to compare pins with available releases.
`ubi update [NAME]` advances ranged pins only. It requires unmodified installed
files and unchanged file layouts. Upgrade dependencies first when a release
requires a newer dependency.
