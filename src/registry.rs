//! A registry is an explicitly selected directory of immutable version files.
use super::{
    create, library, metadata, parse_manifest, read_file, valid_version, validate_name, Lock,
    Manifest, MANIFEST,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use ubi_lang::MAX_PROJECT_BYTES;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Release {
    pub manifest: Manifest,
    pub sources: BTreeMap<String, String>,
}

fn directory() -> Result<PathBuf, String> {
    let dir = PathBuf::from(
        std::env::var_os("UBI_REGISTRY")
            .ok_or("set UBI_REGISTRY to an existing absolute directory")?,
    );
    if !dir.is_absolute() || !metadata(&dir)?.is_some_and(|m| m.is_dir()) {
        return Err("expected an absolute UBI_REGISTRY directory".into());
    }
    Ok(dir)
}

fn filename(name: &str, version: &str) -> Result<String, String> {
    validate_name(name)?;
    if !name.starts_with('@') || !valid_version(version) {
        return Err("expected @scope/name@major.minor.patch".into());
    }
    Ok(format!("{}@{version}.json", name.replace('/', "+")))
}

pub(super) fn search() -> Result<BTreeSet<(String, String)>, String> {
    let mut results = BTreeSet::new();
    if std::env::var_os("UBI_REGISTRY").is_some() {
        for entry in std::fs::read_dir(directory()?).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let file = entry.file_name();
            let Some(file) = file.to_str() else { continue };
            if let Some((stem, version)) =
                file.strip_suffix(".json").and_then(|s| s.rsplit_once('@'))
            {
                let name = stem.replace('+', "/");
                if filename(&name, version).as_deref() == Ok(file)
                    && entry.file_type().map_err(|e| e.to_string())?.is_file()
                {
                    results.insert((name, version.to_owned()));
                }
            }
        }
    }
    Ok(results)
}

pub(super) fn publish(root: &Path, lock: &Lock) -> Result<String, String> {
    let dir = directory()?;
    let manifest =
        parse_manifest(&read_file(&root.join(MANIFEST))?.ok_or("missing ubi.package.json")?)?;
    let file = filename(&manifest.name, &manifest.version)?;
    let (pkg, compiler) = library(root, &manifest.name, ".", lock, None)?;
    if pkg.manifest.as_ref() != Some(&manifest) {
        return Err("manifest changed during publish".into());
    }
    let mut sources = BTreeMap::new();
    for id in pkg.files.keys() {
        let text = std::str::from_utf8(compiler.source_bytes(id).ok_or("missing source")?)
            .map_err(|e| e.to_string())?;
        sources.insert(id.clone(), text.to_owned());
    }
    let spec = format!("{}@{}", manifest.name, manifest.version);
    let bytes = serde_json::to_vec(&Release { manifest, sources }).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_PROJECT_BYTES {
        return Err("release too large".into());
    }
    create(&dir, Path::new(&file), &bytes)?;
    Ok(spec)
}

pub(super) fn load(name: &str, version: &str) -> Result<Release, String> {
    let path = directory()?.join(filename(name, version)?);
    let bytes = read_file(&path)?.ok_or("missing registry version")?;
    let release: Release = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if release.manifest.name != name || release.manifest.version != version {
        return Err("registry identity mismatch".into());
    }
    Ok(release)
}
