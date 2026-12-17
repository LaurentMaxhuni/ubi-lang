# Node-free Ubi CLI

Goal: one installed Ubi CLI runs checked programs without Node or generating JavaScript.

1. Add PATH-empty CLI tests for JSON arguments, language faults, and a Ubi file-to-file report. Keep the existing JavaScript path as the default for compatibility.
2. Add `ubi run --engine interpreter`, reusing checked native evaluation and the bounded JSON marshaller. Reject unsupported capabilities before invoking user code. Preserve exit 1 for language faults and exit 2 for invocation errors.
3. Bind existing Storage parameters only when the caller supplies file grants. `--read-file key=path` grants bounded UTF-8 reads; `--create-file key=path` grants creation of a new file, never replacement or deletion. Program-supplied keys are never resolved as paths.
4. Document and exercise a report example with an empty PATH. Run the existing CLI and interpreter suites alongside the new tests.
