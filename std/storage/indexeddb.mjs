// Host owns the connection. Only resolve writes after transaction commit.
export function openStorageDatabase(name) {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(name, 1);
    request.onupgradeneeded = () => request.result.createObjectStore("ubi_storage");
    request.onerror = () => reject(request.error);
    request.onsuccess = () => {
      const db = request.result;
      try {
        const store = db.transaction("ubi_storage").objectStore("ubi_storage");
        if (store.keyPath !== null || store.autoIncrement)
          throw new TypeError("Incompatible Ubi storage schema");
      } catch (error) {
        db.close();
        reject(error);
        return;
      }
      db.onversionchange = () => db.close();
      resolve(db);
    };
  });
}

const failed = JSON.stringify({tag:"Err", values:[
  {tag:"Failure", values:["IndexedDB storage operation failed"]}
]});
const encoder = new TextEncoder();
const valid = text => typeof text === "string" && text.length <= 4194304 &&
  text.isWellFormed() && encoder.encode(text).length <= 4194304;

export function createIndexedDBStorage(factory, db, scope, {readOnly = false, signal} = {}) {
  if (typeof scope !== "string" || !/^[A-Za-z0-9_.-]{1,128}$/.test(scope) ||
      typeof readOnly !== "boolean") throw new TypeError("Invalid IndexedDB storage scope");

  function run(op, key, text) {
    const read = op === "get";
    if (signal?.aborted || !valid(key) || (!read && readOnly) || (op === "put" && !valid(text)))
      return failed;
    return new Promise(resolve => {
      const tx = db.transaction("ubi_storage", read ? "readonly" : "readwrite");
      const store = tx.objectStore("ubi_storage");
      const id = [scope, key];
      const request = op === "put" ? store.put(text, id) : store[op](id);
      const cancel = () => {
        try { tx.abort(); }
        catch (error) {
          if (error.name !== "InvalidStateError") throw error;
        }
      };
      signal?.addEventListener("abort", cancel, {once:true});
      tx.onabort = () => {
        signal?.removeEventListener("abort", cancel);
        resolve(failed);
      };
      tx.oncomplete = () => {
        signal?.removeEventListener("abort", cancel);
        const value = request.result;
        if (read && value !== undefined && !valid(value)) return resolve(failed);
        const option = value === undefined ? {tag:"None"} : {tag:"Some", value};
        resolve(JSON.stringify({tag:"Ok", values:[read ? option : null]}));
      };
    }).catch(() => failed);
  }
  return factory({
    get: async key => run("get", key),
    set: async (key, text) => run("put", key, text),
    remove: async key => run("delete", key)
  }, {signal});
}
