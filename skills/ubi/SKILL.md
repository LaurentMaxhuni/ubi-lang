---
name: ubi
description: Write, check, test and package programs in the Ubi programming language. Use when a project has .ubi files or a ubi.json, or when the user asks for a Ubi app, function, API, command-line tool or package. Covers syntax that differs from JavaScript, Rust and TypeScript, the ubi commands, UI apps, saved data and tests.
license: MIT OR Apache-2.0
compatibility: Needs the ubi command on PATH. Install it from https://ubi-lang.vercel.app/get-started.html
metadata:
  homepage: https://ubi-lang.vercel.app
---

# Writing Ubi

Ubi is a statically typed language for desktop, web, mobile, server and command-line programs. It looks like Rust and TypeScript but is neither. **Don't guess syntax or library names. Check them.**

## Work in this order

1. Read `ubi.json` for the entry file and targets, then the entry file and `tests/main.ubi`.
2. Run `ubi check` and `ubi test` before you change anything, so you know what already fails.
3. Look up what you need. [references/language.md](references/language.md) has the language with tested examples. [references/apps.md](references/apps.md) covers UI apps, saved data, servers and packaging. `ubi doc src/main.ubi` prints the real signatures of a file and the packages it uses.
4. Change a small piece. Put decisions in plain functions that take and return values, so tests can call them.
5. Run `ubi check`, then `ubi test`. Errors name the file, line and reason. Fix the first one first.
6. Tell the user what you ran, what happened and what you could not check. A passing test does not prove that a button works on screen.

If the `ubi_docs`, `ubi_check` and other `ubi_` tools are available, use them for the same steps.

## Commands

| Command | Use it to |
| --- | --- |
| `ubi check` | Find errors without running. Add `--target web` if `ubi.json` lists several targets. |
| `ubi test` | Run the `test_` functions in `tests/main.ubi` |
| `ubi run main.ubi --engine interpreter` | Run `main` once and show what it returns |
| `ubi doc src/main.ubi` | List functions and types with their signatures |
| `ubi new my-app --template desktop` | Start a project. Others: `universal`, `app`, `api`, `cli`, `library` |
| `ubi search <word>`, `ubi add @ubi/storage` | Find and install a package |
| `ubi install` | Restore the packages of a cloned project |
| `ubi ui src/main.ubi --db data.sqlite` | Open a desktop app that saves data |
| `ubi dev --desktop`, `ubi dev --web` | Run an app and reload it on save |
| `ubi serve --db data.sqlite` | Run an API |
| `ubi package --target desktop --services --app-name <name>` | Make a program to share |

`ubi dev`, `ubi ui` and `ubi serve` keep running. Start them in the background or ask the user to run them.

## A complete program

```ubi
// main.ubi
record Item { name: string, cents: int, paid: bool }

fn unpaid(items: List<Item>) -> int {
    items.filter(item => !item.paid).fold(0, (sum, item) => sum + item.cents)
}

export fn main() -> string {
    let items = [
        Item { name: "Tea", cents: 300, paid: true },
        Item { name: "Cake", cents: 450, paid: false }
    ]
    let first = items[0]
    let name = match (first) {
        Option.Some(item) => item.name,
        Option.None => "nothing"
    }
    f"{name} is first, {(unpaid(items))} cents to pay"
}
```

```text
Tea is first, 450 cents to pay
```

## Mistakes to avoid

| Don't write | Write | Why |
| --- | --- | --- |
| `match x { … }` | `match (x) { … }` | `match` needs parentheses. `if` and `while` don't. |
| `null`, `undefined` | `Option.None`, `Option.Some(x)` | There is no null |
| `Some(x)`, `Ok(x)` | `Option.Some(x)`, `Result.Ok(x)` | Enum cases need the enum's name |
| `items[0].name` | `match (items[0]) { … }` or `items[0] ?? other` | Reading a list gives an `Option` |
| `items.push(x)` | `items = append(items, x)` with `var items` | Lists, maps and records never change |
| `item.done = true` | `Item { ...item, done: true }` | Make a changed copy |
| `let x = []` | `let x: List<int> = []` | An empty list needs a type |
| `f"{join(items, ", ")}"` | Name the value first, then `f"{joined}"` | Before Ubi 0.6, no quotes inside `{ }` |
| `f"{a + b}"` | `f"{(a + b)}"` | Anything longer than a name needs parentheses |
| `(int) -> int` as a type | `fn(int) -> int` | Function types start with `fn` |
| `x => x + 1` alone in a `let` | `(x: int) => x + 1` | Nothing tells Ubi the type |
| `"n: " + 5` | `"n: " + toString(5)` | Types never convert by themselves |
| `print`, `console.log` | `consoleLog(console, text)?` | Printing needs a service, see below |
| `fn split(…)` | another name | Built-in names are taken: `split`, `join`, `length`, `set`, `trim` … |

There are no classes, exceptions, `enumerate`, `flatten`, dates or random numbers in the language. For an index, loop over `0..length(items)`. Look for a package with `ubi search` before you write your own.

## Services

A plain function can't print, save or use the network. A function that does takes the service as a parameter and declares the effect:

```ubi
// main.ubi
export fn main(console: Console) -> Result<unit, HostError> effects(console) {
    consoleLog(console, "Hello")?;
    Result.Ok(())
}
```

| Service | Effect | Used through |
| --- | --- | --- |
| `Console` | `console` | `consoleLog` |
| `Storage` | `storage` | `readJson` and `writeJson` from `@ubi/storage` |
| `Http` | `http` | `getJson` from `@ubi/http`, in an `async fn` |

`ubi run` shows what `main` returns but can't provide these services. Prefer a `main` that returns a value while you develop.

## Leave alone

- `ubi_modules/`, `.ubi-build/` and `.ubi-dist/` are generated or installed. Don't edit them.
- Keep `ubi.lock.json` in Git.
- The source is inside a packaged app. Never put passwords or keys in it.
