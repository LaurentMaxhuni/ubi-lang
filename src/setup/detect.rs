//! Finds tools by running them. A file on PATH proves nothing: macOS ships
//! `java` stubs and old Java installers leave launchers behind.

use std::env;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Found {
    Ready(PathBuf),
    #[default]
    Missing,
}

#[derive(Clone, Debug, Default)]
pub struct Machine {
    pub jdk: Found,
    pub gradle: Found,
    pub sdk: Found,
    pub rust: Found,
    pub vscode: Found,
    pub xcode: Found,
    /// Whether new terminals find the folder, not only this one.
    pub on_path: bool,
    pub vsix_available: bool,
}

const LIMIT: Duration = Duration::from_secs(5);

/// Where setup keeps its own tools and records.
pub fn home() -> PathBuf {
    if let Some(home) = env::var_os("UBI_HOME") {
        return home.into();
    }
    if cfg!(windows) {
        PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("ubi")
    } else {
        PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/share/ubi")
    }
}

pub fn exe(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

/// The JDK setup installed, as a JAVA_HOME.
pub fn managed_jdk() -> Option<PathBuf> {
    let jdk = home().join("tools/jdk");
    [jdk.join("Contents/Home"), jdk]
        .into_iter()
        .find(|home| home.join("bin").join(exe("javac")).is_file())
}

/// The Gradle launcher setup installed.
pub fn managed_gradle() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "gradle.bat"
    } else {
        "gradle"
    };
    Some(home().join("tools/gradle/bin").join(name)).filter(|path| path.is_file())
}

/// Windows programs show up on PATH inside WSL. Running `code` there would
/// download the VS Code server.
fn is_foreign(dir: &Path, wsl: bool) -> bool {
    wsl && dir.starts_with("/mnt")
}

fn on_path(name: &str) -> Option<PathBuf> {
    let extensions: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    let wsl = env::var_os("WSL_DISTRO_NAME").is_some();
    env::split_paths(&env::var_os("PATH")?)
        .filter(|dir| dir.is_absolute() && !is_foreign(dir, wsl))
        .flat_map(|dir| {
            extensions
                .iter()
                .map(move |e| dir.join(format!("{name}{e}")))
        })
        .find(|path| path.is_file())
}

/// The major version `javac -version` or `java -version` printed.
fn java_major(output: &str) -> Option<u32> {
    let version = output.lines().find_map(|line| {
        let line = line.trim();
        line.strip_prefix("javac ")
            .or_else(|| Some(line.split_once(" version \"")?.1))
    })?;
    let mut numbers = version
        .split(|c: char| !c.is_ascii_digit())
        .map(|n| n.parse().ok());
    match numbers.next()?? {
        1 => numbers.next()?,
        major => Some(major),
    }
}

fn gradle_works(output: &str) -> bool {
    output
        .lines()
        .find_map(|l| l.trim().strip_prefix("Gradle "))
        .and_then(|version| {
            let mut numbers = version.split(['.', '-']).map(str::parse::<u32>);
            Some((numbers.next()?.ok()?, numbers.next()?.ok()?))
        })
        .is_some_and(|(major, minor)| major == 9 && minor >= 7)
}

pub fn sdk_complete(sdk: &Path) -> bool {
    sdk.join("platform-tools").join(exe("adb")).is_file()
        && sdk.join("platforms/android-36/android.jar").is_file()
}

/// Runs a tool and returns what it printed, or `None` if it failed or hung.
pub fn probe(command: &mut Command, limit: Duration) -> Option<String> {
    let deadline = Instant::now() + limit;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    // The readers are never joined: a killed shell can leave a child that
    // still holds the pipes open.
    let (sender, output) = mpsc::channel();
    let pipes: [Box<dyn Read + Send>; 2] = [
        Box::new(child.stdout.take()?),
        Box::new(child.stderr.take()?),
    ];
    for mut pipe in pipes {
        let sender = sender.clone();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            let _ = sender.send(bytes);
        });
    }
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(15));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let mut text = String::new();
    for _ in 0..2 {
        let left = deadline.saturating_duration_since(Instant::now());
        text += &String::from_utf8_lossy(&output.recv_timeout(left).ok()?);
    }
    status.success().then_some(text)
}

fn found(path: Option<PathBuf>) -> Found {
    path.map_or(Found::Missing, Found::Ready)
}

fn jdk() -> Option<PathBuf> {
    if let Some(home) = managed_jdk() {
        return Some(home);
    }
    // Gradle follows JAVA_HOME before PATH, so an old one there wins.
    let supported = |tool: &Path| {
        probe(Command::new(tool).arg("-version"), LIMIT)
            .and_then(|output| java_major(&output))
            .is_some_and(|major| (17..=21).contains(&major))
    };
    let home = match env::var_os("JAVA_HOME") {
        Some(home) => PathBuf::from(home),
        None => {
            // Gradle runs this `java`, which can be older than the compiler.
            supported(&on_path("java")?).then_some(())?;
            let javac = std::fs::canonicalize(on_path("javac")?).ok()?;
            javac.parent()?.parent()?.to_owned()
        }
    };
    // Launchers outside a JDK have no release file beside them.
    home.join("release").is_file().then_some(())?;
    supported(&home.join("bin").join(exe("javac"))).then_some(home)
}

fn gradle() -> Option<PathBuf> {
    managed_gradle().or_else(|| {
        let path = on_path("gradle")?;
        let output = probe(Command::new(&path).arg("--version"), LIMIT)?;
        gradle_works(&output).then_some(path)
    })
}

pub fn user_home() -> Option<PathBuf> {
    env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// Cargo, from PATH or the folder rustup uses before PATH is refreshed.
pub fn cargo() -> Option<PathBuf> {
    let home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(user_home()?.join(".cargo")));
    let cargo = on_path("cargo").or_else(|| Some(home?.join("bin").join(exe("cargo"))))?;
    let rustc = cargo.with_file_name(exe("rustc"));
    for tool in [&cargo, &rustc] {
        probe(Command::new(tool).arg("--version"), LIMIT)?;
    }
    Some(cargo)
}

pub fn vscode() -> Option<PathBuf> {
    let mut candidates: Vec<_> = on_path("code").into_iter().collect();
    if cfg!(target_os = "macos") {
        let app = "Applications/Visual Studio Code.app/Contents/Resources/app/bin/code";
        candidates.push(Path::new("/").join(app));
        candidates.extend(env::var_os("HOME").map(|home| Path::new(&home).join(app)));
    }
    candidates
        .into_iter()
        .find(|code| probe(Command::new(code).arg("--version"), LIMIT).is_some())
}

fn xcode() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let xcodebuild = PathBuf::from("/usr/bin/xcodebuild");
    probe(Command::new(&xcodebuild).arg("-version"), LIMIT)?;
    Some(xcodebuild)
}

/// Looks at everything at once, so a slow tool costs its own time only.
/// `dir` is where Ubi goes. The caller fills in `vsix_available`.
pub fn detect(dir: &Path) -> Machine {
    std::thread::scope(|scope| {
        let jdk = scope.spawn(jdk);
        let gradle = scope.spawn(gradle);
        let rust = scope.spawn(cargo);
        let vscode = scope.spawn(vscode);
        let xcode = scope.spawn(xcode);
        let get = |handle: std::thread::ScopedJoinHandle<'_, Option<PathBuf>>| {
            found(handle.join().unwrap_or_default())
        };
        Machine {
            jdk: get(jdk),
            gradle: get(gradle),
            sdk: found(crate::dev::android_sdk_dir().filter(|sdk| sdk_complete(sdk))),
            rust: get(rust),
            vscode: get(vscode),
            xcode: get(xcode),
            on_path: super::apply::path_saved(dir),
            vsix_available: false,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "prints this machine's tools"]
    fn show_this_machine() {
        println!("{:#?}", detect(Path::new("nowhere")));
    }

    #[test]
    fn windows_programs_are_ignored_inside_wsl() {
        assert!(is_foreign(Path::new("/mnt/c/Programs/Code/bin"), true));
        assert!(!is_foreign(Path::new("/mnt/c/tools"), false));
        assert!(!is_foreign(Path::new("/usr/bin"), true));
    }

    #[test]
    fn java_versions() {
        assert_eq!(java_major("javac 21.0.13"), Some(21));
        assert_eq!(java_major("javac 1.8.0_401"), Some(8));
        assert_eq!(java_major("javac 22-ea"), Some(22));
        assert_eq!(java_major("java version \"1.8.0_401\"\nJava(TM)"), Some(8));
        assert_eq!(java_major("openjdk version \"21.0.5\" 2024"), Some(21));
        assert_eq!(
            java_major("The operation couldn’t be completed. Unable to locate a Java Runtime."),
            None
        );
    }

    #[test]
    fn gradle_versions() {
        let banner = |v: &str| format!("\n-----\nGradle {v}\n-----\nBuild time: 2026\n");
        assert!(gradle_works(&banner("9.7.1")));
        assert!(gradle_works(&banner("9.10")));
        assert!(!gradle_works(&banner("9.6.9")));
        assert!(!gradle_works(&banner("8.14.3")));
        assert!(!gradle_works(&banner("10.0")));
        assert!(!gradle_works("not found"));
    }

    #[test]
    fn sdk_needs_platform_tools_and_platform_36() {
        let dir = std::env::temp_dir().join(format!("ubi-sdk-{}", std::process::id()));
        let adb = if cfg!(windows) { "adb.exe" } else { "adb" };
        std::fs::create_dir_all(dir.join("platform-tools")).unwrap();
        std::fs::write(dir.join("platform-tools").join(adb), "").unwrap();
        assert!(!sdk_complete(&dir));
        std::fs::create_dir_all(dir.join("platforms/android-36")).unwrap();
        std::fs::write(dir.join("platforms/android-36/android.jar"), "").unwrap();
        assert!(sdk_complete(&dir));
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn shell(script: &str) -> Command {
        let (shell, flag) = if cfg!(windows) {
            ("cmd", "/c")
        } else {
            ("sh", "-c")
        };
        let mut command = Command::new(shell);
        command.args([flag, script]);
        command
    }

    #[test]
    fn probe_reads_both_streams_and_rejects_failure() {
        let limit = Duration::from_secs(5);
        let text = probe(&mut shell("echo out&& echo err>&2"), limit).unwrap();
        assert!(text.contains("out") && text.contains("err"));
        assert_eq!(probe(&mut shell("exit 3"), limit), None);
        assert_eq!(probe(&mut Command::new("ubi-no-such-tool"), limit), None);
    }

    #[test]
    fn a_hanging_tool_is_given_up_on() {
        let hang = if cfg!(windows) {
            "ping -n 20 127.0.0.1"
        } else {
            "sleep 20"
        };
        let start = Instant::now();
        assert_eq!(probe(&mut shell(hang), Duration::from_millis(300)), None);
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
