# Learn Ubi by building a task list

Start with one question. How many tasks are still open? Then teach the program to name the first one, even when the list is empty.

Use the [playground](https://ubi-lang.vercel.app/playground.html) in Output mode for the first two examples. For the tests, [install the CLI](../README.md#install) and work in an empty directory. Each code block labeled `main.ubi` replaces the whole file.

## Count open tasks

Save this as `main.ubi`.

```ubi
record Task { title: string, done: bool }

export fn main() -> int {
    let tasks = [
        Task { title: "Write a test", done: true },
        Task { title: "Ship the app", done: false }
    ]
    length(filter(tasks, task => !task.done))
}
```

```sh
ubi check main.ubi
ubi run main.ubi --engine interpreter
```

Expect **1**. Change the `false` value to `true` and run again. Now both tasks are done, so the answer is **0**.

- A `record` names the fields each task must supply. Try replacing `false` with `"false"`. The checker catches the string before the program runs. Undo that edit.
- `let` binds a value. Ubi infers `List<Task>` from the two records.
- `filter` passes each item to `task => !task.done`. Ubi infers that `task` is a `Task` from the list. The result contains only unfinished tasks. The original list stays intact.
- `main` returns its last expression. The CLI displays that value. The function itself needs no console access.

## Handle an empty list

Replace `main.ubi` with the following program. The new function accepts any task list, so a test can supply its own data.

```ubi
export record Task { title: string, done: bool }

export fn nextTitle(tasks: List<Task>) -> string {
    let open = filter(tasks, task => !task.done)
    match (open[0]) {
        Option.Some(task) => task.title,
        Option.None => "All done",
    }
}

export fn main() -> string {
    let tasks = [
        Task { title: "Write a test", done: true },
        Task { title: "Ship the app", done: false }
    ]
    nextTitle(tasks)
}
```

Run the same commands. Expect **Ship the app**. Mark both tasks done and you’ll get **All done**.

Indexing returns `Option<Task>`. Only the `Some` branch gets a task whose title it can read. Remove the `None` branch and run `ubi check main.ubi` to see the exhaustiveness check. Restore it before continuing.

## Test the behavior

Create a `tests` directory next to `main.ubi` and save this as `tests/tasks.ubi`. The import path starts at the test file, so `..` goes up one directory.

```ubi
import { Task, nextTitle } from "../main.ubi";

export fn test_empty() -> bool {
    let tasks: List<Task> = []
    nextTitle(tasks) == "All done"
}

export fn test_first_open() -> bool {
    let tasks = [
        Task { title: "A", done: true },
        Task { title: "B", done: false },
        Task { title: "C", done: false }
    ]
    nextTitle(tasks) == "B"
}
```

```sh
ubi test tests/tasks.ubi
```

Both tests should pass. Each exported `test_` function takes no arguments and returns a boolean. The empty list needs a type because there’s no first element to infer it from.

**Try one more case.** Add a test with one completed task. It should return `"All done"`. If you accidentally index `tasks[0]` instead of `open[0]`, this test and the ordering test will both catch it.

## Give the list a home

Keep `nextTitle` independent of the screen or database. A [desktop view](APP-GUIDE.md) can display its result after each update. An [HTTP handler](../examples/api/README.md) can call it after loading records. Both can use the same two tests.

Continue with [errors and maps](REFERENCE.md#generics-errors-maps-and-host-access), [packages](REFERENCE.md#install-a-library-or-generate-editable-code) or the [agent guide](AI.md).
