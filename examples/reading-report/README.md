# Reading report

Each nonblank line describes one reading session as `title | pages`.
The report counts sessions per title, flags long sessions (30 pages or
more), and counts skipped rows. Titles are case sensitive. Page counts
must be integers from 1 to 10,000. A sheet holds a positive number of rows.

From this directory with the current Ubi CLI on PATH, run

```sh
ubi install
ubi test main.ubi
ubi run main.ubi --engine interpreter
ubi run main.ubi --engine node
```

Both engines should report two Atlas sessions, one Moon session, one long
session, two sheets and one skipped row. The order of JSON fields can differ.
The checked-in lock pins all six source packages. No network access is needed.

For custom input, call `report` with a text string and rows per sheet.

```sh
ubi run main.ubi --function report --args '["Moon | 32\nAtlas | 8",1]' --engine interpreter
```
