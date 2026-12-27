# Pass arguments without Node.js

From the repository root, use Ubi v0.2.0 in Bash or PowerShell 7. The
interpreter runs [argv.ubi](argv.ubi) without Node.js.

The JSON array passed to `--args` contains the function’s positional
arguments. `main` takes one argument of type `List<string>`, so the outer
array contains one inner array. The inner array contains the strings.

```sh
ubi run examples/node-free/argv.ubi --engine interpreter --args '[["red","blue"]]'
```

This passes a list of two strings. The command prints `red|blue` followed
by a newline and exits with status 0.

```sh
ubi run examples/node-free/argv.ubi --engine interpreter --args '[[]]'
```

This passes one empty list. `main` returns an empty string, so the CLI prints a
blank line and exits with status 0. An outer array of `[]` would supply no
arguments.
