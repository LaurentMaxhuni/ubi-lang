# Write your first Ubi package

For a bundled website package, see [@ubi/web](REFERENCE.md#web-pages)
(0.5 development only). Run `ubi add @ubi/web` with the development CLI to
install the records and helpers used in the [two-page example](../examples/web-pages/README.md).

Build a math library and call it from a separate CLI project. You need the Ubi CLI and an empty working directory. No registry account or network access is required for this walkthrough.

## 1. Create a library

```sh
ubi new math --template library
ubi test --root math
```

Expect `PASS test_double`. Open `math/ubi.package.json`. The package name is `@local/math`, the initial version is `0.1.0` and `exports` points to `lib.ubi`. The optional generator creates an example test in a consumer project.

## 2. Add an export

Keep `double` and append this line to `math/lib.ubi`.

```ubi
export fn triple(value: int) int = value * 3
```

Create `math/tests/triple.ubi`.

```ubi
import { triple } from "../lib.ubi";

export fn test_triple() bool = triple(7) == 21 and triple(-2) == -6
```

```sh
ubi test tests/triple.ubi --root math
```

Look for `PASS test_triple`. The default command runs the starter test entry. Specify the new file to exercise this test.

## 3. Install it in a second project

Stay in the parent directory containing `math`.

```sh
ubi new demo --template cli
ubi add @local/math ../math --root demo
```

The dependency path resolves from `demo`. Its sibling is `../math`. Look for the installed copy in `demo/ubi_modules` and the dependency pin in `demo/ubi.lock.json`.

Create `demo/tests/triple.ubi`. This time import the package by name, exactly as a user would.

```ubi
import { triple } from "@local/math";

export fn test_import() bool = triple(14) == 42
```

```sh
ubi test tests/triple.ubi --root demo
ubi install --root demo
ubi test tests/triple.ubi --root demo
```

Expect `PASS test_import` both times. If the library test passes but the consumer fails, check the exported name, the manifest entry and the installed version. Make edits in `math`, never in the installed copy. Restore checks the locked source, so keep the sibling directory available.

## 4. Share your library

Give the project a README with an install command, a minimal import, expected output, supported targets and any host capabilities it requires. Include tests and a license. Keep changes to the public API visible in release notes.

A local path only works for someone with the same checkout layout. For distribution, see [Git commit pins and local registry publishing](DEVELOPER.md#packages-and-generators). Publishing to a local directory leaves the package on your machine. A community package can live in its own repository without changing the Ubi compiler.
