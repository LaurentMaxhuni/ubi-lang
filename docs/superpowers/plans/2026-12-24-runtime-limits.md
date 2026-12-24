# Runtime Limits Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let ordinary Ubi programs recurse 1,000 calls deep and loop without a work limit, while servers and the playground stay bounded.

**Architecture:** The interpreter grows its stack at function calls and takes an optional step limit from its host. JavaScript and compiled Rust keep only a call-depth check. Executables Ubi generates start with a large stack.

**Tech Stack:** Rust 2021, `stacker` 0.1.25, generated ES modules, Node 22.

**Spec:** `docs/superpowers/specs/2026-12-24-runtime-limits-design.md`

## Global Constraints

- Call limit: 1000, except 250 in compiled Android and iOS output and 32 in the interpreter on wasm32.
- Step limit: none by default, 1_000_000 on wasm32, 100_000_000 for servers.
- Fault code stays `UBI-R0005`. Messages: `Too many nested calls (limit N)`, `Work limit reached (N steps)`, `Data is nested too deeply (limit 32)`.
- `N` is the active limit without separators.
- Generated `ubi.rs` must still compile with `rustc` alone and no crates.
- The 32-level data nesting limit does not change.
- Work on branch `runtime-limits`. Do not touch `release-0.2.0`.
- Each task's narrow tests come first; run `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings` before each commit.

## Review Focus

1. Recursion through deeply nested expressions on a small thread stack: clean fault, never a process crash (Task 1).
2. An infinite loop in a storage handler: that request gets 500, and the next storage request works (Task 2).
3. Recursion that exhausts the JavaScript stack before 1,000 calls: `UBI-R0005`, not a raw `RangeError` (Task 3).
4. A debug-built generated desktop app on Windows, which has a 1 MiB main stack by default (Task 4).
5. `jsonEncode` or `jsonDecode` called near JavaScript stack exhaustion: a fault, not a wrong `None` (Task 3).
6. Large lists through the optimized Rust reductions after the step guard is gone: same sums and overflow faults as the plain loop (Task 4).

---

### Task 1: Interpreter limits and growable stack

**Files:**
- Modify: `Cargo.toml`, `Cargo.lock`, `THIRD-PARTY-LICENSES.txt`, `src/interpreter.rs`, `src/runtime.rs`
- Test: `src/interpreter_tests.rs`, `src/foundations_tests.rs`, `src/function_values_tests.rs`, `src/async_tests.rs`, `src/tuples_tests.rs`

**Interfaces:**
- Produces: `pub(crate) fn invoke_limited(analysis: &Analysis, key: &FunctionKey, arguments: Vec<Value>, steps: Option<u64>) -> Result<Value, InvocationError>`
- Produces: `invoke` keeps its signature and calls `invoke_limited` with `DEFAULT_STEPS`.
- Produces: `pub fn Runtime::with_step_limit(self, steps: u64) -> Self`

- [ ] **Step 1: Find tests that relied on the old step limit.** Run `git grep -n -E 'while \(true\)|execution limit|R0005' -- src tests ubi-ui examples`. Known hits outside the unit tests: `tests/native_runtime.rs:58` (use `with_step_limit(1_000_000)`), `tests/fixtures/serve.mjs:174` (Task 2), and the title in `src/cli.rs:1813` (unchanged). Assign any other hit to the task that owns its backend. Run every suite in this plan under a timeout, so a missed infinite loop shows up as a timeout.

- [ ] **Step 2: Write failing tests** in `src/interpreter_tests.rs`

```rust
const DEEP: &[u8] = b"export fn depth(n: int) -> int { if (n == 0) { 0 } else { 1 + depth(n - 1) } }
export fn nested(n: int) -> int { if (n == 0) { 0 } else { match (Option.Some(n)) { Option.Some(x) => { let r = { if (x > 0) { (1 + (0 + (0 + nested(x - 1)))) } else { 0 } }; r }, Option.None => 0 } } }
export fn viaMap(n: int) -> int { if (n == 0) { 0 } else { length(map([n], (x: int) => viaMap(x - 1))) } }
export fn count(n: int) -> int { let mut t = 0; for (i in range(0, n)) { t = (t + i) % 1000; }; t }
export fn forever() -> unit { while (true) {} }";
```

`deep_recursion_works_on_a_small_thread_stack`: on a 512 KiB thread, assert `depth(999) == 999`, `nested(999) == 999`, `viaMap(499) == 1`; `depth(1000)`, `nested(1000)` and `viaMap(500)` fault with `UBI-R0005` and message `Too many nested calls (limit 1000)`.

`deeply_nested_expressions_do_not_exhaust_the_stack`: same thread size. Generate `export fn f(n: int) -> int { if (n == 0) { 0 } else { E } }`, where `E` wraps `f(n - 1)` in as many `(0 + ...)` layers as the checker's 32-level nesting limit accepts. Assert `f(999) == 0`. Repeat with nested blocks, `if`, `match` and closures at the same limit. If a debug build crashes, raise the 1 MiB red zone in the implementation step.

`steps_are_limited_only_when_requested`: `count(1000000)` succeeds through `invoke`; `forever()` through `invoke_limited(.., Some(1000))` faults with `Work limit reached (1000 steps)`.

- [ ] **Step 3: Run** `cargo test --lib interpreter_tests`. Expected: compile failure, `invoke_limited` not found.

- [ ] **Step 4: Implement.** Add `stacker = "0.1.25"` under `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]`. Constants: `MAX_CALL_DEPTH: usize` is 1000, or 32 on wasm32; `DEFAULT_STEPS: Option<u64>` is `None`, or `Some(1_000_000)` on wasm32. Run the bodies of `call_function` and `call_value` inside a helper `fn on_stack<R>(f: impl FnOnce() -> R) -> R` that calls `stacker::maybe_grow(1 << 20, 8 << 20, f)`, and just calls `f()` on wasm32. Replace `resource_fault()` with `resource_fault(message: String)` and use the exact messages at its four call sites. `Runtime` stores `steps: Option<u64>` and passes it at every `invoke` call, including `invoke_playground`. Update the doc comment above `Runtime::invoke`.

- [ ] **Step 5: Update old boundary tests.** Recursions of 40 become 1000 (`recursive`, `recursiveMatch`, `recursiveResult`, `overFrames`). Interpreter tests for `infiniteWhile`, `infiniteContinue`, `hugeRange`, `overSteps`, `exhausted`, `work(30)` and the two `OverBudget` exports use `invoke_limited(.., Some(1_000_000))`. Leave their JavaScript halves for Task 3.

- [ ] **Step 6: Run** `cargo test --lib interpreter_tests` and `cargo test --test native_runtime --test cli_stack`. Expected: PASS. Then run `cargo test --lib`; only JavaScript halves named in Task 3 may fail. List them in the commit body.

- [ ] **Step 7: Add `stacker`, `psm` and any other new crates to `THIRD-PARTY-LICENSES.txt`** in its existing format, then commit: `Grow the interpreter stack and make its step limit optional`.

### Task 2: Server work limit

**Files:**
- Modify: `src/serve.rs`, `src/cli.rs`, `src/bundle.rs`, `src/rust_backend/server.rs.in`, `examples/api/README.md`, `docs/REFERENCE.md`
- Test: `tests/fixtures/serve.mjs` and its caller in `tests/library_packages.rs`, `src/cli.rs` argument tests

**Interfaces:**
- Consumes: `Runtime::with_step_limit(self, steps: u64)`
- Produces: `pub const serve::DEFAULT_MAX_STEPS: u64 = 100_000_000`
- Produces: `serve::start(.., max_body: usize, max_steps: u64, shutdown_stdin: bool)`

- [ ] **Step 1: Write the failing test.** Reuse the infinite-loop handler near `tests/fixtures/serve.mjs:174` if it fits. Otherwise add to the server fixture a storage route `GET /spin` whose handler writes key `spin`, then runs `while (true) {}`. Start the server with `--max-steps 100000`. Assert `/spin` returns 500, then an existing storage route returns its normal response, and key `spin` was not saved. Add CLI cases: `--max-steps 0`, `--max-steps x` and a repeated flag exit 2; `ubi run --max-steps 5` exits 2.
- [ ] **Step 2: Run** `cargo test --test library_packages`. Expected: FAIL, unknown argument `--max-steps`.
- [ ] **Step 3: Implement.** Parse `--max-steps` in all three argument loops, rejecting 0, with the error `--max-steps expects a positive whole number`. `start` applies it to the prepared runtime, so handlers, `before` and `after` are all covered. Add the flag to the list of expected arguments in `src/bundle.rs`, and document it beside `--max-body` in both docs.
- [ ] **Step 4: Run** `cargo test --test library_packages --test server_benchmark --test package`. Expected: PASS.
- [ ] **Step 5: Commit:** `Add a configurable work limit to API servers`.

### Task 3: JavaScript output

**Files:**
- Modify: `src/js_backend.rs`
- Test: `src/js_backend_tests.rs`, `src/foundations_tests.rs`, `src/function_values_tests.rs`, `src/async_tests.rs`, `src/tuples_tests.rs`

**Interfaces:**
- Produces: generated `$ubi_budget` is `{ depth: 0 }`. `$ubi_tick` no longer exists.

- [ ] **Step 1: Write failing tests** in `src/js_backend_tests.rs`, using the `DEEP` source from Task 1: `depth(999) === 999`, `nested(999) === 999`, `viaMap(499) === 1`, `count(1000000)` equals the interpreter's value, and `depth(1000)` throws `{ code: "UBI-R0005", message: "Too many nested calls (limit 1000)" }`. Add `engine_stack_overflow_is_a_ubi_fault`: run `node --stack-size=200` and assert `nested(999)` throws code `UBI-R0005`; afterwards `depth(5) === 5`. Cover a synchronous and an `async` export. Under the same flag, recurse to every depth from 1 to 999 with a function that calls `jsonEncode` at the bottom; each call must return the correct `Some` or throw `UBI-R0005`, never `None`.
- [ ] **Step 2: Run** `cargo test --lib js_backend_tests`. Expected: FAIL with `UBI-R0005` from `depth(999)`.
- [ ] **Step 3: Implement.** Delete `$ubi_tick`, every emitted use of it and `remaining`. Set the depth check to 1000. Add `$ubi_overflow(error)`, which throws the nested-call fault when `error instanceof Error && /call stack|too much recursion/i.test(error.message)` and otherwise does nothing. Call it first in the export wrapper's `catch` and in the runtime `catch` blocks that hide errors (`JSON.parse` in the aggregate reader, and the one in `$ubi_json` that returns `$ubi_none`). Check the host adapter's `catch` the same way. Other errors keep their current handling. In `async` wrappers, `return await` inside the `try`.
- [ ] **Step 4: Update old boundary tests.** Use 1000 for the recursions of 40. Delete the JavaScript assertions for infinite loops and step budgets, since those now run forever. Assert that the two `OverBudget` exports and `overSteps` complete. Data-nesting assertions stay.
- [ ] **Step 5: Run** `cargo test --lib`. Expected: PASS with no exceptions left from Task 1.
- [ ] **Step 6: Commit:** `Raise the JavaScript call limit and drop step counting`.

### Task 4: Compiled Rust output

**Files:**
- Modify: `src/rust_backend.rs`, `src/rust_backend/builtins.rs`, `src/rust_backend/reduction.rs`, `src/rust_backend/depth.rs.in`, `src/rust_backend/native_cli.rs.in`, `src/cli.rs` (`desktop_project`)
- Test: `tests/rust_backend.rs`

**Interfaces:**
- Produces: internal functions and closures take `depth: u32` and no `steps`. Public `ubi_*` signatures do not change.
- Produces: faults `CALLS` and `NESTING` replace `LIMIT`, both with code `UBI-R0005`.

- [ ] **Step 1: Update tests first** in `tests/rust_backend.rs`:
  - `depth(32)` becomes `depth(1000)`; add `depth(999)` succeeding.
  - `exhaust()` returns `1000000`.
  - `ubi_twice(vec![1; 49999])` returns `99998`; `ubi_pipeline(vec![1; 100000])` returns `100000`.
  - `ubi_pipeline(vec![i32::MAX; 200000])` faults `UBI-R0001`.
  - `index(vec![2;166666], 3)` returns `None`.
  - `overBudget` must equal the value of the same fold written in plain Rust in the verifier.
  - Add `native_executables_have_room_for_the_call_limit`: build `DEEP`'s `nested` and `viaMap` with `--backend native` and a `main` calling `nested(998)`; assert output `998`.
  - Add `nested(998)` to the existing Wasm execution test.
  - Assert that generated source sets the call limit to 250 for Android and iOS through `cfg!(any(target_os = "android", target_os = "ios"))`.
  - Extend the desktop project test: the generated project contains `build.rs` with `/STACK:67108864`.
- [ ] **Step 2: Run** `cargo test --test rust_backend`. Expected: FAIL on the changed boundaries.
- [ ] **Step 3: Implement.** Remove `tick`, `steps` and the tick accounting in `reduction.rs`. Keep the guards that protect correctness: accumulator range in the rolling reduction, `depth + 1 < MAX_CALLS` in the sum reduction, and input length at most `u32::MAX` so the `i64` total cannot overflow. In all three generated `main` functions for native executables, run the existing body on a `std::thread::Builder` thread with a 64 MiB stack and join it. Emit `const MAX_CALLS: u32`, 250 on Android and iOS and 1000 elsewhere. Pass `-Clink-arg=-zstack-size=8388608` for Wasm builds. `desktop_project` also writes a `build.rs` that emits `cargo:rustc-link-arg-bins=/STACK:67108864` for Windows MSVC, following the root `build.rs`.
- [ ] **Step 4: Run** `cargo test --test rust_backend`. Expected: PASS.
- [ ] **Step 5: Check a debug desktop build on Windows.** Run `ubi build examples/components/button.ubi --root ubi-ui --backend desktop`, then `cargo build` in its `desktop` folder, and confirm `dumpbin /headers` reports a stack reserve of `4000000` (hex). Expected: match. Record it if `dumpbin` is unavailable.
- [ ] **Step 6: Commit:** `Raise the compiled call limit and drop step counting`.

### Task 5: Playground, contract and full verification

**Files:**
- Modify: `SPEC.md` (lines 140, 451, 506 and 1288 onward), `DECISIONS.md`, `docs/REFERENCE.md`, `docs/APP-GUIDE.md`, `docs/ubi-ui-native-design.md`, `ubi-ui/README.md`, the shipped playground Wasm
- Test: `examples/landing-page/playground.test.mjs`

- [ ] **Step 1: Apply the owner's playground answer.** If they accept higher limits, set wasm32 steps to 50,000,000, measure `nested` in the built Wasm inside a Node `Worker`, set the call limit to half of that (at most 1000), and update the design table and the values below.
- [ ] **Step 2: Write the failing playground test:** a 40-deep recursion returns an error containing `Too many nested calls (limit 32)`, and `while (true) {}` returns one containing `Work limit reached (1000000 steps)`.
- [ ] **Step 3: Rebuild** with `node examples/landing-page/build-playground.mjs`, then run `node --test examples/landing-page/playground.test.mjs`. Expected: PASS.
- [ ] **Step 4: Update the docs.** Copy the behavior table from the design into `SPEC.md` in place of the Milestone 1 limits paragraph, and drop its claim that every backend shares a step limit. Add a "Limits" section to `docs/REFERENCE.md` covering the table, the 32-level data limit and the 8 MiB advice for debug Rust libraries; link it from `docs/APP-GUIDE.md`. Add a dated `DECISIONS.md` entry that supersedes D014 and cites the measurements.
- [ ] **Step 5: Confirm nothing stale:** `git grep -n -i "million-step\|32-call-frame\|32 call frames\|one million steps"` returns only historical entries in `DECISIONS.md`.
- [ ] **Step 6: Run the full checks from `.github/workflows/ci.yml`** that work on Windows: fmt, clippy, `cargo test --all-targets --locked`, the `web_ui` test, and `cargo test --locked --features native-ui`. Independent suites may run in parallel with separate target directories. Expected: PASS.
- [ ] **Step 7: Re-run the original failures** with `--engine node`, `--engine interpreter` and a `--backend native` build: `fib(27)` prints `196418`; recursion of 100 prints `100`; the 1,000,000-iteration loop prints a number.
- [ ] **Step 8: Commit:** `Document the new runtime limits`.
