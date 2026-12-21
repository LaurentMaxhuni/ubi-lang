use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::Path;

const LIMIT: usize = 4 * 1024 * 1024;

pub(super) struct Store(Connection, &'static str);

impl Store {
    pub fn open(path: &Path, scope: &'static str) -> Result<Self, rusqlite::Error> {
        use rusqlite::OpenFlags as Flags;
        let db = Connection::open_with_flags(
            path,
            Flags::SQLITE_OPEN_READ_WRITE | Flags::SQLITE_OPEN_CREATE | Flags::SQLITE_OPEN_NO_MUTEX,
        )?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS ubi_storage (
            scope TEXT NOT NULL, key BLOB NOT NULL, value BLOB NOT NULL,
            PRIMARY KEY(scope, key)) WITHOUT ROWID",
        )?;
        Ok(Self(db, scope))
    }

    pub fn call(&self, op: &str, args: &[String]) -> String {
        match self.run(op, args) {
            Ok(value) => json!({"tag":"Ok","values":[value]}),
            Err(_) => json!({"tag":"Err","values":[{"tag":"Failure","values":["SQLite storage operation failed"]}]}),
        }.to_string()
    }

    fn run(&self, op: &str, args: &[String]) -> rusqlite::Result<Value> {
        if args.iter().any(|s| s.len() > LIMIT) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        match (op.strip_suffix("Async").unwrap_or(op), args) {
            ("storageGet", [key]) => {
                let row = self.0.prepare_cached("SELECT CASE WHEN length(CAST(value AS BLOB)) <= ? THEN CAST(value AS BLOB) END FROM ubi_storage WHERE scope=? AND key=?")?
                    .query_row(params![LIMIT as i64, self.1, key.as_bytes()], |r| r.get::<_,Vec<u8>>(0)).optional()?;
                Ok(match row {
                    Some(bytes) => {
                        json!({"tag":"Some","value":String::from_utf8(bytes).map_err(|e| rusqlite::Error::Utf8Error(e.utf8_error()))?})
                    }
                    None => json!({"tag":"None"}),
                })
            }
            ("storageSet", [key, value]) => {
                self.0.prepare_cached("INSERT INTO ubi_storage(scope,key,value) VALUES (?,?,?) ON CONFLICT(scope,key) DO UPDATE SET value=excluded.value")?
                    .execute(params![self.1,key.as_bytes(),value.as_bytes()])?;
                Ok(Value::Null)
            }
            ("storageRemove", [key]) => {
                self.0
                    .prepare_cached("DELETE FROM ubi_storage WHERE scope=? AND key=?")?
                    .execute(params![self.1, key.as_bytes()])?;
                Ok(Value::Null)
            }
            _ => Err(rusqlite::Error::InvalidQuery),
        }
    }
}
