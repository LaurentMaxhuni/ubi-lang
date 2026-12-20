# Field notes

A revisioned notebook for one local, shared dataset. Use a current Ubi
CLI, Node 22.23.4 or newer with node:sqlite, and a modern Chromium browser.
From the repository root run

```sh
cd examples/offline-notes
ubi install
ubi test main.ubi
ubi build main.ubi
node server.mjs
```

Open [Field notes](http://127.0.0.1:8787/) and wait for the first sync and
service worker installation. Stop the server, reload the tab, save a note,
then restart the server. Click **Sync now** or wait up to 15 seconds in an
active tab. A second browser profile visiting the same URL can retrieve it.

[main.ubi](main.ubi) creates notes, reads and writes typed lists, and
checks that a sync response retains or supersedes every local revision. The browser host
serializes local writes with Web Locks and skips stale network responses.
IndexedDB stores local data. The service worker caches only the app files.
When changing the app, update the cache version in sw.js and close old tabs.

The loopback server merges by UUID in a SQLite transaction. Repeated
submissions are safe. Equal revisions with different text reject sync until
you edit again. Deletions win over edits. Empty records prevent stale clients
from restoring deleted notes. Merges above 100 live notes or 1,000 IDs reject
the whole batch. Local notes remain available. Each note allows 500 UTF-16
code units in the browser. The server stores notes in notes.db beside
server.mjs. All profiles on this machine can share that database. Use
sample data only. There is no authentication or secure erasure.

Search matches every word anywhere in the note, even offline. Export JSON
downloads all live notes as a plain array of strings, regardless of search.
Import JSON appends copies with fresh IDs. It rejects the whole file for
invalid entries, insufficient room or files above 350,000 bytes. Repeated
imports create duplicates. Backups contain plaintext.

For the isolated browser check, make Playwright and Chromium available
and run `node tests/fixtures/offline-notes.cjs` from the repository root
after the build. The check uses an ephemeral port and in-memory SQLite.
