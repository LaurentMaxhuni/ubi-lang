# Ubi UI — shared component core

Source-owned components for web, mobile and desktop. The browser host compiles
the same Ubi examples to JavaScript and renders semantic HTML controls. The
Rust desktop backend runs
the existing checked Rust interpreter directly; it needs no Node, DOM or
JavaScript host. Existing Ubi JavaScript, Electron and Capacitor targets remain
available independently.

## Composed controls

The [workshop example](examples/workshop.ubi) combines four reusable
views from [patterns](patterns). Each caller supplies a unique root key.
Child keys use that key plus a suffix, so reserve the prefix for that view.

| View | Behavior |
| --- | --- |
| `profileRow` | Shows labelled initials and a name. Omits blank subtitles. |
| `quantityPicker` | Sends separate decrease and increase messages. The reducer owns the value and enforces the limits. |
| `completionSummary` | Shows counts and a bounded progress bar. A nonpositive total displays an empty state. |
| `retryNotice` | Shows a warning and a retry action. Pass a pending flag to disable repeated clicks. |

From the repository root, check the views and the example reducer with

```sh
ubi test patterns/tests.ubi --root ubi-ui
ubi test examples/workshop.ubi --root ubi-ui
ubi build examples/workshop.ubi --root ubi-ui --out-dir target/workshop-demo
```

The generated module is `target/workshop-demo/examples/workshop.mjs`.
Call `view(init())` for the initial two seats or `view(9)` to exercise
recovery from an out-of-range saved value.

## Web and WebViews

```powershell
cargo run --locked --example ui-web-export -- target/ubi-web
python -m http.server 4319 --bind 127.0.0.1 --directory target/ubi-web
```

Open `/` on that server for eighty-two interactive component applications and the
gallery. The output is a portable static directory with relative assets; bundle
it in mobile or desktop WebViews, or deploy it to a web host. The same source
modules and reducers run in the native Rust host below. See the [browser host
API](web/README.md) for custom applications, lifecycle and deployment details.

## Shared preview styles

Choose Style in the documentation header and copy a component's Native command.
The optional `--style` argument accepts a colon-separated snapshot with these fields
in order: font slug, size (12–18), padding (6–18), radius (0–32), light or dark,
accent, text on accent, surface, border, background and text. Colors are six hex
digits without a prefix. Omit the flag for the application's original defaults.

```powershell
cargo run --locked --features native-ui -- ui examples/components/slider.ubi --root ubi-ui --style space-grotesk:14:10:22:dark:76ffdb:000000:232323:454545:111111:f3f3f3
```

## Run

From the repository root, with Rust/Cargo and a desktop GPU driver:

```powershell
cargo run --locked --features native-ui -- ui examples/gallery.ubi --root ubi-ui
cargo run --locked --features native-ui -- ui examples/counter.ubi --root ubi-ui
```

Tab/Shift+Tab move focus and reveal offscreen controls. Enter/Space activate
buttons and toggles. Slider supports drag, arrows, Home/End. Inputs support
Unicode scalar editing, Home/End, Backspace/Delete, select all and IME commit.
Pointer release activates only the captured control under the pointer. Disabled
and busy controls neither focus nor dispatch. Escape/window focus loss cancel
capture. ScrollView clips both drawing and hit testing; nested wheel routing
falls back to an ancestor at a scroll boundary.

## Write Ubi

Import ordinary source files from `packages/ubi-ui/`. No registry or special UI
syntax is assumed. For a local-only screen, export three pure synchronous functions:

```ubi
export fn init() -> Model { /* initial model */ }
export fn update(model: Model, event: Event<Message>) -> Model { /* new model */ }
export fn view(model: Model) -> View<Message> { /* keyed component tree */ }
```

With `ubi ui`, `init` and `update` can also take `Http` or `Storage` parameters
with declared effects and explicit CLI grants. Keep `view` pure. See the
[HTTP and SQLite screen](../examples/native-data/README.md) for a runnable example.

See the complete [counter](examples/counter.ubi), [gallery](examples/gallery.ubi),
and [individual examples](examples/components/).
`core.ubi` defines schema-1 records/tagged enums. Each component has its own source
file under `packages/ubi-ui/components/`; `components.ubi` preserves the public
facade. Import a single component directly:

```ubi
import { button } from "packages/ubi-ui/components/button.ubi";
```

Use a relative path from your application. Containers take `(key, props, children)`.
Controls take their content/value/message followed by optional props. Keys are
globally unique per view. Duplicate props are rejected; do not pass a prop already
owned by a constructor (for example Content on a Button or Width on IconButton).

The native host owns model state, validates event bindings and Ubi types, and
commits model/tree together after successful evaluation and view validation.
Equal models skip `view`. Reconciliation retains matching keys and kinds, reports
mount/update/unmount deltas and releases focus/scroll/layout resources. Replacing
a kind remounts its key. Derived state uses normal pure Ubi functions. Automatic
dependency-tracked signals are not implemented; changed models evaluate the full
Ubi `view`, then only changed keyed nodes invalidate layout.

## Crates

| Crate | Responsibility |
| --- | --- |
| `ubi-ui-core` | Validated trees, component properties, lifecycle changes, accessibility records |
| `ubi-ui-layout` | Retained Taffy nodes, flex/grid/absolute layout, measurement, clipping, scroll geometry |
| `ubi-ui-input` | Focus, hit testing, capture, keyboard controls, editing, typed events |
| `ubi-ui-theme` | Light/dark/custom Rust tokens and subtree inheritance |
| `ubi-ui-render` | Original batched wgpu 2D pipeline, rounded primitives, cached fontdue glyph atlas |
| `ubi-ui-platform` | winit desktop lifecycle, surfaces, DPI, event routing and PNG capture |

The compiler library adds `Compiler::runtime()` and `Runtime::invoke()` using
owned JSON data, recursively validated against actual Ubi types. It promotes the
existing interpreter; AST/type/effect/module semantics and JavaScript generation
are reused. Native exports cannot receive functions or implicit host authority.
The existing one-million-step, 32-call-frame and 32-aggregate-depth limits apply.
Native boundary limits: 100,000 values, 4 MiB string/key bytes. UI limits: 4,096
nodes, depth 32, 256-byte keys, 64 props/node and 16 KiB per text field.

Layout uses logical pixels and cached intrinsic text measurements; glyphs render
at physical DPI. One atlas binding and one draw call render each submitted frame.
Idle windows wait for events; unchanged hover positions do not request frames.
Glyph/measurement caches and per-frame vertex counts are bounded. Atlas recycling
does not invalidate a frame already in flight because queue writes/submissions
retain their order. There is no claim of GPU performance based on CPU timings.

## Implemented components

The [catalog](catalog.json) contains 83 components, each with a separate module,
runnable example and documentation page:

- Layout: Window, View, Column, Row, Flex, Grid, ScrollView, Card, Separator.
- Content: Text, Heading, Button, IconButton, Avatar, ButtonGroup, Field, Kbd, Label.
- Input: Checkbox, Switch, Slider, Input, PasswordInput, NumberInput, RadioGroup,
  SearchInput, SegmentedControl, TextArea, Toggle, ToggleGroup.
- Navigation/disclosure: Breadcrumb, Link, Tabs, Accordion, Collapsible.
- Feedback: Alert, Badge, Empty, Progress, Skeleton.
- Application: Dialog, AlertDialog, Drawer, Popover, Tooltip, Toast, Select,
  Combobox, DropdownMenu, ContextMenu, CommandPalette, Pagination, Stepper,
  Timeline and Table.
- Effects: SpotlightCard, TiltCard, CardStack, Carousel, Dock, Marquee,
  NumberTicker, TextReveal, RotatingText, ShimmerButton, BorderBeam,
  AuroraBackground, GridBackground, ScrollReveal AnimatedList, Sculpture and GradientText.
- Compositions include Metric Tile, Goal Meter, Profile Pass, Release Banner,
  Kinetic Title, Aurora Quote, Save Button, Reaction Counter, Signal Bars and Rank Swap.

Controls are controlled by Ubi state. RadioGroup/Tabs select during arrow
navigation. SegmentedControl/ToggleGroup arrows move focus; Space/Enter select or
toggle. NumberInput accepts signed integer text and clamps arrow-step commits to
its configured range. TextArea supports newlines and multiline caret movement.
Avatar displays initials; Link dispatches an application
message. Label is visible text: also provide an accessible name on its control.

SplitView, date pickers, Spinner and separate blocks/data/AI/icons packages remain
deferred. Motion belongs to host presentation: Ubi owns logical state and typed
events. The [motion verification notes](../docs/ubi-ui-motion-verification.md)
record integration status and platform limits. Decorative native fallbacks are
documented per component.

## Documentation and captures

```powershell
cd ubi-ui/docs
npm ci
npm run dev
# Production static export to out/:
npm run build
```

Next.js/React/Tailwind are confined to this documentation portal. It reads actual
Ubi declarations, the catalog and complete examples during build. The portal has
eight guides and 82 component pages, grouped navigation, Ctrl/Cmd+K search, theme
switching, source copying and Preview/Native/Code tabs. Preview runs the actual
compiled Ubi application with working web controls; Native provides its desktop launch command; Code shows highlighted Ubi source. Reset restarts the preview, while
theme changes preserve its state. The build exports the browser apps automatically.

Generate new captures in an empty directory (files never overwrite):

```powershell
cargo run --locked --features native-ui --example native-ui-capture -- <existing-empty-directory>
cargo run --locked --features native-ui --example native-ui-capture -- --components <existing-empty-directory>
cargo run --locked --features native-ui --example native-ui-capture -- --motion <existing-empty-directory>
cargo run --locked --features native-ui -- ui examples/gallery.ubi --root ubi-ui --capture <new.png>
cargo run --locked --features native-ui -- ui examples/gallery.ubi --root ubi-ui --smoke
```

Component capture mode renders all 82 real examples at 900×480 in light and dark
themes. Overlay examples first dispatch their source-owned opening action. The captures
are optional test artifacts and are not used by the docs. Motion mode
samples real component updates at fixed timestamps using the native presentation
and GPU path.

`--smoke` creates a hidden native window, acquires a swapchain frame, renders the
Ubi view and presents it, then exits with a success marker. It does not claim
real OS keyboard automation. Separate Rust tests execute input-to-Ubi event flow.
Bundled Inter and its OFL license are in `assets/` and the portal's public assets.

## Verification and limitations

```powershell
cargo test --locked --workspace --features native-ui
cargo clippy --workspace --all-targets --features native-ui -- -D warnings
cargo fmt --all -- --check
cargo bench --locked --features native-ui --bench native_ui
```

See [verification evidence](docs/verification.md) for executed checks, measurements
and platform status. GPU tests require a working adapter and fail explicitly when
one is unavailable. In headless CI, configure a supported software adapter rather
than silently skipping the renderer tests.

Windows native and browser execution are verified. Linux/macOS native execution,
native WebAssembly/mobile hosts,
native screen-reader bridges, advanced text shaping/bidirectional text/font
fallback, clipboard and range selection, horizontal scrolling, arbitrary Ubi
color-token definitions are not implemented/verified. Expanded motion and
component verification is tracked separately in the
[current evidence](../docs/ubi-ui-motion-verification.md).
Accessibility records expose roles/names/values/states/bounds; password values
are redacted. Pure reducers run on the event thread under execution limits, so
expensive work belongs outside update/view. Events failing evaluation currently
report to stderr and preserve model/tree. An application error overlay and async
worker protocol remain future work.

The web host uses browser text editing, clipboard, shaping and accessibility
semantics; the preceding native text-engine limitations do not describe browser
controls. Physical-device verification of the expanded library remains pending.
