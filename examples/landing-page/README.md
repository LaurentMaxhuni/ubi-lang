# Ubi website

[Live site](https://ubi-lang.vercel.app/) · [Playground](https://ubi-lang.vercel.app/playground.html)

Use the CLI built from this checkout, or Ubi 0.5 or newer.

## Static production build

Run `node examples/landing-page/build-site.mjs` from the repository root with
Node.js 22 and Rust installed. The last line prints a fresh output directory
under `target/`. Deploy its contents at the origin root of the Vercel project
`ubi-lang`. This is a manual deployment. Pushing Git commits alone does not
publish an update.

Publish the matching release first. The build copies `scripts/install.ps1`, which
downloads the latest release, and its guides link to the release tag for the
version in `Cargo.toml`, or to `main` for files that are newer than that tag.

The output includes the compiled Ubi modules under `/modules/` (Vercel rewrites older
`/__ubi/modules/` links to this directory), the
browser worker, the checked-in WebAssembly compiler and local assets. Serve
`.wasm` as `application/wasm` and `.mjs` as JavaScript. Verify the live
playground by running `export fn main() int = 6 * 7` in Output mode and
checking for 42, then open the Stars example and click its increment button.

## Local development

From the repository root, run the Ubi development server.

```powershell
cargo run --locked -- install --root examples/landing-page
cargo run --locked -- dev --root examples/landing-page --port 3027
```

Open http://127.0.0.1:3027/. The dev server generates HTML for each
address and serves assets from `web/` and modules at `/__ubi/modules/`.

## Page source

Edit `site()` in `src/main.ubi` for addresses, metadata, stylesheets and scripts.
Its `view(path)` selects the page. Shared navigation, galleries and footers live
in `src/layout.ubi`. Views use [@ubi/web](../../docs/REFERENCE.md#web-pages)
with site-specific helpers in `src/dom.ubi`. The classic theme script runs before
styles load. The first module fills the icon placeholders, then page scripts
attach interactions to the existing HTML. Interactive demos use the Ubi UI renderer.

## Community contributors

`src/community.ubi` lists the maintainer and everyone with a merged pull request.
When the page opens, `web/contributors.js` asks GitHub's public search API for
merged pull requests, then adds new people and updates the counts. It leaves out
bots and the maintainer. No token or deployment is needed. If GitHub is
unavailable or limits requests, the shipped list stays. Add new people to that
list before a deployment, most merged pull requests first and then by name.

## Documentation pages

Each page under `/docs/` is one module in `src/docs/`. It returns a `Guide`
with sections made of the parts in `src/docs/guide.ubi`. To add a page, write
the module and list it in `src/docs/contents.ubi`. The sidebar, the overview at
`/docs.html`, the previous and next links, search and the sitemap follow that list. The Get started links above it are
written in `src/docs.ubi` and `src/docs/render.ubi`.

`docs.test.mjs` replays every page in order with the real CLI. It saves each
`Part.File`, runs the commands in `Part.Terminal` and compares `Part.Output`,
`Part.Printed` and `Part.Error` with the actual result. It then repeats the
outputs and errors in the playground's WebAssembly build, which the Run buttons
use. Commands that open a window or package an app are not run, so try those by
hand before a release. Use `Part.Excerpt` and `Part.Plain` for text that no test
should run. Set `UBI` to test with another CLI.

`ubi package --target web` generates pages, canonical links, sitemap, robots
file and modules. The production script also includes the installer, font
license and Markdown guides listed in /llms.txt and checks the playground.

The homepage passes heat to `altitude` in `src/main.ubi`. Its result moves
both balloons. Keep the visible code snippet in sync with that function.
The platform selector uses the same module's `targetNote` export.
JavaScript draws both landscapes locally. Geist is bundled under the
[SIL Open Font License](Geist-LICENSE.txt).

## Browser playground

Open [the editor](http://127.0.0.1:3027/playground.html). Run with Ctrl+Enter
or Command+Enter. Each example has a separate local project draft. Use the
file tabs and + button to add relative imports. Download saves the active file.

`web/runner.js` runs the checked-in `playground.wasm` in a worker. Each run
uses a fresh instance of Ubi's compiler and bounded interpreter with no host
imports. Output calls a pure, synchronous, non-generic `main()` in `main.ubi`.
UI preview keeps the checked runtime for `init`, `view` and `update` until the
next edit. Package imports resolve locally against the seven bundled sources.
The [packages page](http://127.0.0.1:3027/packages.html) shares examples
with the editor. A playground entry point taking one `Http` argument receives
a local echo client. It returns request details without accessing the network.
The browser grants no filesystem access. Projects support 24
files of up to 64 KiB each, a 2 MiB request, 1 MiB response and 8 second timeout.

Edit package metadata and example descriptions in `src/catalog.ubi`. Keep the
programs in `web/samples/packages/` and `web/samples/examples/`. The Packages and
Examples pages link directly to the sources and introduce the first item even
with scripts disabled. With JavaScript, the explorers, showcase and playground
read the compiled records and load the same sample files. Run the verification
commands below after changing them. These edits do not require rebuilding
the WebAssembly compiler.

The [component explorer](http://127.0.0.1:3027/components.html) shares the
playground runtime. Each hash selects a component, e.g. `#slider`. The build
generates `web/catalog.js` from `ubi-ui/catalog.json` and its Ubi examples,
rewriting the package paths for the browser. Each example opens as a separate
playground draft. Reset in the playground restores the shipped example.

The component explorer also has a live appearance editor. Choose a preset,
preview mode, typeface, density, corner radius and text size, or override colors
for each mode. Settings stay in this browser and do not reset the running
example. Copy CSS exports the renderer tokens; Reset theme restores Graphite.

After changing the component catalog, its examples, the compiler, bundled
packages, renderer or `playground.rs`, rebuild
from the repository root. The script refreshes the `web/ubi-ui` renderer copy
from `ubi-ui/web` and the shared codec, and invokes Cargo with a 128 MiB
WebAssembly memory limit. The playground rebuild and tests use Node.js.

```powershell
rustup target add wasm32-unknown-unknown
node examples/landing-page/build-playground.mjs
cargo test --locked --example playground --test native_runtime --test dev
```

## Verification

```powershell
cargo run --locked -- check --root examples/landing-page
cargo run --locked -- test --root examples/landing-page
$env:UBI_SITE_DIR = node examples/landing-page/build-site.mjs | Select-Object -Last 1
node --test "examples/landing-page/*.test.mjs"
```

Check that heat values 0, 55 and 100 display 0, 660 and 1200 metres.
Try the platform buttons, both clipboard controls and the mobile menu.
With reduced motion enabled, the balloon should start paused.
