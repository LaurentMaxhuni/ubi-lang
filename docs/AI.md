# Writing Ubi with an AI coding agent

Use this guide when editing a Ubi application. For compiler work, follow the checkout’s [repository instructions](../AGENTS.md) and [developer guide](DEVELOPER.md).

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
2. Run `ubi --version`. Use the project’s pinned compiler when available. For this repository’s preview, [build from the checkout](../README.md#install). Record the Git revision too. Different builds can share the same version.
3. In a cloned project with missing locked dependencies, run `ubi install`. Edit application sources. Leave installed copies in `ubi_modules/` and generated output in `.ubi-build/` and `.ubi-dist/` alone.
4. Run the relevant checks before editing. Record existing failures. A fresh universal starter can pass its tests while `ubi fmt --check` reports differences.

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
