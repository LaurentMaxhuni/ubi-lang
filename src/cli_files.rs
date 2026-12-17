//! Explicit, invocation-local file authority for the Node-free CLI.
//! A program sees opaque keys, not the paths configured by the caller.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::{self, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const MAX_GRANTS: usize = 64;
const MAX_FILE_BYTES: usize = 1024 * 1024;

#[derive(Debug)]
pub(super) struct Grant {
    path: PathBuf,
    create: bool,
}

pub(super) fn insert_grant(
    grants: &mut BTreeMap<String, Grant>,
    key: &str,
    path: &str,
    create: bool,
) -> Result<(), String> {
    if key.is_empty()
        || key.len() > 64
        || !key
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_' | b'.'))
    {
        return Err(
            "file grant keys must be 1–64 letters, digits, dots, hyphens or underscores".into(),
        );
    }
    if grants.contains_key(key) {
        return Err(format!("duplicate file grant key: {key}"));
    }
    if grants.len() >= MAX_GRANTS {
        return Err(format!("at most {MAX_GRANTS} file grants are allowed"));
    }
    if path.is_empty() {
        return Err("file grant path must not be empty".into());
    }
    grants.insert(
        key.to_owned(),
        Grant {
            path: path.into(),
            create,
        },
    );
    Ok(())
}

pub(super) fn adapter(
    cwd: &Path,
    mut grants: BTreeMap<String, Grant>,
) -> Result<impl Fn(&str, &[String]) -> Result<String, ()> + 'static, String> {
    for (key, grant) in &mut grants {
        let absolute = cwd.join(&grant.path);
        let name = absolute
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.contains(':') && !s.chars().any(char::is_control))
            .ok_or_else(|| format!("file grant {key} must name a regular file"))?;
        let parent = fs::canonicalize(absolute.parent().unwrap())
            .map_err(|error| format!("cannot resolve directory for file grant {key}: {error}"))?;
        if !parent.is_dir() {
            return Err(format!(
                "file grant {key} must have a directory as its parent"
            ));
        }
        grant.path = parent.join(name);
    }

    Ok(move |op: &str, args: &[String]| {
        let reply = match (op, args) {
            ("storageGet" | "storageGetAsync", [key]) => match grants.get(key) {
                Some(grant) => match read_text(&grant.path) {
                    Ok(Some(value)) => ok(json!({"tag":"Some", "value":value})),
                    Ok(None) => ok(json!({"tag":"None"})),
                    Err(_) => failure("Unable to read granted UTF-8 file"),
                },
                None => failure("File key was not granted"),
            },
            ("storageSet" | "storageSetAsync", [key, value]) => match grants.get(key) {
                Some(grant) if grant.create => match create_text(&grant.path, value) {
                    Ok(()) => ok(Value::Null),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                        failure("Output already exists; refusing to overwrite")
                    }
                    Err(_) => failure("Unable to create granted UTF-8 file"),
                },
                _ => failure("File key has no create grant"),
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

fn regular(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Reject reparse points as well as directories.
        if metadata.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    metadata.file_type().is_file()
}

fn read_text(path: &Path) -> io::Result<Option<String>> {
    let before = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if !regular(&before) || before.len() > MAX_FILE_BYTES as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "expected a bounded regular file",
        ));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT, so final-path symlinks are not followed.
        options.custom_flags(0x0020_0000);
    }
    let file = options.open(path)?;
    let current = file.metadata()?;
    if !regular(&current) || current.len() > MAX_FILE_BYTES as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "expected a bounded regular file",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (before.dev(), before.ino()) != (current.dev(), current.ino()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "granted file changed during open",
            ));
        }
    }
    let mut text = String::new();
    file.take((MAX_FILE_BYTES + 1) as u64)
        .read_to_string(&mut text)?;
    if text.len() > MAX_FILE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file exceeds size limit",
        ));
    }
    Ok(Some(text))
}

fn create_text(path: &Path, value: &str) -> io::Result<()> {
    if value.len() > MAX_FILE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "file exceeds size limit",
        ));
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(value.as_bytes())?;
    file.sync_all()
}
