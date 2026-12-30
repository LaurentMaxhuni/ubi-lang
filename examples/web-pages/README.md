# Field notes

**0.5 development only.** This two-page website needs a CLI built from the
checkout containing this example. The published 0.4 CLI lacks `@ubi/web`.
Both pages work without JavaScript. The CLI generates HTML without Node.

## Try it in a fresh directory

Run this PowerShell block from the repository root. It copies the example
sources, then installs the bundled package locally.

```powershell
cargo build --locked --bin ubi
$ubi = (Resolve-Path .\target\debug\ubi.exe).Path
$demo = Join-Path ([IO.Path]::GetTempPath()) ("field-notes-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $demo | Out-Null
Copy-Item -Path .\examples\web-pages\ubi.json, .\examples\web-pages\src, .\examples\web-pages\tests, .\examples\web-pages\web -Destination $demo -Recurse
Set-Location $demo
& $ubi add '@ubi/web'
& $ubi test
& $ubi package --target web
& $ubi dev --port 0
```

Expect `PASS test_pages`. Open the printed loopback URL. Follow **About the
notebook** to `/about.html` and **Read the latest note** back to `/`. Save an
edit in `src/main.ubi` or `web/style.css` to reload. Stop with Ctrl+C.

Packaging writes `index.html`, `about.html`, `style.css`, `sitemap.xml`,
`robots.txt` and compiled `modules/` in `.ubi-dist/web/`. Change the example
origin to your public origin or use an empty string to omit generated URLs,
sitemap and robots file. Serve the output at the root of an HTTP site.
Packaging preserves unrelated files, including pages removed from the source.
Use a fresh output directory for each publication, for example
`& $ubi package --target web --out-dir public-v2` with a new directory name.

## Start your own site

In an empty project, install `@ubi/web` with the same `add` command. Use
[ubi.json](ubi.json) and [src/main.ubi](src/main.ubi) as a starting point.
`site() Site` declares addresses and metadata. `view(path: string) List<Element>`
returns the content of the requested page. Keep both exports pure and synchronous.
The optional `web/` folder holds public assets. Remove the stylesheet link
from `site()` if you omit the CSS. See the [page rules](../../docs/REFERENCE.md#web-pages)
for address, escaping and runtime limits.
