# Ubi roadmap

Ubi aims to let developers build websites, desktop and mobile apps, servers and command-line tools in one statically typed language. The language is still pre-1.0. These priorities describe direction and can change as people build real applications.

## Path to 1.0

[Explore the interactive roadmap](https://ubi-lang.vercel.app/roadmap.html). [Ubi 0.6](docs/releases/v0.6.0.md) is the latest preview. Later version assignments are proposals, with no committed dates.

| Milestone | Evidence |
| --- | --- |
| 0.5 · Specify how Ubi programs behave | Run the same programs through the interpreter and compiled backends. Compare values, side effects and diagnostics for invalid programs. Edit a function in a large project and recheck only the affected modules. |
| 0.6 · Test a direct backend with Cranelift | Compile development builds from the shared typed IR without rustc. Compare output, build time, runtime, peak memory and binary size against the Rust path on x64 and ARM64. Keep the experiment optional until it earns wider support. Peak memory and ARM64 are still to be measured. |
| 0.7 · Make libraries safe to combine | Restore a project on a clean machine, upgrade a dependency and roll back. Cancel an in-flight request and verify that its resources are released. |
| 0.8 · Ship one product across targets | Build a full app that people can use every day. Package it, test real Android and iOS devices and record distribution results. Publish which features work on each supported target. |
| 0.9 · Rehearse the upgrade to stable | Migrate real projects from the preview, rerun their tests and reproduce release builds. Document every breaking change and resolve release blockers. |
| 1.0 · Publish the compatibility promise | Publish the specification, conformance results, platform matrix and upgrade guide alongside verified downloads. Mark experimental backends separately. |
| Beyond · Explore a compiler written in Ubi | Start with a parser written in Ubi. Eventually build the compiler twice and compare the programs each generation produces. |

Cranelift compiles quickly, so 0.6 can use it for development builds from a source checkout. A direct LLVM backend could later replace rustc in release builds. We will revisit it once strings, lists and records work without Rust. Runtime dependencies, toolchain distribution and self-hosting are separate decisions. None is required for language stability.

Every open issue belongs to a [GitHub milestone](https://github.com/LaurentMaxhuni/ubi-lang/milestones) for one of these versions. You can pick up an issue before its milestone starts.

## Build speed

One-line edits should stay fast as projects grow. The check times are analysis only, on Windows, for generated projects. Downloaded releases embed sources in desktop packages instead of compiling them, so the desktop rows apply to CLIs built from a checkout.

| Step | Today | Plan |
| --- | --- | --- |
| Repackage a compiled desktop app from a source checkout | 5 s after a one-line edit in 0.5, down from 65 s | Done: keep the build cache and compile the app incrementally. |
| Desktop builds during development | `ubi package --target desktop --fast` skips optimizing the app in 0.5. A one-line edit took about 7 s instead of 9.5 s on a busy PC. | Done: releases stay optimized. |
| Check a project after an edit | 0.06 s at 18,000 lines and 0.38 s at 90,000 in 0.5. 0.4 took 0.27 s at 18,000 and rejected the larger project. Sessions such as `ubi dev` and the language server recheck an edit inside a function in 0.01 s and 0.05 s. | Done: an edit rechecks its module, plus modules that import something whose declaration changed. An edit that adds or removes a type can recheck more of the project, but never more than a full check. |
| Project size | 1,024 modules or 16 MiB of source in 0.5, up from 128 modules or 4 MiB | Done: a test checks and builds 250 modules with 10,000 functions. |
| Start `ubi` on Windows | 0.12 s in 0.5, down from 0.18 s on the same busy PC | Done: load graphics libraries only when a window opens. |
| Native builds during development | In 0.6, `ubi build --backend native --fast` builds programs that use integers, booleans, strings, records and enums with Cranelift instead of rustc. After a one-line edit, 2,000 integer functions took 0.44 s instead of 10.1 s, 2,000 string functions 0.67 s instead of 48.7 s, and 2,000 functions with records and `match` 1.0 s instead of 45 s. It needs a CLI built with the `cranelift` feature. | Next: lists. Decide whether released CLIs include it, since it adds 5.5 MB. |
| Compile through Rust | Rust optimization takes most of a cached desktop rebuild | Beyond 1.0: measure a direct LLVM backend against it, and compare equivalent programs with Blood. |

## Build a full app

Once the language rules, one-line edits and packaging feel dependable, we'll build a complete app in Ubi for everyday use. It's proposed for 0.8. Problems found along the way become tracked fixes.

## Ongoing preview checks

- Make the first run repeatable on a clean machine. Check installation, project creation, tests and packaging from a downloaded CLI.
- Exercise the same UI across web, desktop and mobile. Record which checks passed on a simulator, emulator or physical device.
- Verify development reload preserves valid state and recovers from rejected edits.
- Make the first contribution small enough to review in one sitting.

See [platform evidence](docs/PLATFORMS.md), the [development branch](https://github.com/LaurentMaxhuni/ubi-lang/tree/dev) and [published releases](https://github.com/LaurentMaxhuni/ubi-lang/releases). The development branch can contain features absent from the latest download.

## Next priorities

| Area | Evidence we want |
| --- | --- |
| Standard library and packages | A library works in a separate project and restores reproducibly from its lockfile |
| Compiler consistency | The same input produces matching results and useful errors across supported backends |
| Application development | A shared model works in a persistent API, CLI and interactive clients |
| Developer tools | A broken edit yields a precise diagnostic and the project recovers after correction |

## Open questions

How should async work be cancelled? What should a typed boundary to a native library look like? Which features need compiler support and which can ship as packages? These are candidates for [discussion](https://github.com/LaurentMaxhuni/ubi-lang/discussions), with no committed release dates.

## Toward 1.0

The goal is a documented compatibility contract, reproducible releases and an upgrade path for existing projects. [Pick a first issue](https://github.com/LaurentMaxhuni/ubi-lang/contribute), [write a package](docs/PACKAGES.md) or [propose a change](rfcs/README.md).
