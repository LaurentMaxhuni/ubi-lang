# Ubi roadmap

Ubi aims to let developers build websites, desktop and mobile apps, servers and command-line tools in one statically typed language. The language is still pre-1.0. These priorities describe direction and can change as people build real applications.

## Path to 1.0

[Explore the interactive roadmap](https://ubi-lang.vercel.app/roadmap.html). The 0.3 preview shipped. Work on 0.4 is underway. Later version assignments are proposals, with no committed dates.

| Milestone | Evidence |
| --- | --- |
| 0.4 · Go from install to a running program | Test a clean install on Windows, Linux and macOS. Build a CLI and API from one record and check that both reject invalid input. |
| 0.5 · Specify how Ubi programs behave | Run the same programs through the interpreter and compiled backends. Compare values, side effects and diagnostics for invalid programs. |
| 0.6 · Test a direct LLVM backend | Compare output, build time, runtime, peak memory and binary size against the Rust path on x64 and ARM64. Keep the experiment optional until it earns wider support. |
| 0.7 · Make libraries safe to combine | Restore a project on a clean machine, upgrade a dependency and roll back. Cancel an in-flight request and verify that its resources are released. |
| 0.8 · Ship one product across targets | Package the app, test real Android and iOS devices and record distribution results. Publish which features work on each supported target. |
| 0.9 · Rehearse the upgrade to stable | Migrate real projects from the preview, rerun their tests and reproduce release builds. Document every breaking change and resolve release blockers. |
| 1.0 · Publish the compatibility promise | Publish the specification, conformance results, platform matrix and upgrade guide alongside verified downloads. Mark experimental backends separately. |
| Beyond · Explore a compiler written in Ubi | Start with a parser written in Ubi. Eventually build the compiler twice and compare the programs each generation produces. |

A direct LLVM backend could replace the Rust compilation step for supported programs. Runtime dependencies, toolchain distribution and self-hosting are separate decisions. None is required for language stability.

## Ongoing preview checks

- Make the first run repeatable on a clean machine. Check installation, project creation, tests and packaging from a downloaded CLI.
- Exercise the same UI across web, desktop and mobile. Record which checks passed on a simulator, emulator or physical device.
- Verify development reload preserves valid state and recovers from rejected edits.
- Make the first contribution small enough to review in one sitting.

See [platform evidence](docs/PLATFORMS.md), the [preview branch](https://github.com/LaurentMaxhuni/ubi-lang/tree/ubi-0.3-dev) and [published releases](https://github.com/LaurentMaxhuni/ubi-lang/releases). A preview branch can contain features absent from the latest download.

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
