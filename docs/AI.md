# Writing Ubi with an AI coding agent

Use this guide when editing a Ubi application. For compiler work, follow the checkout’s [contribution guide](../CONTRIBUTING.md) and [developer guide](DEVELOPER.md).

## Install the skill or connect the tools

The [Ubi skill](../skills/ubi/SKILL.md) is a shorter guide in the format that most AI agents load by themselves. It has tested examples of the whole language and a complete app that saves data. Copy the `skills/ubi` folder into `.agents/skills/` in your project, or into `.claude/skills/` for Claude Code.

In 0.5 development builds, `ubi skill` does this for you, and `ubi mcp` gives agents tools to check, run and test Ubi. See [Connect an AI agent](REFERENCE.md#connect-an-ai-agent).

## Build a first app

Give the agent this file alongside the project. For a new project, tell it
which platform you want, what one user should be able to do, and what must
survive a restart. Here is a prompt for the universal starter.

> Build a packing list in this Ubi project. Start with web. Let me add an item, mark it packed, filter remaining items and see the count. Reject blank names and handle duplicate names independently. Start with in-memory state and tell me what resets. Inspect the installed APIs first. Test each transition, run the preview and exercise the controls. Then identify a supported persistence option for this target and test it across a restart. Report any missing host support before introducing dependencies or changing targets.

### Identify the starter

Run `ubi --version` and record where the binary came from. This guide matches v0.4.0. A build from source can print the same version as a release, so keep its Git revision with the test results. Avoid updating the compiler during a feature change.

Reuse an existing project. If starting from an empty parent directory, choose one row and enter the new directory before running checks.

| Starter | Create once | Source and runtime |
| --- | --- | --- |
| Shared UI | `ubi new packing --template universal` | Setup's starter. Edit `src/counter.ubi`. The same model and view run with `ubi dev --web` or `ubi dev --desktop`. |
| Custom web host | `ubi new packing --template app` | Edit rules in `src/main.ubi` and browser behavior in `web/`. Run `ubi dev --web`. Inspect the host before changing how data is stored. |
| Local API | `ubi new packing-api --template api` | The entry is `main.ubi` at the root. This starter can lack `ubi.json`. Run `ubi serve --db tasks.sqlite` for local persistence. |

### Build one feature at a time

1. Run `ubi test` and `ubi inspect src/counter.ubi --json`, substituting the actual entry. Check the installed UI exports and example calls before choosing controls. If an API is missing, report the gap with the compiler diagnostic. Avoid inventing widgets or borrowing JS or Rust syntax.
2. Model an item with a stable ID, name and packed flag. Derive the remaining count from the items. Test empty state, whitespace, two equal names, toggling only one ID, and filtering without deleting hidden items. Keep storage and HTTP out of pure transitions.
3. Connect one action to the view. For the shared UI, preserve the `init`, `view` and `update` signatures and handle the actual event payload. Run `ubi check --target web` and `ubi test`. Open the printed preview URL and repeat the test with real controls. Check keyboard access and a narrow window.
4. Decide where data lives before promising persistence. A universal counter starts in memory. A separate API needs a client adapter. Inspect existing host capabilities, origins and error handling first. Native UI reload requires a pure view. Test service-backed behavior in the packaged app where required.
5. Package the chosen target, launch its output outside the source directory and repeat the main action. Report the exact binary, command, platform and observed result. Separate build success, interaction tests and restart checks.

### Verify a local API

Start in a fresh API starter with a disposable database. Run `ubi test` and
`ubi serve --db test.sqlite`. Use the printed address. These examples use
the starter's existing task schema. Adapt the client and server together
if you change it. Never point the write checks at user data.

| Request | Expected result |
| --- | --- |
| `GET /health` | HTTP 200 |
| `PUT /tasks/42` with `{}` | HTTP 400 |
| `PUT /tasks/42` with `{"title":"Pack laptop","done":false}` | HTTP 200 and the saved task |
| `GET /tasks/42` before and after restarting with the same database | The same title and flag both times |

Stop the server with Ctrl+C. The starter supports individual task IDs. A list
screen needs an explicit way to discover IDs. Check [the API example](../examples/api/README.md)
before adding routes. Keep credentials out of source and browser bundles.

### Package a local build

Run only the command for your starter from its project root. Choose a fresh output directory.

```sh
# Universal desktop app with the bundled runtime
ubi package src/counter.ubi --target desktop --standalone --services --out-dir desktop-out

# Local API
ubi package --target server --standalone --out-dir server-out

# Command-line program (v0.3.0 also needs rustc)
ubi package src/main.ubi --target cli --standalone --out-dir cli-out
```

Run `desktop-out/ubi-app --check` for a desktop startup check, then open the
app normally to test interaction. The API executable is `server-out/ubi-server`.
On Windows use `.\desktop-out\ubi-app.exe` or `.\server-out\ubi-server.exe`.
These packages target the current OS and CPU. For web packaging and mobile
prerequisites, see the [reference](REFERENCE.md).

## Give the agent a concrete task

Try this in the [universal starter](universal-starter.md).

> Change the counter to start at zero and increase by two per click. Keep the same UI and event type. Add tests for the initial value and two consecutive clicks. Run the existing tests first, then the new tests before and after the change. Report which targets you checked and whether you opened a preview.

A useful test in `tests/main.ubi` reuses the starter’s imports. It checks two transitions so a hardcoded return value of two cannot pass.

```ubi
export fn test_two_clicks() -> bool {
    let first = update(init(), Event.Activate(Message.Increment))
    let second = update(first, Event.Activate(Message.Increment))
    init() == 0 and first == 2 and second == 4
}
```

This fails on the original starter. Change `model + 1` to `model + 2` in `src/counter.ubi` and update the original single-click expectation to `2`. Both tests should now pass.

## Establish the project context

1. Read local instructions, `ubi.json`, the entry module and the nearest test. Use the declared entry and targets. A standalone file can have no manifest.
2. Run `ubi --version`. Use the project’s pinned compiler when available. For a source build, [build from the checkout](../README.md#install). Record the Git revision too. Different builds can share the same version.
3. In a cloned project with missing locked dependencies, run `ubi install`. Edit application sources. Leave installed copies in `ubi_modules/` and generated output in `.ubi-build/` and `.ubi-dist/` alone.
4. Run the relevant checks before editing. Record existing failures. A fresh universal starter can pass its tests while `ubi fmt --check` reports differences. Since v0.4.0, `ubi fmt` formats only your own files and writes `List<int>` and `-x`. Code formatted with v0.3.0 can fail `ubi fmt --check` until you run `ubi fmt` once. The v0.3.0 formatter also rewrote installed packages, which makes `ubi verify` fail. To restore them, delete `ubi_modules` and run `ubi install`.

## Read types before generating code

From the universal project root, inspect the actual entry point.

```sh
ubi inspect src/counter.ubi --json
```

Find the matching module in `modules`. Read its `exports` for parameter types, return values and effects. Check `offsetUnit` before using spans. UTF-8 byte offsets differ from JavaScript string indices for non-ASCII text. Inspect again after an edit.

| If you need… | Use this pattern |
| --- | --- |
| A new function | `export fn double(n: int) -> int { n * 2 }` returns its last expression. Omit `export` for a private helper. |
| A sibling module | `import { double } from "./math.ubi";` resolves from the importing file. |
| An empty collection | Give the element type explicitly, as in `let ids: List<int> = []`. |
| A possibly missing item | Match `items[0]` with `Option.Some(value)` and `Option.None`. See the [tested example](TOUR.md#handle-an-empty-list). |
| A fallible operation | Read the actual `Result` type. Match both cases or propagate with `?` from a compatible function. |
| UI behavior | Keep state in the model. Send a message from the view and handle the event in `update`. Test the transition directly. |
| Database or HTTP access | Preserve capability parameters and declared effects. Follow the [API example](../examples/api/README.md) for route and storage contracts. |

Check [the reference](REFERENCE.md) for commands and [the specification](../SPEC.md) for semantics. When examples disagree with the selected compiler, reduce the issue to a small file and report the exact diagnostic.

## Verify the change

For the universal counter, run these commands from its root.

```sh
ubi check --target web
ubi test
ubi fmt --check
```

For a single file, use `ubi check main.ubi` and `ubi run main.ubi --engine interpreter`. For one test module, use `ubi test tests/main.ubi`.

Review the diff. Keep formatting changes scoped to the task. For UI work, run [the requested preview](universal-starter.md) and exercise the interaction when possible. Native mobile previews install or replace a debug app, so confirm the target device first.

Report the changed files, commands, results and any checks you could not run. A reducer test establishes state transitions. Only a running preview can confirm that clicking the button dispatches the event.
