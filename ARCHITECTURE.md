# How Ubi runs a program

Start with [the maps example](examples/maps/main.ubi). It updates a map and sums its values. Run it from the repository root with Rust and Cargo installed.

```sh
cargo run --locked -- run main.ubi --root examples/maps --engine interpreter
```

Expect `maps: apples, pears; total=8`. Follow that input through the code below.

## From text to execution

1. [main.rs](src/main.rs) enters the CLI. [cli.rs](src/cli.rs) handles commands and [project.rs](src/project.rs) resolves project inputs. [source.rs](src/source.rs) represents source files for the compiler.
2. [The compiler API](src/lib.rs) calls [analyzer::analyze](src/analyzer.rs). The analyzer asks [parser::parse](src/parser.rs) to parse modules. [lexer.rs](src/lexer.rs) recognizes tokens. [span.rs](src/span.rs) tracks source locations.
3. Analysis resolves names and types. [effects.rs](src/effects.rs) handles effect checks. A bad argument should produce a [diagnostic](src/diagnostics.rs) at the relevant source span before execution.
4. Execution splits here. The interpreter and code generators consume the checked program differently.

| Path | Implementation | What to check |
| --- | --- | --- |
| Interpreter | [Compiler::runtime](src/lib.rs) hands analysis to the [runtime](src/runtime.rs) and [interpreter](src/interpreter.rs) | Values, errors and resource limits |
| JavaScript | [ir::lower](src/ir.rs) → [js_backend::emit](src/js_backend.rs) | Generated modules and observable behavior |
| Compiled targets | The same IR → [rust_backend::emit](src/rust_backend.rs) | Supported operations and explicit diagnostics for unsupported ones |

The intermediate representation (IR) is the shared form used by the emitters. A passing interpreter test alone cannot establish that either emitter implements a change.

## Where should a change live?

| Change | Start with | Also check |
| --- | --- | --- |
| New syntax | [Parser](src/parser.rs) and [lexer](src/lexer.rs) | [Formatter](src/formatter.rs), [parser tests](src/parser_tests.rs) and invalid input |
| Wrong inferred type | [Analyzer](src/analyzer.rs) | Minimal accepted and rejected examples |
| CLI or package installation | [CLI](src/cli.rs) and [package handling](src/package.rs) | [Package tests](tests/package.rs) and a clean consumer |
| Library helper | [Standard libraries](std/) | Adjacent Ubi tests and public exports |
| UI interaction | [Ubi UI](ubi-ui/README.md) and [UI host](src/ui_host.rs) | Model update and actual rendered behavior |
| Editor feedback | [Language server](src/lsp.rs) | Source spans, including non-ASCII input |

When behavior differs between targets, minimize the program and compare the same inputs. Check [the language specification](SPEC.md) and [decision history](DECISIONS.md) before changing semantics. Bring a new language contract through the [RFC process](rfcs/README.md).
