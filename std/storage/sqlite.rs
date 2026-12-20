//! Include alongside the generated `mod api`. Requires rusqlite 0.41.
use super::api::{Host, HostError};
use rusqlite::{Connection, OptionalExtension};
use std::{future::ready, rc::Rc};

pub fn sqlite_storage(db: Connection, scope: &str, read_only: bool) -> rusqlite::Result<Host> {
    if !(1..=128).contains(&scope.len())
        || !scope
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    {
        return Err(rusqlite::Error::InvalidParameterName("scope".into()));
    }
    if !read_only {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS ubi_storage (
            scope TEXT NOT NULL, key BLOB NOT NULL, value BLOB NOT NULL,
            PRIMARY KEY (scope, key)) WITHOUT ROWID",
        )?;
    }
    let scope = scope.to_owned();
    Ok(Rc::new(move |op, args| {
        let failure = || HostError::Failure("SQLite storage operation failed".into());
        let run = || {
            if args.iter().any(|arg| arg.len() > 4 * 1024 * 1024) {
                return Err(failure());
            }
            match (op, args.as_slice()) {
                ("storageGet" | "storageGetAsync", [key]) => db
                    .query_row(
                        "SELECT CASE WHEN length(CAST(value AS BLOB)) <= 4194304
                     THEN CAST(value AS TEXT) END FROM ubi_storage WHERE scope=? AND key=?",
                        (&scope, key.as_bytes()),
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(|_| failure()),
                ("storageSet" | "storageSetAsync", [key, value]) if !read_only => db
                    .execute(
                        "INSERT INTO ubi_storage(scope,key,value) VALUES(?,?,?)
                     ON CONFLICT(scope,key) DO UPDATE SET value=excluded.value",
                        (&scope, key.as_bytes(), value.as_bytes()),
                    )
                    .map(|_| None)
                    .map_err(|_| failure()),
                ("storageRemove" | "storageRemoveAsync", [key]) if !read_only => db
                    .execute(
                        "DELETE FROM ubi_storage WHERE scope=? AND key=?",
                        (&scope, key.as_bytes()),
                    )
                    .map(|_| None)
                    .map_err(|_| failure()),
                _ => Err(failure()),
            }
        };
        Box::pin(ready(run()))
    }))
}
