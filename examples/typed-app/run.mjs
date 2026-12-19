// Run after building main.ubi. The demo needs no external service.
import {createServer} from "node:http";
import {DatabaseSync} from "node:sqlite";
import {once} from "node:events";
import {createSqliteStorage} from "../../std/storage/sqlite.mjs";
import {createFetchCapability, createStorageCapability} from "./.ubi-build/.ubi-host.mjs";
import {refresh, cached} from "./.ubi-build/main.mjs";

const server = createServer((_, res) => {
  res.setHeader("Content-Type", "application/json");
  res.end(JSON.stringify([
    {id: 1, title: "Check the API", done: true},
    {id: 2, title: "Review the release", done: false}
  ]));
});
const db = new DatabaseSync(":memory:");
try {
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const origin = "http://127.0.0.1:" + server.address().port;
  const http = createFetchCapability({origins: [origin]});
  const store = createSqliteStorage(createStorageCapability, db, "demo");
  console.log(JSON.stringify(await refresh(http, store, origin + "/tasks")));
  console.log(JSON.stringify(cached(store)));
} finally {
  server.close();
  db.close();
}
