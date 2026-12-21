# Build an app in a separate repo with Ubi

This guide targets the pre-1.0 Windows checkout at `C:\github-projects\ubi-lang`. You can copy this file into your own repo. Use PowerShell. No compiler sources belong in your app.

| Goal | Start here | What runs it |
| --- | --- | --- |
| Desktop app with UI and logic written in Ubi | Sections 1–4 | Ubi's native UI runtime |
| Local JSON API with SQLite | Sections 1 and 5 | Ubi CLI and Node.js |
| Web or mobile app | Section 6 | Platform host files are still required |

## 1. Select the current compiler

Run this **from your app repo**, once per new PowerShell session. The full path avoids picking up an older installed CLI. The build command is only needed when the file is missing, the compiler changes, or the CLI reports that native UI is disabled.

```powershell
$source = 'C:\github-projects\ubi-lang'
$ubi = "$source\target\debug\ubi.exe"
# Build or refresh with Rust/Cargo if needed
cargo build --locked --manifest-path "$source\Cargo.toml" --features native-ui --bin ubi
& $ubi info @ubi/ui
```

Keep using `& $ubi` below. Each command runs in the current folder. A plain `cargo build` in the compiler checkout can replace this binary with a build without native UI.

## 2. Start a native desktop app

From an empty app repo, generate a working counter. Skip these setup commands if you already generated it.

```powershell
& $ubi add @ubi/ui
& $ubi generate counter
& $ubi check src/counter.ubi
& $ubi test tests/counter.ubi
& $ubi ui src/counter.ubi
```

Click the button to increment. Close the window to return to PowerShell. You can run `& $ubi ui src/counter.ubi --smoke` for an automatic startup and exit check.

- `src/counter.ubi` is editable app code. `tests/counter.ubi` tests the update function without a window.
- Commit your source, tests and `ubi.lock.json`. Add `ubi_modules/`, `.ubi-build/`, `.ubi-dist/` and `*.sqlite*` to your existing `.gitignore`.
- After cloning, use `& $ubi install` to restore pinned packages, then `& $ubi verify`. Avoid editing installed files under `ubi_modules/`.
- Use forward slashes in Ubi imports. Run commands from the project root. An explicit entry like `src/counter.ubi` works without `ubi.json`.

## 3. Build a screen with input and state

Create **`src/main.ubi`** next to the counter. This screen displays a live greeting and has a reset button.

```ubi
import { View, Event, Prop, Space } from "../ubi_modules/@ubi/ui/core.ubi";
import { window, column, text, textInput, button } from "@ubi/ui";

export enum Message { EditName, Reset }

export fn init() -> string { "" }

export fn update(model: string, event: Event<Message>) -> string {
    match (event) {
        Event.Input(Message.EditName, value) => value,
        Event.Activate(Message.Reset) => "",
        _ => model
    }
}

export fn greeting(name: string) -> string {
    let clean = trim(name);
    if (clean == "") { "Hello!" } else { "Hello, " + clean + "!" }
}

export fn view(model: string) -> View<Message> {
    window("app", [], [
        column("form", [Prop.Gap(Space.Sm)], [
            text("greeting", greeting(model)),
            textInput("name", "Your name", model, Message.EditName, []),
            button("reset", "Reset", Message.Reset, [Prop.Width(120)])
        ])
    ])
}
```

Create **`tests/main.ubi`**.

```ubi
import { init, update, greeting, Message } from "../src/main.ubi";
import { Event } from "../ubi_modules/@ubi/ui/core.ubi";

export fn test_greeting() -> bool {
    let edited = update(init(), Event.Input(Message.EditName, " Sam "));
    greeting(edited) == "Hello, Sam!" &&
    update(edited, Event.Activate(Message.Reset)) == ""
}
```

```powershell
& $ubi check src/main.ubi
& $ubi test
& $ubi ui src/main.ubi
```

`ubi test` defaults to `tests/main.ubi`. Run other test entry files explicitly. Restart the native app after edits. The model resets on exit.

### How to extend it

1. **Model** holds state. Replace the single string with a record when you need multiple fields. Return its initial value from `init`.
2. **Message** names actions. Add one case per action, then pass it to a control. Keep each control's string key unique and stable across renders.
3. **update** receives the old state and an event. Return the next state. Handle text with `Event.Input`, buttons with `Event.Activate` and checkboxes with `Event.Toggle`. Keep the fallback for unrelated events.
4. **view** turns state into controls. Keep `init`, `update` and `view` pure and synchronous. The native UI host does not supply HTTP or storage to these functions. Starting a server separately does not connect the screen to it.

For exact signatures, inspect `ubi_modules/@ubi/ui/core.ubi` and `ubi_modules/@ubi/ui/components/`. The compiler checkout has more examples in `ubi-ui/examples/gallery.ubi`. Adapt its relative imports to your installed package.

## 4. Ubi language reference for app code

Put shared logic in **`src/tasks.ubi`**. Import it from a sibling file with `import { Task, openTitles } from "./tasks.ubi";`.

```ubi
export record Task { title: string, done: bool }

export fn openTitles(tasks: List<Task>) -> List<string> {
    tasks.filter(task => !task.done).map(task => trim(task.title))
}

export fn decodeTask(body: string) -> Option<Task> {
    jsonDecode(body)
}
```

- `let` binds a value. Use `let mut` for reassignment. A block's final expression supplies its value. Use `return value;` for early exits.
- Construct a record with `Task { title: "Ship", done: false }`. A list literal is `[task]`. Use `append(tasks, task)` to get a new list.
- `tasks.filter(task => !task.done)` passes the list as the first argument. The compiler infers the arrow parameter from the list.
- `Option<T>` represents presence or absence. `tasks[0]` returns an option. Use `mapGet(params, "id") ?? ""` for a fallback.
- `Result<T, E>` represents success or failure. Match `Result.Ok(value)` and `Result.Err(error)`. Inside a compatible function, `?` propagates a failure or missing value.
- `jsonDecode` uses the expected result type. `jsonEncode` returns `Option<string>`. Validate input before writing it to storage.
- `& $ubi search` lists packages. `& $ubi info @ubi/storage` shows package metadata. `& $ubi add @ubi/storage` installs it. A package cannot grant host capabilities by itself.

## 5. Optional local backend

Use a separate `api/` directory inside your app repo. This example uses Node.js 22.23.4 with built-in SQLite. You write the handlers in Ubi. The starter already includes its dependencies.

```powershell
& $ubi new api --template api
& $ubi test --root api
& $ubi serve --root api --db api/tasks.sqlite
```

In another PowerShell terminal, try the API.

```powershell
$url = 'http://127.0.0.1:3000/tasks/42'
Invoke-RestMethod -Method Put -Uri $url -ContentType 'application/json' -Body '{"title":"Ship","done":false}'
Invoke-RestMethod -Uri $url
Invoke-RestMethod -Method Delete -Uri $url
```

Edit `api/main.ubi`. Its exported `handle` function dispatches by method and path. `route(req.path, "/tasks/:id")` captures path parameters. Use `mapGet(req.query, "q")` for query values and `mapGet(req.headers, "content-type")` for headers. Return `json(status, value)` or `text(status, body)`.

The server binds to loopback only. It accepts UTF-8 bodies up to 1 MiB and rejects foreign origins. It has no authentication or TLS. Use Ctrl+C to stop and restart after edits. Without `--db`, data disappears on exit. Commit the API lockfile. Restore it with `& $ubi install --root api`.

## 6. Web, mobile and further reading

`& $ubi new web-app` scaffolds a multi-target project. `& $ubi dev --root web-app` starts the web preview. `& $ubi new phone --template mobile` scaffolds a mobile host. Both include platform-specific files. For a strict Ubi-only source challenge, start with the desktop screen or the API above.

In the compiler checkout, open `README.md` for syntax and CLI flags, `docs/DEVELOPER.md` for packages and host effects, `ubi-ui/README.md` for UI components, `examples/api/README.md` for the HTTP contract, and `docs/PLATFORMS.md` for platform verification.
