# Contributing to Ubi

You can make a first contribution entirely in Ubi. Pick a [good first issue](https://github.com/LaurentMaxhuni/ubi-lang/contribute), read its expected result and check for an open PR. A short comment saying what you plan to try helps avoid duplicate work.

| I want to… | Start here |
| --- | --- |
| Write a library | [Build and consume a package](docs/PACKAGES.md) |
| Improve a diagnostic or fix a compiler bug | [Trace a program through the compiler](ARCHITECTURE.md) |
| Improve the docs | Run a snippet as written and include the output in your PR |
| Suggest a language change | [Read the roadmap](ROADMAP.md) and [propose an RFC](rfcs/README.md) |
| Ask for help or show an app | [GitHub Discussions](https://github.com/LaurentMaxhuni/ubi-lang/discussions) |

## DEV FIRST

Create a short-lived branch from `dev` and open your pull request against `dev`. This applies even if an older issue or GitHub's default base points to `main`.

Maintainers retarget contributor PRs to `dev`, review the updated diff and wait for CI before merging. Only a separate, approved promotion PR from this repository's `dev` branch may merge into `main`.

If `Verify main PR branch` fails, edit the PR and change the **base** to `dev`. Naming a branch in your fork `dev` does not qualify it for promotion.

## Make your first change

Please follow the [code of conduct](CODE_OF_CONDUCT.md) in issues, discussions and reviews.

Fork the repository on GitHub. Clone your fork, replacing YOUR-USERNAME with your handle, then fetch the latest `dev` from Ubi.

```sh
git clone https://github.com/YOUR-USERNAME/ubi-lang.git
cd ubi-lang
git remote add upstream https://github.com/LaurentMaxhuni/ubi-lang.git
git fetch upstream dev
git switch --no-track -c test-slug upstream/dev
```

For a library test, use an installed Ubi CLI or build from source with stable Rust and Cargo. From the repository root, try this small test.

```sh
cargo run --locked -- test tests.ubi --root std/slug
```

Expect `PASS test_slug`. Open [the library](std/slug/lib.ubi) and [its tests](std/slug/tests.ubi). Add a separate exported function whose name starts with `test_`, takes no parameters and returns `bool`. Run the same command again and check that the new test appears by name.

For example, this test documents how separators behave.

```ubi
export fn test_separators() bool = slug("red / blue") == "red-blue"
```

Change the expected value temporarily to see a failure. Restore it before committing. If you're working on a bug, keep a test that fails on the original code and passes with the fix.

## Choose checks that match your change

- **Ubi library** — Run the affected test file explicitly. For a package export, also test an importing project.
- **Bundled library source** — Lockfiles pin exact bytes, so even a comment in `std/*/lib.ubi` changes the hash. If `released_bundled_locks_still_install` fails, copy the released file to `std/NAME/legacy/` and list it in `PREVIOUS` in `src/deps.rs`. Ask in the PR if you'd like a maintainer to do this.
- **Rust compiler** — Run `cargo fmt --all -- --check`, then a focused test such as `cargo test --locked --lib parser_tests`. Run `cargo test --locked` for broader coverage. Some integration tests use Node.js 22.
- **Website** — Follow [the site guide](examples/landing-page/README.md). Check the affected interaction at desktop and phone widths.
- **Native UI** — Build with `cargo build --locked --features native-ui --bin ubi`. Include the OS, target and interaction you actually exercised. See [platform notes](docs/PLATFORMS.md).

## Open the pull request

Review `git diff` and `git status`. Stage only intended files. For the slug example, the commands are

```sh
git add std/slug/tests.ubi
git commit -m "Cover separators in slug tests"
git push -u origin test-slug
```

Open a PR from your fork and verify that the base is `LaurentMaxhuni/ubi-lang:dev`. Link the issue, explain the behavior and list the checks you ran, including anything you couldn't verify. Keep generated builds, local databases and credentials out of the diff. A draft PR is fine if you want feedback.

Use [issues](https://github.com/LaurentMaxhuni/ubi-lang/issues/new/choose) for reproducible bugs and scoped improvements. Remove secrets and private data from all examples. For security concerns, follow the [private reporting instructions](SECURITY.md).
