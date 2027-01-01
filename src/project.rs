use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Deserialize;

const MAX_CONFIG_BYTES: u64 = 64 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Project {
    schema_version: u32,
    name: String,
    entry: String,
    targets: Vec<String>,
}

/// Where Ubi keeps its own tools, records and build cache.
pub fn home() -> PathBuf {
    if let Some(home) = std::env::var_os("UBI_HOME") {
        return home.into();
    }
    let base = |name| PathBuf::from(std::env::var_os(name).unwrap_or_default());
    if cfg!(windows) {
        base("LOCALAPPDATA").join("ubi")
    } else {
        base("HOME").join(".local/share/ubi")
    }
}

pub(crate) fn valid_target(target: &str) -> bool {
    matches!(target, "web" | "mobile" | "desktop" | "cli")
}

fn load(root: &Path) -> Result<Project, String> {
    let path = fs::canonicalize(root.join("ubi.json"))
        .map_err(|error| format!("cannot open ubi.json: {error}"))?;
    if !path.starts_with(root) {
        return Err("ubi.json escapes the canonical project root".to_owned());
    }
    let metadata =
        fs::metadata(&path).map_err(|error| format!("cannot inspect ubi.json: {error}"))?;
    if !metadata.is_file() {
        return Err("ubi.json must be a regular file".to_owned());
    }
    if metadata.len() > MAX_CONFIG_BYTES {
        return Err("ubi.json exceeds the 64 KiB config limit".to_owned());
    }
    let file = File::open(&path).map_err(|error| format!("cannot read ubi.json: {error}"))?;
    let mut bytes = Vec::new();
    file.take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read ubi.json: {error}"))?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err("ubi.json exceeds the 64 KiB config limit".to_owned());
    }
    let project: Project =
        serde_json::from_slice(&bytes).map_err(|error| format!("invalid ubi.json: {error}"))?;
    if project.schema_version != 1 {
        return Err("ubi.json schemaVersion must be 1".to_owned());
    }
    if project.name.trim().is_empty() || project.name.chars().any(char::is_control) {
        return Err("ubi.json name must be nonblank and contain no control characters".to_owned());
    }
    if !crate::cli::valid_source_id(&project.entry) {
        return Err("ubi.json entry must be a canonical root-relative .ubi source ID".to_owned());
    }
    if project.targets.is_empty() {
        return Err("ubi.json targets must contain at least one target".to_owned());
    }
    let mut seen = BTreeSet::new();
    for platform in &project.targets {
        if platform == "server" {
            return Err("ubi.json has no server target. Delete ubi.json and keep the API in main.ubi, or pass the entry file. `ubi package --target server --standalone` packages it".to_owned());
        }
        if !valid_target(platform) {
            return Err(format!(
                "unknown ubi.json target: {platform}; expected web, mobile, desktop, or cli"
            ));
        }
        if !seen.insert(platform) {
            return Err(format!("duplicate ubi.json target: {platform}"));
        }
    }
    Ok(project)
}

/// Whether this root has no `ubi.json`. A broken link still counts as a file.
pub(crate) fn missing(root: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(root.join("ubi.json")) {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(format!("cannot inspect ubi.json: {error}")),
    }
}

pub(crate) fn entry(root: &Path) -> Result<String, String> {
    Ok(load(root)?.entry)
}

/// The configured name, if this root has a project file.
pub(crate) fn name(root: &Path) -> Result<Option<String>, String> {
    match fs::symlink_metadata(root.join("ubi.json")) {
        Ok(_) => Ok(Some(load(root)?.name)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot inspect ubi.json: {error}")),
    }
}

pub(crate) fn development(root: &Path, target: Option<&str>) -> Result<(String, String), String> {
    let project = load(root)?;
    let target = target.unwrap_or_else(|| {
        if project.targets.iter().any(|t| t == "web") {
            "web"
        } else {
            &project.targets[0]
        }
    });
    let declared = match target {
        "android" | "ios" => "mobile",
        other => other,
    };
    // A native UI project can use the embedded browser host without shipping web assets.
    let preview =
        matches!(declared, "web" | "mobile") && project.targets.iter().any(|t| t == "desktop");
    if !preview && !project.targets.iter().any(|t| t == declared) {
        return Err(format!("target `{target}` is not declared in ubi.json"));
    }
    Ok((project.entry, target.to_owned()))
}

pub(crate) fn select(root: &Path, target: Option<&str>) -> Result<(String, String), String> {
    let project = load(root)?;
    let selected = match target {
        Some(target) if project.targets.iter().any(|platform| platform == target) => target,
        Some(target) => return Err(format!("target `{target}` is not declared in ubi.json")),
        None if project.targets.len() == 1 => &project.targets[0],
        None => return Err("multiple targets declared; select one with --target".to_owned()),
    };
    Ok((project.entry, selected.to_owned()))
}
