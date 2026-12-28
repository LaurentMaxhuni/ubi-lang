# Ubi setup: a terminal installer

## Intent

A newcomer pastes one command, picks what they want to build, and gets a working Ubi. The installer looks good and sets up missing tools. The maintainer approved a TUI over a double-click app on 2026-12-27.

## Goals

- One menu design on Windows x64, macOS (arm64, x64) and Linux x64, started by the existing install commands.
- Only offer what is missing. Show every action before anything is installed.
- Ubi still installs when an extra fails. The finish screen says what failed and how to fix it.
- `ubi setup` later updates Ubi, adds tools or uninstalls.

## Non-goals

A windowed installer, code signing, installing Xcode, installing an emulator or device, and the compiled Android and iOS toolchains (NDK, CMake, Rust mobile targets).

## Anti-goals

Changing unattended installs. Accepting a license for the user. Removing anything setup did not install. Leaving a terminal broken after an error.

## Approaches

1. **TUI in the `ubi` binary, scripts as bootstrap (chosen).** One implementation and testable screens. The scripts must handle releases without `setup`.
2. TUI written in both PowerShell and sh. Works before the download, but duplicates everything and is hard to test.
3. A separate installer binary. Same code as 1, plus another artifact per platform to build and verify.

The maintainer chose the terminal. Approach 1 within it is the builder's call.

## Screens

```
  ▲ ubi  v0.4.0                 Windows x64

  What do you want to build?
  [x] Web, desktop, APIs, CLI   ready to go
  [ ] Android apps              needs JDK, Gradle, SDK
  [ ] Compiled builds           needs Rust

  Extras
  [x] Add ubi to PATH
  [x] VS Code extension         VS Code found
  [ ] Create a starter project

  ↑↓ move   space toggle   enter install
```

- **Choose:** the first row is always on. On macOS an "iPhone apps" row shows Xcode as found or links to the App Store. Rows whose tools all exist read `ready to go`.
- **Confirm:** each action with its source and destination. Enter starts, Esc goes back.
- **Progress:** one line per action with a state, and a bar for downloads.
- **Finish:** results, fixes for failures, and the next command to type.
- When Ubi is already installed, a first screen offers Update, Add tools and Uninstall.
- `NO_COLOR` is respected. Below 60x20 the menu asks for a larger window.

## Behaviour

- **Launch:** the script downloads and verifies the release into a temp folder, then runs that binary's `setup`. Cancelling installs nothing.
- **Old releases:** v0.3.0 and earlier have no `setup`. The script then behaves exactly as it does today.
- **No menu** when there is no terminal, when `CI` is set or with `UBI_NO_MENU=1`. The script then behaves as today. `UBI_WITH=android,rust,vscode` adds extras unattended.
- **Existing settings** `UBI_VERSION`, `UBI_INSTALL_DIR` and `UBI_NO_MODIFY_PATH` keep their meaning.
- **PATH:** Windows edits the raw user value as today. The script updates the calling session. macOS and Linux add one marked block to the shell profile, only when chosen in the menu.
- **Android** covers `ubi dev --android --native`. The row says a device or emulator is still needed. JDK 21 (Temurin) and Gradle 9.7.1 go in Ubi's own tools folder. The SDK goes where Ubi already looks for it. Global `JAVA_HOME` is untouched.
- **Licenses:** Google's current tools install without asking (`sdkmanager --licenses` is a no-op since 24.0). Before downloading anything from Google, the menu steps aside, setup shows the license text from Google's package index and the user must type `accept`. Unattended Android setup fails with instructions if no acceptance is recorded.
- **Rust:** the menu steps aside for the official `rustup-init`. Setup then builds a tiny program to prove the linker works. The row does not promise compiled desktop builds, which need a source checkout.
- **VS Code:** installs the `.vsix` published with the same release. Unavailable if that release has none or VS Code is absent.
- **Starter:** asks for a folder and uses the existing universal template.
- **Detection** runs tools and reads versions. A file merely existing on PATH does not count.
- **Downloads** are HTTPS from the official source and SHA-256 checked before use.
- **Uninstall** lists what setup recorded and removes only that. It keeps the Android SDK and Rust, because other programs may use them, and says so.

## Left to the builder

Colours, spinner, wording beyond the copy above, and module layout inside `src/setup/`.
