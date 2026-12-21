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
Ubi also enforces execution limits. Keep both checks when optimizing.

## Data operations and allocations

Run on Linux from the checkout. The separate allocation build counts calls
to allocate or grow memory and total requested bytes across 128 inputs.
This includes input preparation on both sides. It does not measure peak RSS.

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

Ordered map operations use the same vector of pairs specified by the Rust
export ABI. The separate index benchmark builds a Rust HashMap from 1,024
keys with duplicates and queries it. Sorting uses sort_unstable on integers.
JSON compares typed integer arrays against the repository's locked serde_json.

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
