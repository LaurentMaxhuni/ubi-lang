# Shared core performance

Run from the repository root on Linux with Ubi and Rust on PATH.

```sh
set -e
ubi test priority.ubi --root examples/shared-core
ubi test bench.ubi --root examples/shared-core
ubi build bench.ubi --root examples/shared-core --backend rust --out-dir target/ubi-perf
cp examples/shared-core/bench.rs target/ubi-perf/
rustc --edition=2021 -O -Cpanic=abort target/ubi-perf/bench.rs -o target/ubi-perf/bench
target/ubi-perf/bench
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

Initial Linux x86-64 WSL run, rustc 1.97.1, existing Dec 19 debug Ubi compiler
emitting optimized Rust. Repeat on a fresh compiler before release decisions.

| Workload | Rust ns | Ubi ns | Ubi/Rust |
| --- | ---: | ---: | ---: |
| Priority | 0.93 | 0.89 | 0.92 |
| 4,096 integer iterations | 18,243 | 17,279 | 0.96 |
| Filter and fold | 609 | 23,484 | 39.10 |
| Direct loop | 666 | 4,023 | 6.21 |
| Direct loop vs checked Rust | 1,814 | 3,967 | 2.17 |

The generated pipeline clones both vectors, materializes the filtered list
and uses reference-counted callbacks. Profile these costs separately before
attributing the gap. The direct loop avoids the intermediate list.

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
