// The host owns the DatabaseSync connection and chooses a namespace.
// DatabaseSync runs on the caller's thread for both capability types.
const limit = 4 * 1024 * 1024;
const ok = value => JSON.stringify({tag: "Ok", values: [value]});
const failed = JSON.stringify({tag: "Err", values: [
  {tag: "Failure", values: ["SQLite storage operation failed"]}
]});
const decoder = new TextDecoder("utf-8", {fatal: true, ignoreBOM: true});

export function createAsyncSqliteStorage(factory, db, namespace, {readOnly = false, signal} = {}) {
  const adapter = createSqliteStorage(x => x, db, namespace, {readOnly});
  return factory({
    get: async key => adapter.get(key),
    set: async (key, value) => adapter.set(key, value),
    remove: async key => adapter.remove(key)
  }, {signal});
}

export function createSqliteStorage(factory, db, namespace, {readOnly = false} = {}) {
  if (typeof namespace !== "string" || !/^[A-Za-z0-9_.-]{1,128}$/.test(namespace) ||
      typeof readOnly !== "boolean") throw new TypeError("Invalid SQLite storage scope");
  if (!readOnly) db.exec(`CREATE TABLE IF NOT EXISTS ubi_storage (
    scope TEXT NOT NULL, key BLOB NOT NULL, value BLOB NOT NULL,
    PRIMARY KEY (scope, key)
  ) WITHOUT ROWID`);
  const get = db.prepare(`SELECT CASE WHEN length(CAST(value AS BLOB)) <= ?
    THEN CAST(value AS BLOB) END AS data FROM ubi_storage WHERE scope=? AND key=?`);
  const set = !readOnly && db.prepare(`INSERT INTO ubi_storage(scope,key,value) VALUES(?,?,?)
    ON CONFLICT(scope,key) DO UPDATE SET value=excluded.value`);
  const remove = !readOnly && db.prepare("DELETE FROM ubi_storage WHERE scope=? AND key=?");

  function bytes(value) {
    if (typeof value !== "string" || !value.isWellFormed() || Buffer.byteLength(value) > limit)
      throw new TypeError("Invalid storage text");
    return Buffer.from(value);
  }
  return factory({
    get(key) {
      try {
        const row = get.get(limit, namespace, bytes(key));
        if (!row) return ok({tag: "None"});
        if (row.data === null) return failed;
        return ok({tag: "Some", value: decoder.decode(row.data)});
      } catch { return failed; }
    },
    set(key, text) {
      if (readOnly) return failed;
      try {
        set.run(namespace, bytes(key), bytes(text));
        return ok(null);
      } catch { return failed; }
    },
    remove(key) {
      if (readOnly) return failed;
      try {
        remove.run(namespace, bytes(key));
        return ok(null);
      } catch { return failed; }
    }
  });
}
