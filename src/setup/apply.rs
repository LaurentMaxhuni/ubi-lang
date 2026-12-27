//! Puts Ubi in place, remembers what was done, and undoes only that.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::detect::{exe, home};
use super::fetch;
use super::menu::Progress;
use super::plan::Action;
use super::screen::Stage;
use super::tools;

const FEED: &str = "https://github.com/LaurentMaxhuni/ubi-lang/releases.atom";
pub const DOWNLOADS: &str = "https://github.com/LaurentMaxhuni/ubi-lang/releases/download";

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct State {
    pub version: String,
    pub dir: PathBuf,
    pub path_added: bool,
    /// The shell profile holding the PATH block, outside Windows.
    pub profile: Option<PathBuf>,
    pub tools: Vec<String>,
}

impl State {
    fn file() -> PathBuf {
        home().join("setup.json")
    }

    pub fn load() -> Option<Self> {
        serde_json::from_slice(&fs::read(Self::file()).ok()?).ok()
    }

    fn save(&self) -> Result<(), String> {
        let failed =
            |error: std::io::Error| format!("cannot save {}: {error}", Self::file().display());
        fs::create_dir_all(home()).map_err(failed)?;
        let text = serde_json::to_string_pretty(self).map_err(|error| error.to_string())?;
        fs::write(Self::file(), text).map_err(failed)
    }

    /// What uninstalling removes, for the user to read.
    pub fn items(&self) -> Vec<String> {
        let mut items = vec![self.dir.join(exe("ubi")).display().to_string()];
        if self.path_added {
            let profile = self.profile.as_ref();
            items.push(profile.map_or("the PATH entry".into(), |profile| {
                format!("the PATH lines in {}", profile.display())
            }));
        }
        for tool in &self.tools {
            items.push(match tool.as_str() {
                "vscode" => "the VS Code extension".into(),
                tool => home().join("tools").join(tool).display().to_string(),
            });
        }
        items
    }
}

pub fn default_dir() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Programs\\ubi")
    } else {
        PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/bin")
    }
}

/// Runs the actions, saving what was done after each one.
pub fn run(actions: &[Action], dir: &Path, stage: &Stage) {
    let mut state = State::load().unwrap_or_default();
    sequence(
        actions,
        &mut |index, action| {
            if super::stopped() {
                return Err("stopped".to_owned());
            }
            stage.report(Progress::Started(index));
            perform(action, index, dir, &mut state, stage).and_then(|()| state.save())
        },
        &mut |index, result| stage.report(Progress::Finished(index, result)),
    );
}

/// A failed extra does not stop the others, unless they are built on it.
fn sequence(
    actions: &[Action],
    perform: &mut dyn FnMut(usize, &Action) -> Result<(), String>,
    finished: &mut dyn FnMut(usize, Result<(), String>),
) {
    let (mut ubi, mut jdk) = (true, true);
    for (index, action) in actions.iter().enumerate() {
        let result = if !ubi {
            Err("skipped, because Ubi was not installed".to_owned())
        } else if !jdk && *action == Action::AndroidSdk {
            Err("skipped, because it needs the JDK".to_owned())
        } else {
            perform(index, action)
        };
        if result.is_err() {
            match action {
                Action::InstallUbi | Action::UpdateUbi => ubi = false,
                Action::Jdk => jdk = false,
                _ => {}
            }
        }
        finished(index, result);
    }
}

fn perform(
    action: &Action,
    index: usize,
    dir: &Path,
    state: &mut State,
    stage: &Stage,
) -> Result<(), String> {
    match action {
        Action::InstallUbi => {
            install_ubi(dir)?;
            state.version = env!("CARGO_PKG_VERSION").to_owned();
            state.dir = dir.to_owned();
        }
        Action::UpdateUbi => {
            let progress = |done, total| stage.report(Progress::Bytes(index, done, total));
            state.version = update(dir, &progress)?;
            state.dir = dir.to_owned();
        }
        Action::AddPath => add_path(dir, state)?,
        action => {
            if let Some(tool) = tools::install(action, index, stage)? {
                if !state.tools.iter().any(|known| known == tool) {
                    state.tools.push(tool.to_owned());
                }
            }
        }
    }
    Ok(())
}

/// Copies this program into `dir`.
pub fn install_ubi(dir: &Path) -> Result<(), String> {
    let source = env::current_exe().map_err(|error| error.to_string())?;
    replace_binary(&source, dir)
}

fn old_copies(dir: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(".ubi-old-"))
        .map(|entry| entry.path())
}

fn replace_binary(source: &Path, dir: &Path) -> Result<(), String> {
    let target = dir.join(exe("ubi"));
    let failed = |error: std::io::Error| format!("cannot write {}: {error}", target.display());
    fs::create_dir_all(dir).map_err(failed)?;
    for old in old_copies(dir) {
        // Still running if this fails. The next run tries again.
        let _ = fs::remove_file(old);
    }
    if let (Ok(a), Ok(b)) = (fs::canonicalize(source), fs::canonicalize(&target)) {
        if a == b {
            return Ok(());
        }
    }
    let id = std::process::id();
    let new = dir.join(exe(&format!(".ubi-new-{id}")));
    if let Err(error) = fs::copy(source, &new) {
        let _ = fs::remove_file(&new);
        return Err(failed(error));
    }
    // Windows cannot overwrite a running program but can rename it.
    let old = dir.join(exe(&format!(".ubi-old-{id}")));
    let moved = cfg!(windows) && target.exists();
    let result = if moved {
        fs::rename(&target, &old)
    } else {
        Ok(())
    }
    .and_then(|()| fs::rename(&new, &target));
    if let Err(error) = result {
        if moved && !target.exists() {
            let _ = fs::rename(&old, &target);
        }
        let _ = fs::remove_file(&new);
        return Err(failed(error));
    }
    if moved {
        let _ = fs::remove_file(&old);
    }
    Ok(())
}

fn newest_tag(feed: &str) -> Option<String> {
    feed.split("<link ")
        .filter(|link| link.contains("rel=\"alternate\""))
        .filter_map(|link| link.split("/releases/tag/").nth(1)?.split('"').next())
        .find(|tag| tag.starts_with('v') && tag[1..].starts_with(|c: char| c.is_ascii_digit()))
        .map(str::to_owned)
}

fn is_newer(tag: &str, than: &str) -> bool {
    fn parts(version: &str) -> (Vec<u64>, bool, Vec<Result<u64, String>>) {
        let version = version.trim_start_matches('v');
        let (numbers, pre) = version.split_once('-').unwrap_or((version, ""));
        let pre: Vec<_> = pre
            .split('.')
            .filter(|part| !part.is_empty())
            .map(|part| part.parse().map_err(|_| part.to_owned()))
            .collect();
        let numbers = numbers.split('.').map(|n| n.parse().unwrap_or(0));
        // A finished release comes after its previews.
        (numbers.collect(), pre.is_empty(), pre)
    }
    parts(tag) > parts(than)
}

fn target_name() -> &'static str {
    match (env::consts::OS, env::consts::ARCH) {
        ("windows", _) => "windows-x64.zip",
        ("macos", "aarch64") => "macos-arm64.tar.gz",
        ("macos", _) => "macos-x64.tar.gz",
        _ => "linux-x64.tar.gz",
    }
}

/// Downloads a release file that has a `.sha256` beside it.
pub fn release_file(
    tag: &str,
    name: &str,
    to: &Path,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<(), String> {
    let url = format!("{DOWNLOADS}/{tag}/{name}");
    let sums = fetch::text(&format!("{url}.sha256"))?;
    let sum = sums.split_whitespace().next().unwrap_or_default();
    fetch::download(&url, sum, to, progress)
}

pub fn downloads() -> PathBuf {
    home().join("downloads")
}

/// Installs the newest release and returns the version now in place.
pub fn update(dir: &Path, progress: &dyn Fn(u64, Option<u64>)) -> Result<String, String> {
    let feed = fetch::text(FEED)?;
    let tag = newest_tag(&feed).ok_or("no release found")?;
    let current = env!("CARGO_PKG_VERSION");
    if !is_newer(&tag, current) {
        return Ok(current.to_owned());
    }
    let name = format!("ubi-{tag}-{}", target_name());
    let archive = downloads().join(&name);
    let unpacked = downloads().join("ubi");
    let result = release_file(&tag, &name, &archive, progress)
        .and_then(|()| fetch::extract(&archive, &unpacked))
        .and_then(|()| {
            let binary = unpacked.join(exe("ubi"));
            let runs = Command::new(&binary).arg("--version").output();
            if !runs.is_ok_and(|output| output.status.success()) {
                return Err(format!("Ubi {tag} does not run on this system"));
            }
            replace_binary(&binary, dir)
        });
    let _ = fs::remove_dir_all(downloads());
    result.map(|()| tag.trim_start_matches('v').to_owned())
}

/// Removes what `state` records. Returns what could not be removed.
pub fn uninstall(state: &State) -> Vec<String> {
    let mut problems = Vec::new();
    let mut check = |result: Result<(), String>| problems.extend(result.err());
    let remove = |path: &Path| match fs::remove_dir_all(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("cannot remove {}: {error}", path.display()))
        }
        _ => Ok(()),
    };
    for tool in &state.tools {
        check(match tool.as_str() {
            "jdk" | "gradle" => remove(&home().join("tools").join(tool)),
            "vscode" => tools::remove_extension(),
            _ => Ok(()),
        });
    }
    check(remove(&downloads()));
    for file in ["setup.log", "android-sdk-license.txt"] {
        let _ = fs::remove_file(home().join(file));
    }
    if state.path_added {
        check(match &state.profile {
            Some(profile) => remove_block(profile),
            None => remove_user_path(&state.dir),
        });
    }
    check(remove_binary(&state.dir));
    if problems.is_empty() {
        let _ = fs::remove_file(State::file());
        // These only succeed when nothing else is inside.
        let _ = fs::remove_dir(home().join("tools"));
        let _ = fs::remove_dir(home());
    }
    problems
}

fn remove_binary(dir: &Path) -> Result<(), String> {
    let target = dir.join(exe("ubi"));
    let mut left: Vec<_> = old_copies(dir)
        .filter(|old| fs::remove_file(old).is_err())
        .collect();
    if target.exists() && fs::remove_file(&target).is_err() {
        // This is the running program. Move it aside and delete it after exit.
        let old = dir.join(exe(&format!(".ubi-old-{}", std::process::id())));
        fs::rename(&target, &old)
            .map_err(|error| format!("cannot remove {}: {error}", target.display()))?;
        left.push(old);
    }
    #[cfg(windows)]
    for old in left {
        remove_after_exit(&old, dir);
    }
    #[cfg(windows)]
    let _ = fs::remove_dir(dir);
    Ok(())
}

#[cfg(windows)]
fn remove_after_exit(file: &Path, dir: &Path) {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // `rd` leaves a folder alone unless it is empty.
    let _ = Command::new("cmd")
        .raw_arg(r#"/d /c ping -n 3 127.0.0.1 >nul & del /f /q "%UBI_OLD%" & rd "%UBI_DIR%""#)
        .env("UBI_OLD", file)
        .env("UBI_DIR", dir)
        .current_dir(env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

/// The line that puts `dir` on PATH in sh-like shells.
pub fn export_line(dir: &Path) -> String {
    let dir = dir.display().to_string().replace('\'', r"'\''");
    format!("export PATH='{dir}':\"$PATH\"")
}

fn add_path(dir: &Path, state: &mut State) -> Result<(), String> {
    if cfg!(windows) {
        // An entry that was already there is not ours to remove later.
        state.path_added |= add_user_path(dir)?;
        return Ok(());
    }
    let shell = env::var("SHELL").unwrap_or_default();
    let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
    let profile = profile_for(&shell, &home, cfg!(target_os = "macos"))
        .ok_or_else(|| format!("add this line to your shell profile: {}", export_line(dir)))?;
    add_block(&profile, dir)?;
    state.path_added = true;
    state.profile = Some(profile);
    Ok(())
}

fn profile_for(shell: &str, home: &Path, macos: bool) -> Option<PathBuf> {
    let login = |name: &str| home.join(name);
    Some(match shell.rsplit('/').next()? {
        "zsh" => login(".zshrc"),
        // macOS terminals start login shells. A new .bash_profile would stop
        // bash from reading an existing .profile.
        "bash" if macos && !login(".bash_profile").exists() && login(".profile").exists() => {
            login(".profile")
        }
        "bash" if macos => login(".bash_profile"),
        "bash" => login(".bashrc"),
        "fish" => login(".config/fish/config.fish"),
        _ => return None,
    })
}

const OPEN: &[u8] = b"# >>> ubi setup >>>\n";
const CLOSE: &[u8] = b"# <<< ubi setup <<<\n";

fn find(text: &[u8], part: &[u8]) -> Option<usize> {
    text.windows(part.len()).position(|window| window == part)
}

/// Profiles are edited as bytes, because not all of them are UTF-8.
fn without_block(text: &[u8]) -> Vec<u8> {
    let Some(start) = find(text, OPEN) else {
        return text.to_owned();
    };
    let Some(length) = find(&text[start..], CLOSE) else {
        return text.to_owned();
    };
    [&text[..start], &text[start + length + CLOSE.len()..]].concat()
}

fn read_profile(profile: &Path) -> Result<Vec<u8>, String> {
    match fs::read(profile) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("cannot read {}: {error}", profile.display()))
        }
        result => Ok(result.unwrap_or_default()),
    }
}

fn write_profile(profile: &Path, text: &[u8]) -> Result<(), String> {
    fs::write(profile, text).map_err(|error| format!("cannot write {}: {error}", profile.display()))
}

fn add_block(profile: &Path, dir: &Path) -> Result<(), String> {
    let old = read_profile(profile)?;
    let mut text = without_block(&old);
    if text.last().is_some_and(|last| *last != b'\n') {
        text.push(b'\n');
    }
    let line = if profile
        .extension()
        .is_some_and(|extension| extension == "fish")
    {
        let dir = dir
            .display()
            .to_string()
            .replace('\\', r"\\")
            .replace('\'', r"\'");
        format!("set -gx PATH '{dir}' $PATH")
    } else {
        export_line(dir)
    };
    text.extend_from_slice(OPEN);
    text.extend_from_slice(line.as_bytes());
    text.push(b'\n');
    text.extend_from_slice(CLOSE);
    if text == old {
        return Ok(());
    }
    if let Some(parent) = profile.parent() {
        let _ = fs::create_dir_all(parent);
    }
    write_profile(profile, &text)
}

fn remove_block(profile: &Path) -> Result<(), String> {
    let old = read_profile(profile)?;
    let text = without_block(&old);
    if text == old {
        return Ok(());
    }
    write_profile(profile, &text)
}

#[cfg(not(windows))]
fn add_user_path(_: &Path) -> Result<bool, String> {
    Ok(false)
}

#[cfg(not(windows))]
fn remove_user_path(_: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
use registry::{add as add_user_path, remove as remove_user_path};

#[cfg(windows)]
mod registry {
    use std::path::Path;

    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
    };
    use winreg::enums::{HKEY_CURRENT_USER, REG_EXPAND_SZ};
    use winreg::{RegKey, RegValue};

    fn failed(error: std::io::Error) -> String {
        format!("cannot change the user PATH: {error}")
    }

    fn environment() -> Result<RegKey, String> {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        Ok(user.create_subkey("Environment").map_err(failed)?.0)
    }

    /// Tells Explorer to hand the new PATH to programs it starts.
    fn announce() {
        let name: Vec<u16> = "Environment\0".encode_utf16().collect();
        // SAFETY: `name` is a terminated string that outlives this blocking call.
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                name.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                2000,
                std::ptr::null_mut(),
            );
        }
    }

    pub fn add(dir: &Path) -> Result<bool, String> {
        let added = add_to(&environment()?, dir)?;
        if added {
            announce();
        }
        Ok(added)
    }

    pub fn remove(dir: &Path) -> Result<(), String> {
        remove_from(&environment()?, dir)?;
        announce();
        Ok(())
    }

    /// The value as stored: `%USERPROFILE%` and friends stay unexpanded.
    fn read(key: &RegKey) -> Result<String, String> {
        match key.get_value("Path") {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            result => result.map_err(failed),
        }
    }

    fn write(key: &RegKey, path: &str) -> Result<(), String> {
        let bytes = path
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        let value = RegValue {
            bytes,
            vtype: REG_EXPAND_SZ,
        };
        key.set_raw_value("Path", &value).map_err(failed)
    }

    fn same(entry: &str, dir: &str) -> bool {
        entry.trim_end_matches('\\').to_lowercase() == dir.trim_end_matches('\\').to_lowercase()
    }

    pub fn add_to(key: &RegKey, dir: &Path) -> Result<bool, String> {
        let dir = dir.to_str().ok_or("the folder name is not valid Unicode")?;
        let path = read(key)?;
        if path.split(';').any(|entry| same(entry, dir)) {
            return Ok(false);
        }
        let path = path.trim_end_matches(';');
        let new = if path.is_empty() {
            dir.to_owned()
        } else {
            format!("{path};{dir}")
        };
        write(key, &new)?;
        Ok(true)
    }

    pub fn remove_from(key: &RegKey, dir: &Path) -> Result<(), String> {
        let dir = dir.to_string_lossy();
        let path = read(key)?;
        let kept: Vec<_> = path.split(';').filter(|entry| !same(entry, &dir)).collect();
        write(key, &kept.join(";"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("Ubi Tëst {name} {}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn outcomes(actions: &[Action], failing: &[Action]) -> Vec<Result<(), String>> {
        let mut seen = Vec::new();
        sequence(
            actions,
            &mut |_, action| {
                if failing.contains(action) {
                    Err("broken".into())
                } else {
                    Ok(())
                }
            },
            &mut |_, result| seen.push(result),
        );
        seen
    }

    #[test]
    fn a_failed_extra_does_not_stop_the_next_one() {
        let actions = [Action::InstallUbi, Action::Gradle, Action::Rust];
        let results = outcomes(&actions, &[Action::Gradle]);
        assert_eq!(results, [Ok(()), Err("broken".into()), Ok(())]);
    }

    #[test]
    fn nothing_follows_a_failed_ubi() {
        let actions = [Action::InstallUbi, Action::Gradle];
        let results = outcomes(&actions, &[Action::InstallUbi]);
        assert!(results[1].as_ref().unwrap_err().contains("skipped"));
    }

    #[test]
    fn the_android_sdk_waits_for_a_working_jdk() {
        let actions = [
            Action::InstallUbi,
            Action::Jdk,
            Action::Gradle,
            Action::AndroidSdk,
            Action::Rust,
        ];
        let results = outcomes(&actions, &[Action::Jdk]);
        assert!(results[2].is_ok() && results[4].is_ok());
        assert!(results[3].as_ref().unwrap_err().contains("JDK"));
    }

    #[test]
    fn the_profile_block_is_added_once_and_removed_cleanly() {
        let dir = folder("profile");
        let profile = dir.join(".zshrc");
        // Profiles are not always UTF-8, and may lack a final newline.
        let before = b"alias a='b'\n# caf\xe9";
        fs::write(&profile, before).unwrap();
        add_block(&profile, Path::new("/home/it's $me/bin")).unwrap();
        let once = fs::read(&profile).unwrap();
        assert!(once.starts_with(before));
        let text = String::from_utf8_lossy(&once);
        assert!(
            text.contains(r#"export PATH='/home/it'\''s $me/bin':"$PATH""#),
            "{text}"
        );
        add_block(&profile, Path::new("/home/it's $me/bin")).unwrap();
        assert_eq!(fs::read(&profile).unwrap(), once);
        add_block(&profile, Path::new("/elsewhere")).unwrap();
        let moved = String::from_utf8_lossy(&fs::read(&profile).unwrap()).into_owned();
        assert!(moved.contains("'/elsewhere'") && !moved.contains("$me"));
        remove_block(&profile).unwrap();
        assert_eq!(fs::read(&profile).unwrap(), [&before[..], b"\n"].concat());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn fish_gets_its_own_syntax() {
        let dir = folder("fish");
        let profile = dir.join("fish/config.fish");
        add_block(&profile, Path::new("/a b")).unwrap();
        let text = fs::read_to_string(&profile).unwrap();
        assert!(text.contains("set -gx PATH '/a b' $PATH"), "{text}");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_profile_follows_the_shell() {
        let home = folder("home");
        let name = |shell, macos| {
            profile_for(shell, &home, macos).map(|p| p.strip_prefix(&home).unwrap().to_owned())
        };
        assert_eq!(name("/bin/zsh", true), Some(".zshrc".into()));
        assert_eq!(name("/usr/bin/bash", false), Some(".bashrc".into()));
        assert_eq!(name("/bin/bash", true), Some(".bash_profile".into()));
        // A new .bash_profile would stop bash from reading an existing .profile.
        fs::write(home.join(".profile"), "").unwrap();
        assert_eq!(name("/bin/bash", true), Some(".profile".into()));
        assert_eq!(
            name("/usr/bin/fish", false),
            Some(".config/fish/config.fish".into())
        );
        assert_eq!(name("/bin/tcsh", false), None);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn the_release_feed_names_the_newest_tag() {
        let feed = r#"<feed><link rel="alternate" type="text/html" href="https://github.com/x/releases"/>
<entry><link rel="alternate" href="https://github.com/x/releases/tag/preview-1"/></entry>
<entry><link rel="alternate" href="https://github.com/x/releases/tag/v0.4.0"/></entry>
<entry><link rel="alternate" href="https://github.com/x/releases/tag/v0.3.0"/></entry></feed>"#;
        assert_eq!(newest_tag(feed).as_deref(), Some("v0.4.0"));
        assert_eq!(newest_tag("<feed/>"), None);
    }

    #[test]
    fn updates_never_go_backwards() {
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(!is_newer("v0.4.0", "0.4.0"));
        assert!(!is_newer("v0.3.0", "0.4.0"));
        assert!(is_newer("v0.4.0", "0.4.0-beta.1"));
        assert!(!is_newer("v0.4.0-beta.1", "0.4.0"));
    }

    #[cfg(windows)]
    #[test]
    fn the_registry_path_keeps_its_other_entries() {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let name = format!("Software\\UbiSetupTest{}", std::process::id());
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(&name)
            .unwrap();
        let read = || key.get_raw_value("Path").unwrap();
        let text = || key.get_value::<String, _>("Path").unwrap();
        assert!(registry::add_to(&key, Path::new("C:\\Ubi Tëst")).unwrap());
        assert_eq!(text(), "C:\\Ubi Tëst");
        key.set_value("Path", &"%USERPROFILE%\\bin;C:\\x;").unwrap();
        assert!(registry::add_to(&key, Path::new("C:\\Ubi Tëst")).unwrap());
        assert_eq!(text(), "%USERPROFILE%\\bin;C:\\x;C:\\Ubi Tëst");
        assert_eq!(read().vtype, winreg::enums::REG_EXPAND_SZ);
        assert!(!registry::add_to(&key, Path::new("c:\\ubi tëst")).unwrap());
        registry::remove_from(&key, Path::new("C:\\Ubi Tëst")).unwrap();
        assert_eq!(text(), "%USERPROFILE%\\bin;C:\\x");
        RegKey::predef(HKEY_CURRENT_USER)
            .delete_subkey_all(&name)
            .unwrap();
    }
}
