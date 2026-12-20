# Task board

From the repository root with Ubi on PATH, build into the ignored output
directory and serve the checkout on loopback only.

```sh
ubi test kanban/main.ubi --root ubi-ui
ubi build kanban/main.ubi --root ubi-ui --out-dir ubi-ui/.ubi-build
python -m http.server 8080 --bind 127.0.0.1
```

Open [Task board](http://127.0.0.1:8080/ubi-ui/kanban/). Use the same
browser profile and origin to restore local data. The browser saves the
board model on each change. No account or remote database is involved.
Keep one editing tab open. If storage is unavailable or the saved model
cannot be read, the app displays a warning and keeps changes in memory.

Create up to eight boards with 100 cards total. Advance and Back move a
card to the end of an adjacent lane. Move up and Move down swap neighbors
among visible cards on the current board. Search titles or use `#label` to
narrow the view. High priority only combines with the search field.
