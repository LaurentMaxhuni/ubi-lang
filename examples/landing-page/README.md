# Ubi website

From the repository root, run the Ubi development server.

```powershell
cargo run --locked -- dev --root examples/landing-page --port 3027
```

Open http://127.0.0.1:3027/. The dev server serves the browser host in
`web/` and the compiled module at `/__ubi/modules/src/main.mjs`.
Opening the HTML file directly skips compilation and module serving.

The playground passes heat to `altitude` in `src/main.ubi`. Its result moves
both balloons. Keep the visible code snippet in sync with that function.
The platform selector uses the same module's `targetNote` export.
The host draws both landscapes locally. Geist is bundled under the
[SIL Open Font License](Geist-LICENSE.txt).

## Verification

```powershell
cargo run --locked -- check --root examples/landing-page
cargo run --locked -- build --root examples/landing-page
```

Check that heat values 0, 55 and 100 display 0, 660 and 1200 metres.
Try the platform buttons, both clipboard controls and the mobile menu.
With reduced motion enabled, the balloon should start paused.
