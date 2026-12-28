# Ubi website

[Live site](https://ubi-lang.vercel.app/) · [Playground](https://ubi-lang.vercel.app/playground.html)

## Static production build

Run `node examples/landing-page/build-site.mjs` from the repository root with
Node.js 22 and Rust installed. The last line prints a fresh output directory
under `target/`. Deploy its contents at the origin root of the Vercel project
`ubi-lang`. This is a manual deployment. Pushing Git commits alone does not
publish an update.

The build includes the pinned Windows terminal installer. It verifies the
archive against the digest in `web/install.ps1`. For an offline build or the
first deployment, set `UBI_WINDOWS_PREVIEW` to the inner Windows ZIP from
[build 512d08e](https://github.com/LaurentMaxhuni/ubi-lang/actions/runs/52174940654).
Otherwise the build reuses the archive from the live site.

The output includes the compiled Ubi modules under `/__ubi/modules/`, the
browser worker, the checked-in WebAssembly compiler and local assets. Serve
`.wasm` as `application/wasm` and `.mjs` as JavaScript. Verify the live
playground by running `export fn main() int = 6 * 7` in Output mode and
checking for 42, then open the Stars example and click its increment button.

## Local development

From the repository root, run the Ubi development server.

```powershell
cargo run --locked -- dev --root examples/landing-page --port 3027
```

Open http://127.0.0.1:3027/. The dev server serves the browser host in
`web/` and the compiled module at `/__ubi/modules/src/main.mjs`.
Opening the HTML file directly skips compilation and module serving.

## Page source

Edit the views in `src/*.ubi`. The `view` function in `src/main.ubi` selects
the page. Shared navigation, galleries and footers live in `src/layout.ubi`.
The site uses its own typed web elements in `src/dom.ubi` for semantic document
structure and SVG. The interactive demos use the separate Ubi UI renderer.

The HTML files keep route metadata and stylesheet links. `web/host.js` renders
the compiled view into browser nodes, then loads the page's event handlers.
Production HTML includes the compiled views, canonical links and a sitemap. Interactive controls require JavaScript. The production build also publishes the Markdown guides listed in /llms.txt. Browser storage, search,
animation and editor controls still use JavaScript. The setup guide and
platform selector call compiled Ubi functions for their state.

The homepage passes heat to `altitude` in `src/main.ubi`. Its result moves
both balloons. Keep the visible code snippet in sync with that function.
The platform selector uses the same module's `targetNote` export.
The host draws both landscapes locally. Geist is bundled under the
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

The [component explorer](http://127.0.0.1:3027/components.html) shares the
playground runtime. Each hash selects a component, e.g. `#slider`. The build
generates `web/catalog.js` from `ubi-ui/catalog.json` and its Ubi examples,
rewriting the package paths for the browser. Each example opens as a separate
playground draft. Reset in the playground restores the shipped example.

The component explorer also has a live appearance editor. Choose a preset,
preview mode, typeface, density, corner radius and text size, or override colors
for each mode. Settings stay in this browser and do not reset the running
example. Copy CSS exports the renderer tokens; Reset theme restores Graphite.

After changing the catalog, examples, compiler, packages, renderer or `playground.rs`, rebuild
from the repository root. The script refreshes the `web/ubi-ui` renderer copy
from `ubi-ui/web` and the shared codec, and invokes Cargo with a 128 MiB
WebAssembly memory limit. Node is only needed for rebuilding and testing.

```powershell
rustup target add wasm32-unknown-unknown
node examples/landing-page/build-playground.mjs
node --test examples/landing-page/playground.test.mjs
cargo test --locked --example playground --test native_runtime --test dev
```

## Verification

```powershell
cargo run --locked -- check --root examples/landing-page
cargo run --locked -- test --root examples/landing-page
cargo run --locked -- build --root examples/landing-page
```

Check that heat values 0, 55 and 100 display 0, 660 and 1200 metres.
Try the platform buttons, both clipboard controls and the mobile menu.
With reduced motion enabled, the balloon should start paused.
