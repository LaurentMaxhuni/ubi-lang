# Ubi roadmap

Ubi aims to let developers build websites, desktop and mobile apps, servers and command-line tools in one statically typed language. The language is still pre-1.0. These priorities describe direction and can change as people build real applications.

## Current focus · 0.3 preview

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
