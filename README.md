# Ubi programming language

<a href="https://ubi-lang.vercel.app">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/poster-dark.png">
    <img src="docs/poster-light.png" alt="Build anything in Ubi. The name stands in a pixel-art mountain lake, with a hot-air balloon as the dot of the i." width="100%">
  </picture>
</a>

[![Release](https://img.shields.io/github/v/release/LaurentMaxhuni/ubi-lang)](https://github.com/LaurentMaxhuni/ubi-lang/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/LaurentMaxhuni/ubi-lang/total)](https://github.com/LaurentMaxhuni/ubi-lang/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/LaurentMaxhuni/ubi-lang/ci.yml?branch=main&label=CI)](https://github.com/LaurentMaxhuni/ubi-lang/actions/workflows/ci.yml?query=branch%3Amain)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

Ubi is a general-purpose, statically typed programming language. Write websites, desktop apps, HTTP APIs and command-line tools. Preview the same UI on the web, desktop, Android and iOS.

[Try Ubi in your browser](https://ubi-lang.vercel.app/playground.html) · [Language tour](docs/TOUR.md) · [Documentation](https://ubi-lang.vercel.app/docs.html) · [AI agent guide](docs/AI.md) · [Contribute](#contribute-to-ubi)

> **[Download Ubi v0.6.0](https://github.com/LaurentMaxhuni/ubi-lang/releases/tag/v0.6.0)** · CLI for Windows, macOS and Linux<br>
> [What changed](docs/releases/v0.6.0.md) · Earlier previews · [v0.5.0](https://github.com/LaurentMaxhuni/ubi-lang/releases/tag/v0.5.0) · [v0.4.0](https://github.com/LaurentMaxhuni/ubi-lang/releases/tag/v0.4.0) · [v0.3.0](https://github.com/LaurentMaxhuni/ubi-lang/releases/tag/v0.3.0) · [v0.2.0](https://github.com/LaurentMaxhuni/ubi-lang/releases/tag/v0.2.0) · [v0.1.0](https://github.com/LaurentMaxhuni/ubi-lang/releases/tag/v0.1.0) · [Node-free CLI Preview 1](https://github.com/LaurentMaxhuni/ubi-lang/releases/tag/preview-node-free-1)

## See Ubi in action

[![Ubi playground showing the Stars counter changed to add two per click, then counting from zero to two to four](docs/playground.gif)](https://ubi-lang.vercel.app/playground.html)

[Try it in the playground](https://ubi-lang.vercel.app/playground.html). Open **Ubi UI · Stars**, change `n + 1` to `n + 2` in `main.ubi`, click **Run**, then click **Add a star** twice. The counter should read **Stars: 4**.

## A first look

How many tasks are left? Paste this into the playground in **Output** mode or save it as `main.ubi`.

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

The result is **1**. Ubi infers the list type, checks the predicate and returns the last expression. [Continue the tour](docs/TOUR.md#handle-an-empty-list) to pick the first open task, handle an empty list and test both cases.

## Why Ubi?

- **Model missing data explicitly.** Indexing a list gives you an `Option`. An exhaustive `match` makes you decide what happens when the item is missing.
- **Keep logic easy to test.** Pass storage and network capabilities to the functions that need them. Test the rest with plain values.
- **Share a UI.** Write the initial state, event handler and view once. Preview the same counter in a browser or a native window.
- **Ship a single executable.** Package a desktop app, HTTP server or command-line program for the same OS and CPU. Users can run it without installing Ubi.

Ubi is **pre-1.0**. Syntax and tooling can change. The examples below use the v0.6.0 release.

## Install

Install the latest release for your account. The scripts verify the archive checksum. Builds are unsigned.

**Windows x64 PowerShell**

```powershell
irm https://raw.githubusercontent.com/LaurentMaxhuni/ubi-lang/main/scripts/install.ps1 | iex
```

**macOS or Linux x64**

```sh
curl -fsSL https://raw.githubusercontent.com/LaurentMaxhuni/ubi-lang/main/scripts/install.sh | sh
```

In a terminal, the script opens the setup menu. Pick any extra tools and a starter project, then install.

![The Ubi setup menu, with choices for Android apps, compiled builds, PATH, VS Code and a starter project](docs/setup-menu.png)

Run `ubi setup` again to update, add tools or uninstall. See [setup options](docs/REFERENCE.md#ubi-setup) for scripts and CI, or [download an archive](https://github.com/LaurentMaxhuni/ubi-lang/releases) to install by hand.

For the exact version in a local checkout, run `cargo install --locked --path . --features native-ui` from its root with Rust installed. See [manual setup](docs/REFERENCE.md#install-the-cli).

Run the example above from the folder containing `main.ubi`. The interpreter runs without Node.js.

```sh
ubi --version
ubi check main.ubi
ubi run main.ubi --engine interpreter
```

## Build something

### A counter for web and desktop

```sh
ubi new my-counter --template universal
cd my-counter
ubi test
ubi dev --web
```

Open the printed URL and click the button. In `src/counter.ubi`, change `model + 1` to `model + 2`. Run `ubi test` again to see which expectation changed. Restore the increment or update the test to match your design.

Stop the server with Ctrl+C. Run `ubi dev --desktop` with native UI enabled, or follow the [Android and iOS preview guide](docs/universal-starter.md).

### An HTTP API with SQLite

From a fresh directory, create a task server with typed routes and JSON request bodies.

```sh
ubi new my-api --template api
cd my-api
ubi test
ubi serve --db tasks.sqlite
```

Open [the health endpoint](http://127.0.0.1:3000/health), then [create and read a task](examples/api/README.md). The database path is relative to your working directory. The server defaults to localhost and has no built-in TLS or authentication.

### Package your app

Run the matching command from the project directory after stopping the preview.

| Project | Command | Output under `.ubi-dist/` |
| --- | --- | --- |
| Counter | `ubi package src/counter.ubi --target desktop --services` | `desktop/standalone/ubi-app` |
| Counter as a website | `ubi package --target web` | `web/`, to serve over HTTP |
| Command-line program | `ubi package main.ubi --target cli --standalone` | `cli/standalone/ubi-app` |
| API | `ubi package --target server --standalone` | `server/standalone/ubi-server` |

Windows adds `.exe`. Store writable data such as `tasks.sqlite` separately. See [packaging options](docs/REFERENCE.md#package-a-standalone-app) and [platform verification](docs/PLATFORMS.md) for target requirements and test coverage.

## Documentation

| I want to… | Start here |
| --- | --- |
| Learn the syntax | [Hands-on tour](docs/TOUR.md) · [Language specification](SPEC.md) |
| Build a screen | [App guide](docs/APP-GUIDE.md) · [Ubi UI components](ubi-ui/README.md) |
| Explore working programs | [Examples](examples/README.md) · [Ubi website source](examples/landing-page/README.md) |
| Find a command or backend | [CLI and language reference](docs/REFERENCE.md) |
| Write Ubi with an assistant | [Guide for AI coding agents](docs/AI.md) · [Agent skill and MCP server](docs/REFERENCE.md#connect-an-ai-agent) |
| Work on the compiler | [Developer guide](docs/DEVELOPER.md) · [Design decisions](DECISIONS.md) |

AI coding agents wrote much of Ubi’s code under the author’s direction. [Report a bug or ask a question](https://github.com/LaurentMaxhuni/ubi-lang/issues). Include your OS, CLI version and a small reproducer.

## Contribute to Ubi

[Pick a first issue](https://github.com/LaurentMaxhuni/ubi-lang/contribute) or [join a discussion](https://github.com/LaurentMaxhuni/ubi-lang/discussions). You can start with a small Ubi test, improve a tutorial or build your own package.

- [Contribution guide](CONTRIBUTING.md) · [Compiler architecture](ARCHITECTURE.md) · [Package tutorial](docs/PACKAGES.md)
- [Public roadmap](ROADMAP.md) · [Language proposals](rfcs/README.md)

### Contributors

<a href="https://github.com/LaurentMaxhuni"><img src="https://avatars.githubusercontent.com/u/152623037?s=96" width="48" height="48" alt="LaurentMaxhuni"></a>
<a href="https://github.com/sogav21"><img src="https://avatars.githubusercontent.com/u/223452947?s=96" width="48" height="48" alt="sogav21"></a>
<a href="https://github.com/zaiduuxd"><img src="https://avatars.githubusercontent.com/u/140731900?s=96" width="48" height="48" alt="zaiduuxd"></a>
<a href="https://github.com/9jaDevo"><img src="https://avatars.githubusercontent.com/u/148793976?s=96" width="48" height="48" alt="9jaDevo"></a>
<a href="https://github.com/devkappiushon"><img src="https://avatars.githubusercontent.com/u/167872771?s=96" width="48" height="48" alt="devkappiushon"></a>
<a href="https://github.com/hamim7xa-eng"><img src="https://avatars.githubusercontent.com/u/279752382?s=96" width="48" height="48" alt="hamim7xa-eng"></a>
<a href="https://github.com/sapeyasapeya-create"><img src="https://avatars.githubusercontent.com/u/369740036?s=96" width="48" height="48" alt="sapeyasapeya-create"></a>
<a href="https://github.com/trydavidqix"><img src="https://avatars.githubusercontent.com/u/193255351?s=96" width="48" height="48" alt="trydavidqix"></a>

Ubi was created and is maintained by [LaurentMaxhuni](https://github.com/LaurentMaxhuni). Thank you to everyone who has [contributed a pull request](https://ubi-lang.vercel.app/community.html).

[All contributors](https://github.com/LaurentMaxhuni/ubi-lang/graphs/contributors) · [Code of conduct](CODE_OF_CONDUCT.md) · [Report a vulnerability](SECURITY.md)

## License

Choose [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE). Bundled fonts, icons and Rust libraries retain their licenses. Run `ubi --licenses` or pass `--licenses` to a packaged app for notices.
