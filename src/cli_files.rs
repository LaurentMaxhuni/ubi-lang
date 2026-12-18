//! JSON adapter for the CLI interpreter's explicit file grants.
#[path = "file_grants.rs"]
mod file_grants;

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub(super) use file_grants::{insert_grant, Grant};

pub(super) fn adapter(
    cwd: &Path,
    grants: BTreeMap<String, Grant>,
) -> Result<impl Fn(&str, &[String]) -> Result<String, ()> + 'static, String> {
    let files = file_grants::Files::new(cwd, grants)?;
    Ok(move |op: &str, args: &[String]| {
        let reply = match (op, args) {
            ("storageGet" | "storageGetAsync", [key]) => match files.read(key) {
                Ok(Some(value)) => ok(json!({"tag":"Some", "value":value})),
                Ok(None) => ok(json!({"tag":"None"})),
                Err(message) => failure(message),
            },
            ("storageSet" | "storageSetAsync", [key, value]) => match files.create(key, value) {
                Ok(()) => ok(Value::Null),
                Err(message) => failure(message),
            },
            ("storageRemove" | "storageRemoveAsync", [_]) => failure("File removal is not granted"),
            _ => return Err(()),
        };
        Ok(reply.to_string())
    })
}

fn ok(value: Value) -> Value {
    json!({"tag":"Ok", "values":[value]})
}

fn failure(message: &str) -> Value {
    json!({"tag":"Err", "values":[{"tag":"Failure", "values":[message]}]})
}
