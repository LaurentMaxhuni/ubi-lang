# Runtime limits design

## Intent

Ordinary programs fault today: recursion past about 30 calls, `fib(27)`, and a
simple 200,000-iteration loop all end in `UBI-R0005`. The limits date from
Milestone 1 (D014) and are undocumented for users. Remove them as an obstacle
while keeping runaway recursion a clean error and bounding the work of each
server request. The bound counts steps, not time.

## Behavior

| Host | Nested calls | Work limit |
| --- | --- | --- |
| `ubi run`, `ubi test`, `ubi ui`, packaged desktop apps | 1,000 | none |
| JavaScript and compiled Rust/Wasm output | 1,000 | none |
| Compiled Android and iOS output | 250 | none |
| `ubi serve` and packaged servers | 1,000 | 100,000,000 steps per handler or middleware call; `--max-steps N` changes it |
| Website playground (interpreter on wasm32) | 32 | 1,000,000 steps |

Open question for the owner: `fib(27)` needs about 7.3 million steps, so it
still fails in the playground. The page already stops a program after 8 seconds.
Recommended: 50,000,000 steps and a call limit measured in the real Wasm worker
with twofold headroom.

- Named functions and closures each count as one call, as they do now.
- All limits keep the code `UBI-R0005`. Messages become:
  - `Too many nested calls (limit 1000)`, using the active limit
  - `Work limit reached (100000000 steps)`, using the active limit
  - `Data is nested too deeply (limit 32)`
- A JavaScript engine stack overflow becomes the nested-call fault at the export boundary.
- `--max-steps` accepts 1 to 18446744073709551615. A faulting handler returns
  500 and its storage writes roll back, as today.

## Approaches

1. **Growable interpreter stack and one call limit (chosen).** The `stacker`
   crate moves deep recursion to extra stack segments. Contained change.
2. **Run everything on a thread with a large stack.** Values and host
   capabilities use `Rc`, so they cannot move between threads safely.
3. **Rewrite the interpreter with a heap call stack.** Large, and leaves the
   JavaScript and Rust output unsolved.

## Constraints and evidence

Measured 2026-12-24 on Windows x64 with limits removed. "Nested" recurses
through `match`, blocks and parentheses; "map" recurses inside a callback.

| Runtime | Simple | Nested | Map |
| --- | --- | --- | --- |
| Interpreter, release, 8 MiB | 1,054 | 449 | not measured |
| JavaScript, Node main thread | 3,709 | 1,464 | 1,079 |
| Compiled Rust, release, 1 MiB | 12,500 | 10,000 | 3,593 |
| Compiled Rust, debug, 1 MiB | 430 | 196 | 254 |

Each "map" level is two calls. The tightest JavaScript figure is therefore
"nested" at 1,464 calls. Browsers were not measured. A record-heavy function in
release Rust reached about 547 calls on 512 KiB, the usual iOS secondary thread
size, which is why mobile gets a limit of 250.

- Generated `ubi.rs` can be compiled by `rustc` alone, so it cannot depend on
  `stacker`. Executables and Wasm modules Ubi generates get a larger fixed stack.
  Compiled phone code runs on its own 64 MiB thread. Review found that functions
  passing a 20-string record reach 107 calls on 512 KiB in release and 515 on
  8 MiB in debug, so Rust library users need a 64 MiB thread; document this.
- `ubi serve` and packaged servers always run the interpreter. Compiled
  backends therefore need no step counter, and theirs is removed.
- `stacker` 0.1.25 covers Windows (Fibers), macOS, Linux, Android and iOS.
  It is not used on wasm32.

## Non-goals

- The 32-level data nesting limit. Comparing, decoding and dropping deep data
  recurse too. This is the next separate change.
- 64-bit integers, tail calls, and a time-based watchdog.
- Faster interpretation. No speed claims follow from this work.

An infinite loop in a desktop `update` will freeze its window. That is accepted.
