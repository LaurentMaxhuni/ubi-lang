import {createInterface} from "node:readline";

const [database, ...origins] = process.argv.slice(1);
const http = origins.length ? createFetchCapability({origins}) : null;
let storage;
if (database) {
  const {DatabaseSync} = await import("node:sqlite");
  storage = createSqliteStorage(x => x, new DatabaseSync(database), "ui");
}
console.log("ready");
for await (const line of createInterface({input: process.stdin})) {
  const [operation, args] = JSON.parse(line);
  if (operation === "httpGet" || operation === "httpRequest") {
    console.log(await callHostAsync(operation, [http, ...args], x => x));
  } else {
    const methods = {storageGet: "get", storageSet: "set", storageRemove: "remove"};
    console.log(storage[methods[operation.replace(/Async$/, "")]](...args));
  }
}
