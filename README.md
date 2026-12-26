# Ubi

**A typed language for small apps. Write a desktop UI or an HTTP API with SQLite
storage, and ship it as one executable.**

[Playground](https://ubi-lang.vercel.app/playground.html) ·
[Website](https://ubi-lang.vercel.app/) ·
[App guide](docs/APP-GUIDE.md) ·
[Reference](docs/REFERENCE.md) ·
[All releases](https://github.com/LaurentMaxhuni/ubi-lang/releases)

> **[Download Ubi v0.2.0](https://github.com/LaurentMaxhuni/ubi-lang/releases/tag/v0.2.0)** · Preview for Windows, macOS and Linux<br>
> Earlier previews · [v0.1.0](https://github.com/LaurentMaxhuni/ubi-lang/releases/tag/v0.1.0) · [Node-free CLI Preview 1](https://github.com/LaurentMaxhuni/ubi-lang/releases/tag/preview-node-free-1)

![Ubi. Small apps. One file.](examples/landing-page/web/share.png)

- **One file to ship.** Packaging takes only the Ubi CLI. The people who run
  your app install nothing.
- **Types without ceremony.** Records, enums, exhaustive `match`, `Option` and
  `Result`, generics and inferred lambdas. There is no `null`.
- **Visible side effects.** Storage and network access are explicit parameters.
  A function that uses them says so in its signature.
- **Tools included.** Formatter, tests, language server, packages and a dev
  server are all in the same binary.

Ubi is an early preview. Expect breaking changes before 1.0.

## Install

Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/LaurentMaxhuni/ubi-lang/main/scripts/install.ps1 | iex
```

macOS or Linux x64:

```sh
curl -fsSL https://raw.githubusercontent.com/LaurentMaxhuni/ubi-lang/main/scripts/install.sh | sh
```

The script checks the download's SHA-256 and installs `ubi` for your user only.
You can also [install by hand](docs/REFERENCE.md#install-the-cli). Preview
builds are unsigned. With Rust installed, you can build it instead:

```sh
cargo install --locked --git https://github.com/LaurentMaxhuni/ubi-lang --features native-ui ubi-lang
```

## Build a desktop app

In an empty folder:

```sh
ubi add @ubi/ui
ubi generate counter
ubi test tests/counter.ubi
ubi ui src/counter.ubi
ubi package src/counter.ubi --target desktop --services
```

The app is `.ubi-dist/desktop/standalone/ubi-app` (`ubi-app.exe` on Windows).
Copy that file to another machine with the same OS and CPU and run it.

## Build an API

```sh
ubi new my-api --template api
cd my-api
ubi serve --db tasks.sqlite
ubi package --target server --standalone
./.ubi-dist/server/standalone/ubi-server --port 3000 --db tasks.sqlite
```

A handler is an ordinary function. Path values and JSON bodies arrive typed:

```ubi
import { Request, Response, Route, endpoint, json } from "@ubi/server";

export record Item { title: string }

export fn routes() -> List<Route> {
    [endpoint("PUT", "/items/:id", "saveItem")]
}

export fn saveItem(req: Request, id: int, body: Item) -> Response {
    json(200, body)
}
```

The server listens on localhost and has no built-in TLS or authentication.
See the [API guide](examples/api/README.md).

## Platform status

| Target | Status |
| --- | --- |
| Desktop UI and HTTP APIs | Preview on Windows, Linux and macOS |
| Web and CLI | JavaScript output, tested in CI |
| Android | Preview, tested on an emulator |
| iOS | Projects build in CI. Not yet tested on a device |

[Platform evidence](docs/PLATFORMS.md) lists what has been run where.

## Learn more

- [App guide](docs/APP-GUIDE.md): UI, state, HTTP and storage step by step
- [Reference](docs/REFERENCE.md): every command, package and backend
- [Language specification](SPEC.md)
- [Ubi UI components](ubi-ui/README.md) and [examples](examples/README.md)

AI coding agents wrote much of Ubi's code, directed by its author. Bug reports
and questions are welcome in [Issues](https://github.com/LaurentMaxhuni/ubi-lang/issues).

## Contribute to Ubi

[Pick a first issue](https://github.com/LaurentMaxhuni/ubi-lang/contribute) or [join a discussion](https://github.com/LaurentMaxhuni/ubi-lang/discussions). You can start with a small Ubi test, improve a tutorial or build your own package.

- [Contribution guide](CONTRIBUTING.md) · [Compiler architecture](ARCHITECTURE.md) · [Package tutorial](docs/PACKAGES.md)
- [Public roadmap](ROADMAP.md) · [Language proposals](rfcs/README.md)

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at
your option. Bundled fonts, icons and Rust libraries keep their own licenses.
Run `ubi --licenses`, or a packaged app with `--licenses`, to print the notices.
