# Web pages in Ubi

Status: approved 2026-12-30. Steps 1 (pages) and 2 (data) of 4 toward
websites without handwritten HTML, CSS or JavaScript. Target: 0.5 development.

## Why

Ubi should let anyone build a website in one language. Browsers still need HTML,
CSS and JavaScript, but the compiler should generate them. Today a content
website needs a handwritten HTML file per page, a JavaScript file that turns the
Ubi view into browser nodes, and a Node script for static output. Our own website
has 11 nearly identical HTML files because of this.

This is a feature for every Ubi user. Our website is its first user and its test.

## Goals

- Declare every page's address, title, description and content in Ubi.
- `ubi package --target web` writes complete HTML and a sitemap without Node.
- `ubi dev` serves the same HTML.
- Pages show their content with JavaScript turned off.
- Move the example and package lists on our website out of JavaScript.
- Keep every current website address, title, description and share preview.

## Non-goals

- Handling clicks, typing or storage in Ubi pages (step 3).
- Typed styles (step 4). CSS and JavaScript files keep working as assets.
- Server rendering per request, addresses with parameters, or a client router.
- Rewriting the playground editor or landscape.
- Removing Node from the playground's WebAssembly build.

It would be a failure if pages needed more JavaScript than today, if existing
custom web hosts or Ubi UI apps broke, or if this only worked for our website.

## Approaches

1. **Two Ubi exports, rendered by the CLI (chosen).** `site()` lists the pages
   and `view(path)` returns one page's content. The interpreter already in the
   CLI runs both, so no Node is needed.
2. **Page settings in `ubi.json`.** Simple to read, but titles and addresses
   would sit outside Ubi, unchecked, and could not share values with the pages.
3. **An HTML template with placeholders.** Smallest change, but people would
   still write HTML and one JavaScript mount file.

One `site()` call returning every page's content was also considered. Runtime
calls return at most 100,000 values, so a large site would hit that limit.
Separate calls apply the limit per page and let `ubi dev` render only the page
being viewed. Our largest page today returns 3,395 values.

## What people write

```ubi
import { Site, Page, Element, page, el, attr, text } from "@ubi/web";

export fn site() Site {
    Site {
        origin: "https://example.com",
        language: "en",
        head: [el("link", [attr("rel", "stylesheet"), attr("href", "/style.css")], [])],
        pages: [
            page("/", "Home", "What this site is about."),
            Page { ...page("/about.html", "About", "Who we are."), scripts: ["/about.js"] }
        ]
    }
}

export fn view(path: string) List<Element> {
    if (path == "/about.html") { [el("main", [], [text("About us")])] }
    else { [el("main", [], [text("Hello")])] }
}
```

`@ubi/web` is a bundled package, installed with `ubi add @ubi/web`. Its element records and helpers come from the
website's `src/dom.ubi`, minus the helpers only our website uses.

| Record | Fields |
| --- | --- |
| `Site` | `origin`, `language`, `head: List<Element>`, `pages: List<Page>` |
| `Page` | `path`, `title`, `description`, `head: List<Element>`, `body: List<Attribute>`, `scripts: List<string>` |
| `Element` | `tag`, `attributes`, `children`, `content` (unchanged) |
| `Attribute` | `name`, `value` (unchanged) |

## Rules

**Choosing this mode.** For the web target only, the CLI looks for website exports
before it looks for host files. The entry is a website when its exported,
non-generic, synchronous, effect-free, zero-argument `site` returns
`ubi_modules/@ubi/web/lib.ubi::Site`. It must also export an equivalent
`view(path: string) List<Element>` using that module's `Element`. A wrong `view`
is an error that names the expected signature. The check uses the resolved type
name. It does not verify where the package came from. Every other project keeps
today's host selection, including mobile previews.

**Files.** Files in `web/` are copied as assets, and the folder is optional.
`app.js`, `style.css` and `storage.js` are not required. An asset with the same
path as a generated file is an error, so a leftover `web/index.html` fails
clearly. `.ubi` files in `web/` are served as UTF-8 plain text.

**Addresses.** `/` writes `index.html`, `/about.html` writes `about.html` and
`/about/` writes `about/index.html`. Paths start with `/` and end in `/` or
`.html`. They cannot contain queries, fragments, percent-encoding, backslashes,
empty segments or segments starting with a dot, or use `/__ubi/` or `/modules/`.
All output paths are checked before anything is written. Two pages, or a page
and an asset, cannot write the same file, differ only by letter case, or need
one name as both file and folder. Development and packaging share one route table.

**Generated head.** Character set, viewport, title, description, canonical link,
`og:title`, `og:description`, `og:url` and `og:type`, then `Site.head`, then
`Page.head`. Each entry in `scripts` becomes a module script. The canonical link,
`og:url` and sitemap need an address, so an empty `origin` omits them. A nonempty
`origin` must be an `http` or `https` origin without a path.

**Safety.** Markup is trusted: the site's author controls tags and attributes.
Text and attribute values are always escaped, so data shown as text is safe.
Escaping does not make every attribute safe, so the renderer also rejects:

- unsafe or duplicate attribute names, compared without letter case
- `on*` and `srcdoc` attributes, and `javascript:` in URL attributes
- `style` elements, and `script` elements with children or without `src`
- children inside void elements, and text nodes with a tag's fields set

SVG names such as `viewBox` keep their case. Sitemap addresses are XML-escaped.
Errors name the page path. There is no raw HTML escape hatch.

**Limits.** Each call returns at most 100,000 values and 4 MiB. Ubi's existing
32-level nesting limit allows text inside about 14 nested elements; our deepest
page uses 10 levels including text. Going deeper reports the page and explains the limit. Both
exports run with a limit of 10 million interpreter steps, so a runaway loop
cannot freeze `ubi dev`. Our heaviest page needs 8,790.

**Other output.** `sitemap.xml` and `robots.txt` are written when `origin` is
set. A project's own `web/robots.txt` or `web/sitemap.xml` replaces the
generated one; these are the only two exceptions to the collision rule.
Compiled modules still ship in `modules/`, so page scripts can call Ubi
functions through the existing `/__ubi/modules/` rewriting.

**Development.** `ubi dev` renders the requested page with the same renderer and
adds the reload script. Page routes, runtime and compiled modules form one
snapshot that is replaced only after a successful build. A rejected edit shows
the existing error overlay over the last good pages. This applies to websites
only; other hosts keep their current error behavior. Unknown addresses return 404.

**Other targets.** Mobile, desktop and CLI packaging do not change.

## Moving our website

- `src/main.ubi` exports `site()`, and `view` takes page paths. The 11 HTML files
  and `host.js` go away. Page scripts attach to HTML that already exists, and
  `data-host` is removed. Body classes stay.
- `/theme-boot.js` stays a classic script before the first stylesheet, through
  `Site.head`, so dark pages do not flash light.
- `host.js` creates icons today. A page script fills them before other handlers
  run, with their space reserved.
- Package details and example names, categories and descriptions become typed
  Ubi records, imported from the entry so they are always built. JavaScript reads
  the compiled modules. Ubi also renders the lists and first item, which are empty
  containers today, so those pages are useful without JavaScript.
- Example programs become real `.ubi` files in `web/`, loaded as assets. CI
  checks that each compiles. The packages, examples, playground and showcase
  pages change together.
- `build-site.mjs` calls `ubi package` and keeps only our extra steps: copying the
  installer and guides and checking the playground.
- Packages put modules in `modules/`. A Vercel rewrite keeps the old
  `/__ubi/modules/` addresses working, so only one copy ships.
- CI installs packages and builds the site before testing it. The theme test reads
  the built HTML and fails if it finds no pages.

## Verification

- Unit tests: escaping, void elements, invalid names, duplicate or unsafe paths,
  asset and letter-case collisions, attribute rules, SVG, empty origin, missing or wrong `view`.
- A test that packages a site in a fresh directory with Node unavailable.
- A test that `ubi dev` and `ubi package` produce the same HTML apart from the
  reload script and module addresses.
- A test that a rejected edit keeps the last good pages and that a runaway loop
  stops with an error.
- Existing custom-host, built-in UI host and mobile packaging tests still pass.
- Website: compare each page's title, description, address, share tags and body
  before and after. Open every page in a browser, including with JavaScript off,
  in light and dark themes and at phone width.
- Update `SPEC.md`, the reference, app guide, package list and website docs, and
  mark the feature as development-only.

## Left to the builder

Module layout in `src/`, helper names beyond those shown, exact error wording,
and how icons are filled in, provided pages do not visibly jump on load.
