# Shared core performance

Run from the repository root on Linux with Ubi and Rust on PATH.

```sh
set -e
ubi test priority.ubi --root examples/shared-core
ubi test bench.ubi --root examples/shared-core
ubi build bench.ubi --root examples/shared-core --backend rust --out-dir target/ubi-perf
cp examples/shared-core/bench.rs examples/shared-core/measure.rs target/ubi-perf/
rustc --edition=2021 -O -Cpanic=abort target/ubi-perf/bench.rs -o target/ubi-perf/bench
target/ubi-perf/bench
rustc --edition=2021 -O -Cpanic=abort -Ctarget-cpu=native target/ubi-perf/bench.rs -o target/ubi-perf/bench-native
target/ubi-perf/bench-native
```

Each case compares 128 inputs against handwritten Rust before timing. Both
implementations compile into one binary. After warmup, 15 paired samples
alternate order. Times are median nanoseconds per call. The ratio is the
median of paired Ubi/Rust times. Lower is better. The tiny priority function
includes harness overhead. These are CPU measurements without mobile calls.

Both list implementations receive the same freshly copied 4,096 integers.
The first Rust baseline uses an iterator sum on inputs known to fit i32.
The last checks every addition, closer to Ubi's required overflow behavior.
Ubi also enforces a nested call limit. Keep both checks when optimizing.

## Data operations and allocations

Run on Linux from the checkout. The separate allocation build counts calls
to allocate or grow memory and total requested bytes across 128 inputs.
This includes input preparation on both sides. It does not measure peak RSS.

This section needs the development version of Ubi. The published 0.5.0 CLI
generates a `UbiMap` without the conversions that `data.rs` uses, so the build
fails. Build the CLI from this checkout and put it first on PATH:

```sh
cargo build --locked --release --bin ubi
export PATH="$PWD/target/release:$PATH"
```

To use 0.5.0 instead, check out the `v0.5.0` tag and follow its README.

```sh
set -e
out=target/ubi-perf/data
ubi build data.ubi --root examples/shared-core --backend rust --out-dir "$out"
cp examples/shared-core/data.rs examples/shared-core/measure.rs "$out/"
host=$(rustc -vV | sed -n 's/^host: //p')
cargo build --locked --release -p serde_json --target "$host"
deps=target/$host/release
build_data() {
    rustc --edition=2021 -O -Cpanic=abort -L "dependency=$deps/deps" \
        --extern "serde_json=$deps/libserde_json.rlib" "$out/data.rs" "$@"
}
build_data -o "$out/time"
build_data --cfg allocations -o "$out/alloc"
"$out/time"
"$out/alloc"
```

Ordered map operations convert the same vector of pairs with `UbiMap::from`. The separate index benchmark builds a Rust HashMap from 1,024
keys with duplicates and queries it. Sorting uses sort_unstable on integers.
JSON compares typed integer arrays against the repository's locked serde_json.

### Results at 636711c

Median Ubi/Rust elapsed time across three runs of 15 paired samples each.
The x86-64 host was a Ryzen 7 7800X3D running Linux under WSL with rustc
1.97.1 and serde_json 1.0.157. Native CPU flags applied to the comparator
dependencies too. The last column is Android ARM64 under QEMU 8.2.2 on
the same machine. Physical ARM64 performance remains unmeasured.

| Workload | x86-64 | x86-64 native | ARM64 emulated |
| --- | ---: | ---: | ---: |
| Ordered lookup | 0.94 | 1.01 | 0.99 |
| Ordered update | 0.64 | 1.00 | 1.00 |
| Build and query a private index | 1.00 | 1.03 | 0.99 |
| ASCII uppercase | 0.97 | 1.01 | 1.00 |
| UTF-8 replacement | 1.00 | 1.00 | 0.99 |
| Sort 4,096 integers | 1.00 | 1.00 | 1.00 |
| Encode 4,096 integers | 0.56 | 0.56 | 0.38 |
| Decode 4,096 integers | 0.49 | 0.58 | 0.34 |

The first six cases matched Rust's allocation counts and requested bytes
on each target. The following totals include all 128 calls per case.

| JSON operation | Rust allocations | Ubi allocations | Rust bytes | Ubi bytes |
| --- | ---: | ---: | ---: | ---: |
| Encode | 1,280 | 256 | 10,469,376 | 8,388,864 |
| Decode | 1,536 | 256 | 7,542,656 | 6,700,416 |

Private integer indexes can use hashing when only a final lookup or membership
test observes the result. Exported maps keep insertion order. The first search of
a map scans it, and later searches use an index.
Compact integer arrays decode directly. Whitespace and decimal notation use the
general parser. These results do not cover arbitrary object graphs or key types.

### Repeat with native CPU flags or Android ARM64

After the Linux setup above, rebuild the comparison library with matching flags.
For Android, set ANDROID_NDK_HOME, install the aarch64-linux-android Rust target
and put qemu-aarch64-static on PATH. Commands below assume a Linux x86-64 host.

```sh
RUSTFLAGS=-Ctarget-cpu=native cargo build --locked --release -p serde_json --target "$host"
build_data -Ctarget-cpu=native -o "$out/native"
"$out/native"
triple=aarch64-linux-android
cargo build --locked --release -p serde_json --target "$triple"
deps=target/$triple/release
clang="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/clang"
for mode in time alloc; do
    set --
    if [ "$mode" = alloc ]; then set -- --cfg allocations; fi
    build_data --target "$triple" -Clinker="$clang" -Clink-arg=--target=aarch64-linux-android24 \
        -Ctarget-feature=+crt-static -Clink-arg=-static "$@" -o "$out/arm-$mode"
    qemu-aarch64-static "$out/arm-$mode"
done
```

## Compiled collection results

Linux x86-64 WSL, rustc 1.97.1, AVX-512 available. Rebuilt the Ubi compiler
from source. Alternated the two binaries five times. Each entry is the median
of the five reported ratios, with the range in parentheses. The target is
at most 1.10 times handwritten Rust's elapsed time.

| Workload | Default CPU | Native CPU |
| --- | ---: | ---: |
| Filter and fold | 1.02 (0.98–1.03) | 1.07 (1.06–1.10) |
| Direct loop | 1.01 (0.99–1.02) | 1.07 (1.06–1.09) |

The default binary detects AVX2 and AVX-512 at runtime for these reductions.
The native build lets both implementations use host instructions throughout.
Run the native binary on the build machine.

Immediate list callbacks avoid dynamic dispatch. Eligible local inputs are
borrowed. A separate optimization combines a simple integer comparison and
sum when all selected terms have one sign. Other predicates, escaping closures,
large values, near-limit calls and other CPUs can have different costs.
These timings cover this input distribution only.

### Historical baseline

Initial run using the Dec 19 debug Ubi compiler emitting optimized Rust.

| Workload | Rust ns | Ubi ns | Ubi/Rust |
| --- | ---: | ---: | ---: |
| Priority | 0.93 | 0.89 | 0.92 |
| 4,096 integer iterations | 18,243 | 17,279 | 0.96 |
| Filter and fold | 609 | 23,484 | 39.10 |
| Direct loop | 666 | 4,023 | 6.21 |
| Direct loop vs checked Rust | 1,814 | 3,967 | 2.17 |

## One Ubi rule, two native apps

Keep your existing screens. Edit priority.ubi and rebuild the library.
This example uses a hand-written scalar bridge. Zero signals a runtime fault.
The Kotlin wrapper throws on failure and the Swift wrapper returns nil.

```sh
rustup target add aarch64-linux-android aarch64-apple-ios
# Set ANDROID_NDK_HOME to the NDK installation before building Android.
node examples/shared-core/mobile.mjs android
node examples/shared-core/mobile.mjs ios
```

- Android ARM64, API 24+. Copy target/shared-core/android/libpriority.so to
  app/src/main/jniLibs/arm64-v8a/ and include Priority.kt in the app sources.
  Keep the package and class name for JNI. If shrinking, keep the class with
  `-keep class dev.ubi.shared.Priority { *; }`. Call
  `dev.ubi.shared.Priority.score(-1, true)` and expect 6.
- iOS ARM64 device. Link target/shared-core/ios/libpriority.a, import
  Priority.h in the bridging header and add Priority.swift to the app target.
  Call `Priority.score(days: -1, important: true)` and expect 6.
  Simulator slices and Xcode verification remain open.

The benchmark times the Ubi rule inside Rust. Measure Kotlin/JNI and Swift
call costs separately on devices before making mobile performance claims.
