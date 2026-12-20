import {createIndexedDBStorage, openStorageDatabase} from "../../std/storage/indexeddb.mjs";

export async function checkStorage() {
  const name = "test-" + crypto.randomUUID();
  const other = name + "-other";
  await new Promise((resolve, reject) => {
    const request = indexedDB.open(other, 1);
    request.onupgradeneeded = () => request.result.createObjectStore("ubi_storage", {keyPath:"id"});
    request.onsuccess = () => { request.result.close(); resolve(); };
    request.onerror = () => reject(request.error);
  });
  try {
    const incompatible = await openStorageDatabase(other);
    incompatible.close();
    throw Error("Accepted incompatible schema");
  } catch (error) {
    if (!(error instanceof TypeError)) throw error;
  } finally {
    indexedDB.deleteDatabase(other);
  }
  let db = await openStorageDatabase(name);
  const open = (scope, readOnly) => createIndexedDBStorage(x => x, db, scope, {readOnly});
  const check = (a,b) => { if (a !== b) throw Error(JSON.stringify([a,b])); };
  try {
    const key = "a\0b";
    const value = "☕\0";
    check(JSON.parse(await open("a").set(key, value)).tag, "Ok");
    const controller = new AbortController();
    const pending = createIndexedDBStorage(x => x, db, "a", {signal:controller.signal});
    const write = pending.set(key, "cancelled");
    controller.abort();
    check(JSON.parse(await write).tag, "Err");
    check(JSON.parse(await pending.remove(key)).tag, "Err");
    db.close();
    db = await openStorageDatabase(name);
    check(JSON.parse(await open("a", true).remove(key)).tag, "Err");
    check(JSON.parse(await open("a").get(key)).values[0].value, value);
    check(JSON.parse(await open("b").get(key)).values[0].tag, "None");
    check(JSON.parse(await open("a").remove(key)).tag, "Ok");
    check(JSON.parse(await open("a").get(key)).values[0].tag, "None");
    db.close();
    check(JSON.parse(await open("a").get(key)).tag, "Err");
  } finally {
    db.close();
    indexedDB.deleteDatabase(name);
  }
}
