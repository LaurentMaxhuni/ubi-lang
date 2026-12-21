import {DatabaseSync} from "node:sqlite";
import {createSqliteStorage} from "../../std/storage/sqlite.mjs";
import {readFileSync} from "node:fs";
import assert from "node:assert/strict";

const source = readFileSync(new URL("../../src/host_runtime.js", import.meta.url));
const {createFetchCapability, callHostAsync} = await import("data:text/javascript;base64," + source.toString("base64"));
const [, , path, origin] = process.argv;
const db = new DatabaseSync(path);
const storage = createSqliteStorage(x => x, db, "ui");
if (!origin) {
  const saved = JSON.parse(storage.get("task")).values[0];
  assert.deepEqual(JSON.parse(saved.value), {title: "Native λ", done: false});
  db.close();
  process.exit(0);
}
const client = createFetchCapability({origins: [origin]});
const reply = await callHostAsync("httpRequest", [client, "GET", origin + "/tasks/42", "{}", ""], JSON.parse);
assert.equal(reply.tag, "Ok");
assert.equal(reply.values[0][0], 200);
assert.equal(JSON.parse(storage.set("task", reply.values[0][2])).tag, "Ok");
db.close();
