# Troubleshooting

Ubi is a small language for building user interfaces, with a command line tool, a browser runtime, and a desktop runtime. These checks cover the problems users are most likely to meet first.

## Building Ubi fails

- If you do not have a checkout yet, clone the repository first with `git clone https://github.com/LaurentMaxhuni/ubi-lang.git`, then run the commands below from the repository root.
- Confirm that Rust 1.85 or newer is installed with `rustc --version`.
- Build from the repository root with `cargo build --release`. To build and install Ubi from source, the README uses `cargo install --locked --path . --features native-ui` from the repository root.
- If a crate download fails, check your network connection and retry. A partial download can leave the build cache incomplete.
- Keep the first compiler error, because later errors often follow from it.

## The `ubi` command is not found

- Check whether the release binary exists under `target/release/`.
- Add that directory to your path, or call the binary by its full path.
- Open a new terminal after changing your path.

## A command says cargo or rustc was not found

- Checking, testing and running Ubi code do not need Rust. Neither does `ubi package --standalone`.
- Builds that compile Rust code do, such as `ubi build main.ubi --backend native`. Run `ubi setup` and choose Rust (Ubi 0.4 or later), or install it from https://rustup.rs. Then open a new terminal.

## A list on the last line is read as an index

A line that starts with `[` continues the line above, so this reads `title[title]`:

```text
let title = "Hello"
[title]
```

Write `return [title]`, or end the line above with `;`. In 0.6 development the
error points at the bracket and says so. In 0.5 it reports an unknown name or a
wrong return type.

## An example does not run

- Run an unchanged example from `examples/` before debugging your own file.
- Check the file extension and the path you passed to `ubi run`.
- Compare your syntax with `SPEC.md` and the examples. Ubi is still experimental, so syntax can change between releases.
- Reduce the program to the smallest file that still shows the problem.

## The browser or desktop view does not update

- Confirm that the process serving the page is still running.
- Reload the page after restarting the Ubi process.
- Check the browser console for the first error and note whether the same file works in the other runtime.
- Remove generated build output only if you can rebuild it from source.

## Reporting a problem

Open an issue with your operating system, Rust version, Ubi commit or release, the exact command you ran, a minimal `.ubi` file, expected behaviour, actual behaviour, and the full error text.
