# Generic collection constraints

```powershell
cargo run -- run main.ubi --root examples/constraints
cargo run -- test main.ubi --root examples/constraints
```

Expected program output

```text
constraints: pear, apple, plum; pear=3, apple=2, plum=1; pear=true
```

`atLeast` uses `T: Comparable` to filter integers or floats while preserving
order and duplicates. The threshold and list elements must share a type.
The test calls the same function with both types using dot chaining.

`includes`, `unique` and `frequencies` share one implementation across equatable
element types. `T: Equatable` permits equality in their universally checked
bodies. Inference preserves the bound through imports, tuples, a fold callback
and a captured key. Functions and function-containing elements are rejected.

These helpers use immutable lists and linear scans; they preserve first-seen
order. `Equatable` follows ordinary equality: NaN is unequal to itself, so
deduplication retains repeated NaNs. It grants no arithmetic or ordering on T.
