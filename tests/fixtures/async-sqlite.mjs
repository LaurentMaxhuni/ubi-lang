import assert from "node:assert/strict";
import {DatabaseSync} from "node:sqlite";
import {createAsyncSqliteStorage} from "../../std/storage/sqlite.mjs";
import {createAsyncStorageCapability} from "../../examples/offline-notes/.ubi-build/.ubi-host.mjs";
import {load, save} from "../../examples/offline-notes/.ubi-build/main.mjs";

const db = new DatabaseSync(":memory:");
const open = options => createAsyncSqliteStorage(createAsyncStorageCapability, db, "notes", options);
try {
  const notes = [{id:"a", text:"Café", rev:0}];
  assert.equal((await save(open(), JSON.stringify(notes))).tag, "Ok");
  assert.equal((await save(open({readOnly:true}), "[]")).tag, "Err");
  const cancelled = open({signal:AbortSignal.abort()});
  assert.equal((await save(cancelled, "[]")).values[0].tag, "Cancelled");
  assert.deepEqual((await load(open())).values[0].value, notes);
} finally {
  db.close();
}
