//! Fetch an exact commit without checking out a worktree or running filters.
use super::{source_dir, validate_path};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, time::SystemTime};
use ubi_lang::MAX_PROJECT_BYTES;

pub(super) fn parse(path: &str) -> Result<(&str, &str), String> {
    let (repo, commit) = path
        .strip_prefix("git+")
        .and_then(|s| s.rsplit_once('#'))
        .ok_or("expected git+REPOSITORY#COMMIT")?;
    if commit.len() != 40 || !commit.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Git requires a full 40-digit commit ID".into());
    }
    if let Some(remote) = repo.strip_prefix("https://") {
        let (host, project) = remote
            .split_once('/')
            .ok_or("missing Git repository path")?;
        if host.is_empty()
            || project.is_empty()
            || !remote
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-._/".contains(&c))
        {
            return Err("expected a credential-free HTTPS Git URL".into());
        }
    } else {
        validate_path(repo)?;
    }
    Ok((repo, commit))
}

pub(super) struct Snapshot(PathBuf);
impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Snapshot {
    fn git(&self) -> Command {
        let mut command = Command::new("git");
        command
            .current_dir(&self.0)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env("GIT_TERMINAL_PROMPT", "0")
            .args([
                "-c",
                "core.hooksPath=disabled-hooks",
                "-c",
                "credential.helper=",
            ])
            .stdin(Stdio::null());
        command
    }

    pub(super) fn fetch(root: &Path, path: &str) -> Result<Self, String> {
        let (repo, commit) = parse(path)?;
        let remote = repo.starts_with("https://");
        let location = if remote {
            PathBuf::from(repo)
        } else {
            let local = source_dir(root, repo)?;
            // Git mistakes Windows verbatim paths for SCP remotes.
            #[cfg(windows)]
            let local = PathBuf::from(
                local
                    .to_str()
                    .ok_or("non-UTF8 Git path")?
                    .trim_start_matches(r"\\?\"),
            );
            local
        };
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let temp = std::env::temp_dir().join(format!("ubi-git-{}-{nonce}", std::process::id()));
        fs::create_dir(&temp).map_err(|e| format!("cannot create Git snapshot: {e}"))?;
        let snapshot = Self(temp);
        let init = snapshot
            .git()
            .args(["init", "--bare", "--template="])
            .output()
            .map_err(|e| format!("cannot run Git: {e}"))?;
        if !init.status.success() {
            return Err("cannot initialize Git snapshot".into());
        }
        let result = snapshot
            .git()
            .env("GIT_ALLOW_PROTOCOL", if remote { "https" } else { "file" })
            .args([
                "fetch",
                "--depth=1",
                "--no-tags",
                "--no-recurse-submodules",
                "--",
            ])
            .arg(location)
            .arg(commit)
            .output()
            .map_err(|e| format!("cannot fetch Git commit: {e}"))?;
        if !result.status.success() {
            return Err("cannot fetch pinned Git commit".into());
        }
        let head = snapshot
            .git()
            .args(["rev-parse", "FETCH_HEAD^{commit}"])
            .output()
            .map_err(|e| e.to_string())?;
        if !head.status.success()
            || !String::from_utf8_lossy(&head.stdout)
                .trim()
                .eq_ignore_ascii_case(commit)
        {
            return Err("Git did not return the requested commit".into());
        }
        Ok(snapshot)
    }

    pub(super) fn read(&self, id: &str) -> Result<Vec<u8>, String> {
        let object = format!("FETCH_HEAD:{id}");
        let size = self
            .git()
            .args(["cat-file", "-s", &object])
            .output()
            .map_err(|e| e.to_string())?;
        if !size.status.success()
            || !String::from_utf8_lossy(&size.stdout)
                .trim()
                .parse::<usize>()
                .is_ok_and(|n| n <= MAX_PROJECT_BYTES)
        {
            return Err(format!("missing or oversized Git file: {id}"));
        }
        let blob = self
            .git()
            .args(["cat-file", "blob", &object])
            .output()
            .map_err(|e| e.to_string())?;
        if !blob.status.success() {
            return Err(format!("invalid Git file: {id}"));
        }
        Ok(blob.stdout)
    }
}
