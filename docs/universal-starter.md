# One counter across desktop, web and mobile

Edit `src/counter.ubi` to change every preview. Run `ubi test` to check
the counter logic in `tests/main.ubi`. The starter includes `@ubi/ui`.
After cloning, run `ubi install` to restore it from the lockfile.

Run one preview at a time. Press Ctrl+C to stop.

The web preview supplies its own browser interface. In 0.4 development builds,
`ubi package --target web` packages the same interface as a static site in
`.ubi-dist/web`. Serve that folder over HTTP.

Mobile packaging still requires host files that this starter omits, as does web
packaging in v0.3.0. To try those commands, create a separate task list with
`ubi new tasks --template app` and run them inside `tasks`.

| Command | Requirements |
| --- | --- |
| `ubi dev --web` | Open the printed URL in a browser. |
| `ubi dev --desktop` | Use a Ubi build with native UI enabled. |
| `ubi dev --android --native` | Use native UI, SDK 36, a JDK, Gradle on PATH and an authorized device or emulator. |
| `ubi dev --ios --native` | Use native UI on macOS with Xcode and a booted iOS simulator. |

Native mobile previews install or replace the Ubi Preview debug app.
Omit `--native` to open the web version in the device browser instead.
For multiple devices, set `ANDROID_SERIAL` or `UBI_IOS_UDID` to a listed ID.
If adb is missing, set `ANDROID_HOME` to the Android SDK directory.
