# Building Ubi apps

## Choose a starter

| Goal | Command |
| --- | --- |
| Desktop app | `ubi new my-app --template desktop` |
| The same screen on web, desktop and mobile | `ubi new my-app --template universal` |
| JSON API with SQLite | `ubi new my-app --template api` |
| Command-line program | `ubi new my-app --template cli` |
| Package for others | `ubi new my-app --template library` |

Run `ubi test` in the new folder before you edit. `ubi.json` names the first file and the targets:

```json
{
  "schemaVersion": 1,
  "name": "todo",
  "entry": "src/main.ubi",
  "targets": ["desktop"]
}
```

## How a screen works

- `Model` holds all data the screen needs.
- `view(model)` turns it into a screen and never changes anything.
- `update(model, event)` returns the next model after the user did something.
- Every control has a key. Keys must be unique and stay the same between drawings, so build them from an ID, not from a position.

`Event.Activate(message)` is a click. `Event.Input(message, text)` is typing. End the `match` with `_ => model`.

## A complete app that saves data

Install the storage package with `ubi add @ubi/storage`. `step` decides what happens and has no services, so tests can call it. `update` calls it and saves.

```ubi
// src/main.ubi
import { View, Event, Prop, Space, ButtonVariant } from "../ubi_modules/@ubi/ui/core.ubi";
import { window, column, row, heading, text, textInput, button } from "@ubi/ui";
import { readJson, writeJson } from "@ubi/storage";

export record Task { id: int, title: string, done: bool }
export record Model { tasks: List<Task>, draft: string, problem: string }
export enum Message { EditDraft, Add, Toggle(int) }

fn decode(saved: string) -> Option<List<Task>> { jsonDecode(saved) }

export fn init(store: Storage) -> Model effects(storage) {
    match (readJson(store, "tasks", decode)) {
        Result.Ok(saved) => Model { tasks: saved ?? [], draft: "", problem: "" },
        Result.Err(_) => Model { tasks: [], draft: "", problem: "Could not read your tasks." }
    }
}

export fn update(model: Model, event: Event<Message>, store: Storage) -> Model effects(storage) {
    let next = step(model, event)
    if next.tasks == model.tasks { return next }
    match (writeJson(store, "tasks", next.tasks)) {
        Result.Ok(_) => next,
        Result.Err(_) => Model { ...next, problem: "Could not save. Try again." }
    }
}

export fn step(model: Model, event: Event<Message>) -> Model {
    match (event) {
        Event.Input(Message.EditDraft, value) => Model { ...model, draft: value },
        Event.Activate(Message.Add) => add(model),
        Event.Activate(Message.Toggle(id)) => Model {
            ...model,
            tasks: model.tasks.map(task => if task.id == id { Task { ...task, done: !task.done } } else { task })
        },
        _ => model
    }
}

fn add(model: Model) -> Model {
    let title = trim(model.draft)
    if title == "" { return Model { ...model, problem: "Write a task first." } }
    let last = model.tasks.fold(0, (high, task) => if task.id > high { task.id } else { high })
    let task = Task { id: last + 1, title: title, done: false }
    Model { tasks: append(model.tasks, task), draft: "", problem: "" }
}

fn taskRow(task: Task) -> View<Message> {
    let id = toString(task.id)
    let label = if task.done { "Undo" } else { "Done" }
    row("task-" + id, [Prop.Gap(Space.Md)], [
        text("title-" + id, task.title),
        button("toggle-" + id, label, Message.Toggle(task.id), [Prop.Variant(ButtonVariant.Outline)])
    ])
}

export fn view(model: Model) -> View<Message> {
    let open = model.tasks.filter(task => !task.done).length()
    window("app", [Prop.Padding(24), Prop.Gap(Space.Lg)], [
        heading("title", f"{open} to do", 1),
        textInput("draft", "New task", model.draft, Message.EditDraft, []),
        button("add", "Add", Message.Add, []),
        text("problem", model.problem),
        column("list", [Prop.Gap(Space.Sm)], model.tasks.map(taskRow))
    ])
}
```

```ubi
// tests/main.ubi
import { Model, Message, Task, step } from "../src/main.ubi";
import { Event } from "../ubi_modules/@ubi/ui/core.ubi";

export fn test_add_then_finish() -> bool {
    let empty = Model { tasks: [], draft: "  Call Ada ", problem: "" }
    let added = step(empty, Event.Activate(Message.Add))
    let done = step(added, Event.Activate(Message.Toggle(1)))
    done.tasks == [Task { id: 1, title: "Call Ada", done: true }] && added.draft == ""
}

export fn test_blank_task_is_refused() -> bool {
    let blank = Model { tasks: [], draft: "   ", problem: "" }
    let next = step(blank, Event.Activate(Message.Add))
    length(next.tasks) == 0 && next.problem != ""
}
```

Run it with `ubi ui src/main.ubi --db data.sqlite`. `ubi dev --desktop` gives no access to services, so use it only for apps without `Storage` or `Http`. Add `*.sqlite*` to `.gitignore`.

## Find a component

`ubi doc src/main.ubi` lists every component of `@ubi/ui` with its parameters. Search that output for a name such as `dialog`, `tabs` or `checkbox`, and for `enum Prop` to see the settings. Don't invent components. All of them are shown on https://ubi-lang.vercel.app/components.html.

## Web requests

`ubi add @ubi/http` gives `getJson(client, url, decode)` for an `async fn` that takes `client: Http` and declares `effects(http)`. Each site must be allowed at launch with `--allow-origin https://example.com`.

## Package and share

```sh
ubi check
ubi test
ubi package --target desktop --services --app-name todo
```

The program is in `.ubi-dist/desktop/standalone/`. Add `--check` when you start it to test the startup without opening a window. With Ubi 0.4, start an app that saves data with `--db data.sqlite`. From 0.5 it finds its own folder and opens with a double click.

| Target | Command | Result |
| --- | --- | --- |
| Website | `ubi package --target web` | A folder for a web server |
| API | `ubi package --target server --standalone` | One server program |
| Command line | `ubi package --target cli --standalone` | One command-line program |

A program only runs on the kind of computer it was built on. The full reference is at https://ubi-lang.vercel.app/REFERENCE.md.
