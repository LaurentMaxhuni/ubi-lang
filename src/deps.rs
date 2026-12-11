use crate::cli::{load_compiler, load_source, replace_artifact, valid_source_id, SourceBudget};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use ubi_lang::{Compiler, Severity, MAX_MODULES, MAX_PROJECT_BYTES};

const ENTRY: &str = "lib.ubi";

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Lock {
    dependencies: BTreeMap<String, Package>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Package {
    path: String,
    files: BTreeMap<String, String>,
}

pub(crate) fn run(
    root: &Path,
    command: &str,
    args: &[String],
    stdout: &mut impl Write,
) -> Result<u8, String> {
    let lock_path = root.join("ubi.lock.json");
    let mut lock: Lock = match read_file(&lock_path)? {
        Some(bytes) => {
            serde_json::from_slice(&bytes).map_err(|e| format!("invalid ubi.lock.json: {e}"))?
        }
        None => Lock::default(),
    };
    let mut names = BTreeSet::new();
    for (name, package) in &lock.dependencies {
        validate_name(name)?;
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(format!("duplicate package name: {name}"));
        }
        validate_path(&package.path)?;
        validate_files(&package.files)?;
    }
    match (command, args) {
        ("list", []) => {
            for (name, package) in lock.dependencies {
                writeln!(stdout, "{name} {}", package.path).map_err(|e| e.to_string())?;
            }
            return Ok(0);
        }
        ("install", []) => {
            for (name, package) in lock.dependencies {
                let dir = source_dir(root, &package.path)?;
                let compiler = restore(&dir, &package.files)?;
                install(root, &name, &compiler)?;
            }
            return Ok(0);
        }
        ("add", [name, path]) => {
            validate_name(name)?;
            if names.contains(&name.to_ascii_lowercase()) {
                return Err(format!("package already tracked: {name}"));
            }
            validate_path(path)?;
            let dir = source_dir(root, path)?;
            let compiler = load_compiler(&dir, ENTRY)?;
            let files = revisions(&compiler);
            validate_files(&files)?;
            for id in files.keys() {
                inspect_components(&dir, Path::new(id))?;
            }
            check(&compiler)?;
            install(root, name, &compiler)?;
            lock.dependencies.insert(
                name.clone(),
                Package {
                    path: path.clone(),
                    files,
                },
            );
        }
        ("remove", [name]) => {
            if lock.dependencies.remove(name).is_none() {
                return Err(format!("package not tracked: {name}"));
            }
        }
        _ => return Err(format!("invalid arguments for ubi {command}")),
    }
    let mut bytes = serde_json::to_vec_pretty(&lock).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    if bytes.len() > MAX_PROJECT_BYTES {
        return Err("ubi.lock.json exceeds size limit".into());
    }
    replace_artifact(&lock_path, &bytes)?;
    Ok(0)
}

fn revisions(compiler: &Compiler) -> BTreeMap<String, String> {
    compiler
        .source_revisions()
        .into_iter()
        .map(|s| (s.id, s.revision))
        .collect()
}

fn check(compiler: &Compiler) -> Result<(), String> {
    if let Some(error) = compiler
        .check()
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error)
    {
        return Err(format!("invalid library: {} {}", error.code, error.message));
    }
    Ok(())
}

// Follow only reachable, pinned imports. Verify each batch before trusting
// its import declarations, even if the lock contains unrelated entries.
fn restore(dir: &Path, files: &BTreeMap<String, String>) -> Result<Compiler, String> {
    let mut compiler = Compiler::new();
    let mut budget = SourceBudget::default();
    let mut pending = BTreeSet::from([ENTRY.to_owned()]);
    while !pending.is_empty() {
        for id in pending {
            if !files.contains_key(&id) {
                return Err(format!("unpinned library source: {id}"));
            }
            inspect_components(dir, Path::new(&id))?;
            let bytes = load_source(dir, &id, true, &mut budget)?
                .ok_or_else(|| format!("missing library source: {id}"))?;
            compiler
                .add_source(id, bytes)
                .map_err(|e| format!("invalid library source: {e:?}"))?;
        }
        if compiler
            .source_revisions()
            .iter()
            .any(|s| files.get(&s.id) != Some(&s.revision))
        {
            return Err("library source changed since add".into());
        }
        pending = compiler
            .check()
            .imports
            .into_iter()
            .filter_map(|i| i.target_id)
            .filter(|id| !compiler.contains_source(id))
            .collect();
    }
    if revisions(&compiler) != *files {
        return Err("library graph differs from ubi.lock.json".into());
    }
    check(&compiler)?;
    Ok(compiler)
}

fn install(root: &Path, name: &str, compiler: &Compiler) -> Result<(), String> {
    let base = Path::new("ubi_modules").join(name);
    let mut missing = Vec::new();
    for source in compiler.source_revisions() {
        let bytes = compiler
            .source_bytes(&source.id)
            .ok_or("missing source snapshot")?;
        let relative = base.join(&source.id);
        let path = inspect_components(root, &relative)?;
        match read_file(&path)? {
            Some(existing) if existing != bytes => {
                return Err(format!("conflicting file: {}", path.display()))
            }
            Some(_) => (),
            None => missing.push((relative, bytes)),
        }
    }
    for (relative, bytes) in missing {
        let path = inspect_components(root, &relative)?;
        let parent = path.parent().ok_or("missing package directory")?;
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        inspect_components(root, &relative)?;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
        file.write_all(bytes)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    }
    Ok(())
}

fn metadata(path: &Path) -> Result<Option<fs::Metadata>, String> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot inspect {}: {e}", path.display())),
    };
    #[cfg(windows)]
    let linked = std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0;
    #[cfg(not(windows))]
    let linked = meta.is_symlink();
    if linked {
        return Err(format!("refusing linked path: {}", path.display()));
    }
    Ok(Some(meta))
}

fn read_file(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let Some(meta) = metadata(path)? else {
        return Ok(None);
    };
    if !meta.is_file() || meta.len() > MAX_PROJECT_BYTES as u64 {
        return Err(format!(
            "expected a bounded regular file: {}",
            path.display()
        ));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(MAX_PROJECT_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if bytes.len() > MAX_PROJECT_BYTES {
        return Err(format!("file too large: {}", path.display()));
    }
    Ok(Some(bytes))
}

fn inspect_components(root: &Path, path: &Path) -> Result<PathBuf, String> {
    let mut current = if path.is_absolute() {
        PathBuf::new()
    } else {
        root.to_owned()
    };
    for part in path.components() {
        match part {
            Component::CurDir => continue,
            Component::ParentDir => {
                current.pop();
            }
            Component::Normal(segment) => {
                current.push(segment);
                metadata(&current)?;
            }
            _ => current.push(part),
        }
    }
    Ok(current)
}

fn source_dir(root: &Path, path: &str) -> Result<PathBuf, String> {
    let dir = inspect_components(root, Path::new(path))?;
    let dir = fs::canonicalize(dir).map_err(|e| format!("cannot resolve library {path}: {e}"))?;
    metadata(&dir.join(ENTRY))?;
    Ok(dir)
}

fn validate_path(path: &str) -> Result<(), String> {
    if path.is_empty()
        || path.starts_with("//")
        || path.starts_with(r"\\")
        || path.chars().any(char::is_control)
    {
        return Err(format!("invalid library directory: {path}"));
    }
    for part in Path::new(path).components() {
        match part {
            Component::Normal(segment) if !portable(segment.to_str().unwrap_or_default()) => {
                return Err(format!("invalid library directory: {path}"))
            }
            Component::Prefix(prefix)
                if !matches!(prefix.kind(), std::path::Prefix::Disk(_))
                    || !Path::new(path).is_absolute() =>
            {
                return Err(format!("invalid library drive: {path}"))
            }
            Component::RootDir if !Path::new(path).is_absolute() => {
                return Err(format!("invalid library root: {path}"))
            }
            _ => (),
        }
    }
    Ok(())
}

fn validate_name(name: &str) -> Result<(), String> {
    if !portable(name)
        || name.starts_with('-')
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
        return Err(format!("invalid package name: {name}"));
    }
    Ok(())
}

fn portable(part: &str) -> bool {
    if part.is_empty()
        || part.ends_with([' ', '.'])
        || part.contains(['<', '>', ':', '"', '|', '?', '*', '\\'])
    {
        return false;
    }
    let stem = part
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
    ) && !stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|n| "0123456789¹²³".contains(n) && n.chars().count() == 1)
}

fn validate_files(files: &BTreeMap<String, String>) -> Result<(), String> {
    if !files.contains_key(ENTRY) || files.len() > MAX_MODULES {
        return Err("invalid library source graph".into());
    }
    let mut paths = BTreeSet::new();
    for (id, revision) in files {
        if !valid_source_id(id)
            || !id.split('/').all(portable)
            || !paths.insert(id.to_lowercase())
            || !revision
                .strip_prefix("sha256:")
                .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(format!("invalid library pin: {id}"));
        }
    }
    for id in &paths {
        for (slash, _) in id.match_indices('/') {
            if paths.contains(&id[..slash]) {
                return Err(format!("file used as a directory: {id}"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_names_exclude_traversal_devices_and_streams() {
        for name in [
            "", "..", "/tmp", "a/b", r"a\b", "CON", "nul", "COM1", "Lpt9", "a:b", "a.", "a ",
        ] {
            assert!(validate_name(name).is_err(), "{name}");
        }
        assert!(validate_name("math_utils-2").is_ok());
    }

    #[test]
    fn reject_edited_pins_before_accessing_paths() {
        let revision = format!("sha256:{}", "0".repeat(64));
        for id in [
            "../lib.ubi",
            "LIB.ubi",
            "aux.ubi",
            "x /file.ubi",
            "x:foo.ubi",
            "lib.ubi/file.ubi",
        ] {
            let files = BTreeMap::from([
                (ENTRY.into(), revision.clone()),
                (id.into(), revision.clone()),
            ]);
            assert!(validate_files(&files).is_err(), "{id}");
        }
    }
}
