//! A desktop project kept between packages, so Cargo reuses earlier work.
//!
//! Cargo ties compiled output to a project's path. The project therefore stays
//! in one folder, and a lock keeps two packages from sharing it at once.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

pub(crate) struct Cache {
    root: PathBuf,
    // Released when the cache drops, after the caller copies the executable.
    _lock: File,
}

impl Cache {
    /// Waits for any other package that is using the same cache.
    pub fn open(root: &Path) -> Result<Self, String> {
        let fail = |e: std::io::Error| {
            format!(
                "cannot use the desktop build cache in {}: {e}. Set UBI_HOME to a writable folder",
                root.display()
            )
        };
        if !root.is_absolute() {
            return Err(format!(
                "the desktop build cache needs an absolute folder, not `{}`. Set UBI_HOME",
                root.display()
            ));
        }
        fs::create_dir_all(root).map_err(fail)?;
        let lock = File::create(root.join("lock")).map_err(fail)?;
        lock.lock().map_err(fail)?;
        Ok(Self {
            root: root.into(),
            _lock: lock,
        })
    }

    pub fn project(&self) -> PathBuf {
        self.root.join("project")
    }

    pub fn target(&self) -> PathBuf {
        self.root.join("target")
    }

    /// Fast and optimized builds discard each other's work, so each gets a folder.
    pub fn incremental(&self, fast: bool) -> PathBuf {
        self.root.join(if fast {
            "incremental-fast"
        } else {
            "incremental"
        })
    }

    /// Links the app's manifest in, which saves editing the finished executable. The
    /// path stays the same, so an unchanged app is not linked again.
    pub fn manifest_flag(&self) -> Result<Option<String>, String> {
        use crate::app_manifest::{resources, APP};
        if !cfg!(all(windows, target_env = "msvc")) {
            return Ok(None);
        }
        let path = self.root.join("manifest.res");
        let bytes = resources(APP);
        if fs::read(&path).map_or(true, |old| old != bytes) {
            crate::cli::replace_artifact(&path, &bytes)?;
        }
        Ok(Some(format!("-Clink-arg={}", path.display())))
    }

    /// Writes only what changed. Cargo rebuilds files with newer timestamps.
    pub fn sync(&self, files: BTreeMap<String, String>) -> Result<(), String> {
        let project = self.project();
        let changed = files
            .into_iter()
            .filter(|(name, text)| {
                fs::read(project.join(name)).map_or(true, |old| old != text.as_bytes())
            })
            .collect();
        crate::cli::write_artifacts(&project, &changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(app: &str) -> BTreeMap<String, String> {
        BTreeMap::from([
            ("Cargo.toml".into(), "manifest".into()),
            ("src/ubi.rs".into(), app.into()),
        ])
    }

    #[test]
    fn an_edit_rewrites_only_the_changed_file_in_the_same_project() {
        let root = std::env::temp_dir().join(format!("ubi-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let manifest = root.join("project/Cargo.toml");
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);

        let cache = Cache::open(&root).unwrap();
        cache.sync(files("one")).unwrap();
        for path in [&manifest, &root.join("project/src/ubi.rs")] {
            let file = File::options().write(true).open(path).unwrap();
            file.set_modified(old).unwrap();
        }
        // A second package must wait until the first has its executable.
        let other = File::open(root.join("lock")).unwrap();
        assert!(other.try_lock().is_err());
        drop(cache);
        assert!(other.try_lock().is_ok());
        drop(other);

        let cache = Cache::open(&root).unwrap();
        cache.sync(files("two")).unwrap();
        let app = cache.project().join("src/ubi.rs");
        assert_eq!(fs::read_to_string(&app).unwrap(), "two");
        assert!(app.metadata().unwrap().modified().unwrap() > old);
        assert_eq!(manifest.metadata().unwrap().modified().unwrap(), old);
        drop(cache);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_relative_cache_folder_is_rejected() {
        assert!(Cache::open(Path::new("ubi/cache")).is_err());
    }
}
