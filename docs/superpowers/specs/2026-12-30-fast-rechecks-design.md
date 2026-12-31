# Fast rechecks

Status: steps 1 and 2 approved, step 3 on hold. Steps 1 and 2 are
implemented. Target: 0.5.
The measurements below describe the code before step 1.

## Summary

Most of the time in a large check goes to one loop that does unnecessary work.
Fix that first. Then reuse parsed files between edits. Add per-module reuse of
type checking only if measurements still miss the targets below.

## Targets

Measured on the same Windows PC as the results below, with a release build.

| Project | Full check | Recheck after a one-line edit, same session |
| --- | --- | --- |
| 18,000 lines, 50 modules | under 100 ms | under 60 ms |
| 90,000 lines, 250 modules | under 500 ms | under 300 ms |

These exclude process startup and file reads. Results must be identical to a
full check: same diagnostics, same order, same generated code.

## What we measured

The profile used a throwaway copy of `dev` at 52ebd9b with timers between
analysis phases. The generated projects contain small functions that rarely
call across modules, so real projects can behave differently.

| Phase | 18,000 lines | 90,000 lines |
| --- | --- | --- |
| Parse | 17 ms | 98 ms |
| Check function bodies | 15 ms | 107 ms |
| Check effects | 20 ms | 161 ms |
| **Expand generic calls** | **211 ms** | **2,096 ms** |
| Everything else | 11 ms | 63 ms |
| **Total** | **274 ms** | **2,525 ms, then failed on a limit** |

The 90,000-line run needed the module limit raised in the copy. Ubi rejects it
today.

`materialize_calls` in `src/analyzer.rs` walks every expression in the project
once for each function. The map it walks is already sorted by function, so it
can read only that function's entries. A prototype gave:

| Project | Before | After |
| --- | --- | --- |
| 18,000 lines | 274 ms | about 67 ms |
| 90,000 lines | 2,525 ms, failed | about 370 ms, passed |

The prototype passed no test suite. It only shows the size of the gain.

Other findings:

- The Tasks UI app (87 modules, 1,232 lines) checks in about 55 ms. It was not
  affected by the slow loop.
- Its hot reload took 166 to 493 ms from save to rebuilt. The watcher waits up
  to 350 ms before noticing a save, which accounts for much of that spread.
- The watcher reads every source file again on each poll.
- `ubi --version` took 159 ms with the installed 0.3.0 and 38 ms with a release
  build of `dev` without native UI. The cause is not confirmed.

## Limits that block larger projects

Raising the module limit alone is not enough. Three separate limits apply:

| Limit | Today | Problem |
| --- | --- | --- |
| Source files | 128 modules, 4 MiB | Rejects a 250-module project |
| Expanded functions | 4,096 | Counts ordinary functions too, so 10,000 small functions fail |
| Types and records | 4,096 | The Tasks UI app already uses 2,176. 300 modules with four records each use 3,605 |

These limits stop runaway generic expansion, which matters because the
playground and editor check untrusted source. Keep them, but count only generic
instances against the expansion limit. Scale the type limit with project size
and keep a fixed ceiling.

## Plan

### Step 1: Remove the wasted work

- Read only the current function's entries in `materialize_calls`.
- Count generic instances, not every function, toward the expansion limit.
- Raise the module limit to 1,024 and project source to 16 MiB. Scale the type
  limit. Keep the current limits in the playground.
- Add a benchmark that generates the two projects above.

This speeds up `ubi check`, `ubi build`, hot reload and the editor together. It
has no cache, so it can't return stale results.

### Step 2: Reuse parsed files in a session

`ubi dev`, `ubi test --watch` and the editor create a new compiler for each
edit. Give them a shared store of parsed modules, keyed by file name and the
SHA-256 revision that `SourceFile` already computes. An unchanged file is not
parsed again.

- Call resolution rewrites parsed modules by filling in named and default
  arguments. Store the untouched module and rewrite a copy.
- Drop entries that the latest project no longer uses.
- Have the watcher compare file size and modified time first, and read a file
  only when they change. Read everything again every few seconds, because some
  tools preserve timestamps.
- Shorten the polling interval to 100 ms once each poll is cheap.

Expected effect: a 90,000-line recheck saves most of its 98 ms parse. The Tasks
app notices edits up to 250 ms sooner. Both are estimates.

### Step 3: Reuse checked modules, only if needed

**Built on 2026-12-31, without stable type names.** Type numbers are positions in
tables that only grow. A function keeps its result if its module and imported
interfaces are unchanged and the tables start the same way as before. An edit
that adds or removes a type shifts later numbers, so functions checked after it
are checked again. In a generated 82,000-line app, a body edit takes 69 ms and a
new type 521 ms, against 869 ms for a full check.

Start this only if a real project misses the targets after step 2.

Two language rules make it possible. Exported functions must declare their
return type, and import cycles are errors. A module's checks therefore depend on
its own source and the interfaces of the modules it imports, not their bodies.

An interface contains everything another module can observe:

- Exported function names, type parameters, bounds, parameter names, types and
  default values, return types, async markers and effects.
- Exported records and enums, including fields, variants and refinement bounds,
  plus any private types they reach.

After an edit, recheck the changed module. If its interface is the same, stop.
If it changed, recheck the modules that import it, and continue outward.

This step carries most of the risk:

- Types are numbered in the order they are found, across the whole project. A
  cached result would point at the wrong type after an edit. Types need stable
  names before results can be reused.
- Generic calls expand across module boundaries, so that pass has to record
  which bodies it entered.
- Dot calls can trigger another analysis pass across the project.

Stable type names are also needed for the shared typed IR planned in 0.5. Design
them together rather than twice.

## Not included

- **A cache on disk.** `ubi check` starts fresh each time. After step 1 a full
  check of 90,000 lines should take under half a second, so a disk cache would
  add invalidation and corruption risks for little gain. Revisit it for much
  larger projects.
- **Checking on several threads.** Type numbering is shared, so this has the
  same prerequisite as step 3.
- **Startup time.** Worth a separate investigation. It may help small projects
  more than anything here.

## How this compares with Blood

Blood reports about 0.2 seconds for a one-line edit across 3.6 million lines. We
have not reproduced that. This plan does not reach that scale. It aims to make
checks feel immediate up to about 100,000 lines. Matching Blood would need step
3 and a disk cache.

## Verification

- Every step runs the full compiler, conformance and UI suites.
- Step 1 adds a test with more than 4,096 ordinary functions, and one that still
  stops runaway generic expansion.
- Steps 2 and 3 add a comparison test. It applies a series of edits, including
  broken syntax, renamed exports, changed defaults and removed imports. After
  each edit, the reused result must match a fresh compiler's diagnostics,
  inspection output and JavaScript exactly.
- Report medians of at least seven runs, before and after, in the pull request.

## Decisions for review

1. Do steps 1 and 2 now, and hold step 3 until a real project needs it.
2. Raise the limits to 1,024 modules and 16 MiB.
3. Leave out the disk cache for now.
