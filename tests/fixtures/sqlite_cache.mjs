import assert from "node:assert/strict";
import {DatabaseSync} from "node:sqlite";
import {createSqliteStorage} from "./sqlite.mjs";
import {createStorageCapability, createHttpCapability} from "./.ubi-build/.ubi-host.mjs";
import {refresh, cached} from "./.ubi-build/main.mjs";

const url = "https://example.test/tasks";
const tasks = [{id: 7, title: "Milk 💧", done: false}, {id: 9, title: "Tea", done: true}];
let response = [200, "{}", JSON.stringify(tasks)];
const http = createHttpCapability(async () => assert.fail(), {
  request: async () => JSON.stringify({tag: "Ok", values: [response]})
});
let db = new DatabaseSync("tasks.db");
const open = (scope, options) => createSqliteStorage(createStorageCapability, db, scope, options);
try {
  const first = open("work");
  assert.equal(cached(first).values[0].tag, "None");
  assert.deepEqual(await refresh(http, first, url), {tag: "Ok", values: [1]});
  db.close();
  db = new DatabaseSync("tasks.db");
  const work = open("work");
  const personal = open("personal");
  assert.equal(cached(personal).values[0].tag, "None");
  assert.deepEqual(cached(work).values[0].value, tasks);
  const readOnly = open("work", {readOnly: true});
  assert.deepEqual(cached(readOnly).values[0].value, tasks);
  response = [200, "{}", "[]"];
  assert.equal((await refresh(http, readOnly, url)).values[0].tag, "Cache");
  for (const [status, body, tag] of [[503, "[]", "Status"], [200, '[{"id": 1}]', "InvalidBody"]]) {
    response = [status, "{}", body];
    const error = (await refresh(http, work, url)).values[0];
    assert.equal(error.tag, "Request");
    assert.equal(error.values[0].tag, tag);
    assert.deepEqual(cached(work).values[0].value, tasks);
  }
  const raw = createSqliteStorage(x => x, db, "personal");
  const key = "a' OR 1=1 --";
  const text = "a\0b";
  assert.equal(JSON.parse(raw.set(key, text)).tag, "Ok");
  assert.equal(JSON.parse(raw.get(key)).values[0].value, text);
  assert.equal(JSON.parse(raw.remove(key)).tag, "Ok");
  assert.equal(JSON.parse(raw.get(key)).values[0].tag, "None");
  assert.equal(JSON.parse(raw.set(key, "x".repeat(4194305))).tag, "Err");
  raw.set("tasks", "broken");
  assert.equal(cached(personal).values[0].tag, "Decode");
  assert.deepEqual(cached(work).values[0].value, tasks);
  assert.throws(() => open("invalid/path"), TypeError);
} finally { db.close(); }
