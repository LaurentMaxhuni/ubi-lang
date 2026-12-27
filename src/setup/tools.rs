//! Installs the tools Ubi can use, each from the place its makers publish it.

use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use super::apply::{downloads, release_file};
use super::detect::{self, exe, home};
use super::fetch;
use super::menu::Progress;
use super::plan::Action;
use super::screen::Stage;

const GRADLE: &str = "https://services.gradle.org/distributions/gradle-9.7.1-bin.zip";
const GRADLE_SHA256: &str = "acd53f1edaf02f1a8ff99879f8a34b302661a057d9b063ae9e35b552f804d20a";
const ANDROID: &str = "https://dl.google.com/android/repository";
const ANDROID_PACKAGES: [&str; 3] = [
    "platform-tools",
    "platforms;android-36",
    "build-tools;36.0.0",
];
const EXTENSION: &str = "ubi-lang.ubi-lang";

type Bytes<'a> = &'a dyn Fn(u64, Option<u64>);

/// Installs one tool. Returns the name uninstalling knows it by, if setup
/// should remove it later.
pub fn install(
    action: &Action,
    index: usize,
    stage: &Stage,
) -> Result<Option<&'static str>, String> {
    let progress = |done, total| stage.report(Progress::Bytes(index, done, total));
    let result = match action {
        Action::Jdk => jdk(&progress).map(|()| Some("jdk")),
        Action::Gradle => gradle(&progress).map(|()| Some("gradle")),
        Action::AndroidSdk => {
            let working = || stage.report(Progress::Started(index));
            android(stage, &progress, &working).map(|()| None)
        }
        Action::Rust => rust(stage, &progress).map(|()| None),
        Action::VsCode => extension(&progress).map(|ours| ours.then_some("vscode")),
        Action::Starter(folder) => starter(folder).map(|()| None),
        Action::InstallUbi | Action::UpdateUbi | Action::AddPath => Ok(None),
    };
    let _ = fs::remove_dir_all(downloads());
    result
}

fn unpack(url: &str, sha256: &str, name: &str, to: &Path, progress: Bytes) -> Result<(), String> {
    let archive = downloads().join(name);
    fetch::download(url, sha256, &archive, progress)?;
    fetch::extract(&archive, to)
}

/// The file name, address and SHA-256 in Adoptium's answer.
fn jdk_package(answer: &str) -> Option<(String, String, String)> {
    let answer: serde_json::Value = serde_json::from_str(answer).ok()?;
    let package = &answer[0]["binary"]["package"];
    let text = |key: &str| package[key].as_str().map(str::to_owned);
    Some((text("name")?, text("link")?, text("checksum")?))
}

fn jdk(progress: Bytes) -> Result<(), String> {
    let os = if cfg!(target_os = "macos") {
        "mac"
    } else {
        env::consts::OS
    };
    let cpu = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x64"
    };
    let answer = fetch::text(&format!(
        "https://api.adoptium.net/v3/assets/latest/21/hotspot?architecture={cpu}&image_type=jdk&os={os}&vendor=eclipse"
    ))?;
    let (name, link, sum) =
        jdk_package(&answer).ok_or("adoptium.net offers no JDK 21 for this system")?;
    let name = Path::new(&name)
        .file_name()
        .ok_or("adoptium.net sent a bad file name")?;
    unpack(
        &link,
        &sum,
        &name.to_string_lossy(),
        &home().join("tools/jdk"),
        progress,
    )?;
    detect::managed_jdk()
        .map(|_| ())
        .ok_or_else(|| "the JDK archive has no compiler".into())
}

fn gradle(progress: Bytes) -> Result<(), String> {
    unpack(
        GRADLE,
        GRADLE_SHA256,
        "gradle.zip",
        &home().join("tools/gradle"),
        progress,
    )?;
    detect::managed_gradle()
        .map(|_| ())
        .ok_or_else(|| "the Gradle archive has no launcher".into())
}

/// Google's license text in its package index.
fn license_text(index: &str) -> Option<String> {
    let (_, rest) = index.split_once("<license id=\"android-sdk-license\"")?;
    let (text, _) = rest.split_once('>')?.1.split_once("</license>")?;
    let text = text
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    Some(text.trim().to_owned()).filter(|text| !text.is_empty())
}

fn accepts(answer: &str) -> bool {
    answer.trim().eq_ignore_ascii_case("accept")
}

fn accepted_license() -> PathBuf {
    home().join("android-sdk-license.txt")
}

/// Google's current tools install without asking, so setup shows the license
/// and only the user can accept it. The accepted text is kept.
fn ask_license(stage: &Stage) -> Result<(), String> {
    if !stage.interactive {
        return Err("Google's license must be accepted first. Run `ubi setup` in a terminal, choose Android and read it there".into());
    }
    let index = fetch::text(&format!("{ANDROID}/repository2-3.xml"))?;
    let text = license_text(&index).ok_or("cannot find the Android SDK license")?;
    let answer = stage.aside(|| {
        println!("{text}\n\nThis is Google's license for the Android SDK. Scroll up to read it.");
        println!("It is also at https://developer.android.com/studio/terms\n");
        print!("Type accept to accept it, or press enter to skip Android: ");
        let mut answer = String::new();
        std::io::stdout()
            .flush()
            .and_then(|()| std::io::stdin().read_line(&mut answer))
            .map(|_| answer)
    });
    if !answer.is_ok_and(|answer| accepts(&answer)) {
        return Err("the Android SDK license was not accepted".into());
    }
    fs::create_dir_all(home())
        .and_then(|()| fs::write(accepted_license(), text))
        .map_err(|error| format!("cannot save {}: {error}", accepted_license().display()))
}

/// Whether Android Studio or an older sdkmanager recorded an acceptance.
fn licensed(sdk: &Path) -> bool {
    fs::read(sdk.join("licenses/android-sdk-license")).is_ok_and(|text| !text.is_empty())
}

fn android(stage: &Stage, progress: Bytes, working: &dyn Fn()) -> Result<(), String> {
    let sdk = crate::dev::android_sdk_dir().ok_or("no home folder for the Android SDK")?;
    // Before anything covered by the license is downloaded.
    if !licensed(&sdk) && !accepted_license().is_file() {
        ask_license(stage)?;
    }
    let latest = sdk.join("cmdline-tools/latest");
    let manager = latest.join("bin").join(if cfg!(windows) {
        "sdkmanager.bat"
    } else {
        "sdkmanager"
    });
    if !manager.is_file() {
        // Checked against the SHA-1 sums in Google's repository2-3.xml.
        let (name, sum) = match (env::consts::OS, env::consts::ARCH) {
            ("windows", _) => (
                "win",
                "38b020bc7228564ced7ca5657410569f2528e1a64d4987d9a3eb5ca19c2fdf4a",
            ),
            ("macos", "aarch64") => (
                "mac_arm64",
                "ad8b5eb52d4c3138caa7cc23533d6ac2fb2768276c4c2ccf903965e89a39bb9a",
            ),
            ("macos", _) => (
                "mac_x86_64",
                "68fff08b9029a454da85def3ecba2063853e59ec68895734ab64bee222d83bda",
            ),
            _ => (
                "linux",
                "c71a5ad028f8cd0ed744b0876beb0007f93d082a7ba3e215685bb2b6420da9d3",
            ),
        };
        let url = format!("{ANDROID}/commandlinetools-{name}-17093898_latest.zip");
        unpack(&url, sum, "android.zip", &latest, progress)?;
    }
    working();
    let mut command = Command::new(&manager);
    command.env("ANDROID_HOME", &sdk).args(ANDROID_PACKAGES);
    if let Some(jdk) = detect::managed_jdk() {
        command.env("JAVA_HOME", jdk);
    }
    quietly(&mut command)?;
    if detect::sdk_complete(&sdk) {
        Ok(())
    } else {
        Err(format!(
            "sdkmanager did not install every package. See {}",
            log().display()
        ))
    }
}

fn log() -> PathBuf {
    home().join("setup.log")
}

/// Runs a command behind the menu. Its output goes to a log, and stopping
/// setup ends it.
fn quietly(command: &mut Command) -> Result<(), String> {
    let name = Path::new(command.get_program())
        .file_name()
        .unwrap_or_default();
    let name = name.to_string_lossy().into_owned();
    let failed = |error: std::io::Error| format!("cannot run {name}: {error}");
    fs::create_dir_all(home()).map_err(failed)?;
    let output = File::create(log()).map_err(failed)?;
    let errors = output.try_clone().map_err(failed)?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(output)
        .stderr(errors)
        .spawn()
        .map_err(failed)?;
    loop {
        if let Some(status) = child.try_wait().map_err(failed)? {
            return if status.success() {
                Ok(())
            } else {
                Err(format!("{name} failed. See {}", log().display()))
            };
        }
        if super::stopped() {
            if cfg!(windows) {
                // A batch file's Java keeps running unless its tree ends too.
                let id = child.id().to_string();
                let _ = Command::new("taskkill")
                    .args(["/T", "/F", "/PID", &id])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            let _ = child.kill();
            let _ = child.wait();
            return Err("stopped".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Without options rustup asks first, and puts Rust on PATH.
fn rustup_options(interactive: bool, keep_path: bool) -> Vec<&'static str> {
    let mut options = Vec::new();
    if !interactive {
        options.push("-y");
    }
    if keep_path {
        options.push("--no-modify-path");
    }
    options
}

fn rust(stage: &Stage, progress: Bytes) -> Result<(), String> {
    let system = match env::consts::OS {
        "windows" => "pc-windows-msvc",
        "macos" => "apple-darwin",
        _ => "unknown-linux-gnu",
    };
    let name = exe("rustup-init");
    let url = format!(
        "https://static.rust-lang.org/rustup/dist/{}-{system}/{name}",
        env::consts::ARCH
    );
    let sums = fetch::text(&format!("{url}.sha256"))?;
    let installer = downloads().join(&name);
    let sum = sums.split_whitespace().next().unwrap_or_default();
    fetch::download(&url, sum, &installer, progress)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&installer, fs::Permissions::from_mode(0o755))
            .map_err(|error| error.to_string())?;
    }
    let options = rustup_options(stage.interactive, super::keeps_path());
    if stage.interactive {
        let status = stage.aside(|| Command::new(&installer).args(options).status());
        if !status.is_ok_and(|status| status.success()) {
            return Err("the Rust installer did not finish".into());
        }
    } else {
        quietly(Command::new(&installer).args(options))?;
    }
    let cargo = detect::cargo().ok_or("the Rust installer finished without a working Rust")?;
    links(&cargo.with_file_name(exe("rustc")))
}

/// Rust borrows the system's linker, which rustup cannot install everywhere.
fn links(rustc: &Path) -> Result<(), String> {
    let source = downloads().join("hello.rs");
    let program = downloads().join(exe("hello"));
    fs::create_dir_all(downloads())
        .and_then(|()| fs::write(&source, "fn main() {}\n"))
        .map_err(|error| error.to_string())?;
    quietly(Command::new(rustc).arg(&source).arg("-o").arg(&program))
        .and_then(|()| quietly(&mut Command::new(&program)))
        .map_err(|_| {
            let missing = match env::consts::OS {
                "windows" => "Visual Studio Build Tools with \"Desktop development with C++\"",
                "macos" => "Apple's tools with `xcode-select --install`",
                _ => "a C compiler, such as gcc",
            };
            format!("Rust is installed but cannot build programs yet. Install {missing}")
        })
}

fn extension_name() -> String {
    format!("ubi-vscode-v{}.vsix", env!("CARGO_PKG_VERSION"))
}

/// Whether this version's release carries the VS Code extension.
pub fn extension_published() -> bool {
    let tag = concat!("v", env!("CARGO_PKG_VERSION"));
    let url = format!(
        "{}/{tag}/{}.sha256",
        super::apply::DOWNLOADS,
        extension_name()
    );
    fetch::text_within(&url, Duration::from_secs(4)).is_ok()
}

fn lists_extension(output: &str) -> bool {
    output
        .lines()
        .any(|line| line.trim().eq_ignore_ascii_case(EXTENSION))
}

/// Whether the editor has the extension, if it answers.
fn has_extension(code: &Path) -> Option<bool> {
    let limit = Duration::from_secs(20);
    let output = detect::probe(Command::new(code).arg("--list-extensions"), limit)?;
    Some(lists_extension(&output))
}

/// Returns whether setup added it. A copy the user already had is updated but
/// stays theirs, and so does one that cannot be ruled out.
fn extension(progress: Bytes) -> Result<bool, String> {
    let tag = concat!("v", env!("CARGO_PKG_VERSION"));
    let code = detect::vscode().ok_or("VS Code was not found")?;
    let ours = has_extension(&code) == Some(false);
    let file = downloads().join(extension_name());
    release_file(tag, &extension_name(), &file, progress)?;
    quietly(
        Command::new(code)
            .arg("--install-extension")
            .arg(&file)
            .arg("--force"),
    )?;
    Ok(ours)
}

pub fn remove_extension() -> Result<(), String> {
    match detect::vscode() {
        // Removed by hand already.
        Some(code) if has_extension(&code) == Some(false) => Ok(()),
        Some(code) => quietly(Command::new(code).args(["--uninstall-extension", EXTENSION])),
        None => Ok(()),
    }
}

/// Ends the background Gradle that keeps the JDK's files open on Windows.
pub fn stop_gradle() {
    let Some(gradle) = detect::managed_gradle() else {
        return;
    };
    let mut command = Command::new(gradle);
    if let Some(jdk) = detect::managed_jdk() {
        command.env("JAVA_HOME", jdk);
    }
    let _ = detect::probe(command.arg("--stop"), Duration::from_secs(30));
}

fn empty_folder(folder: &Path) -> Result<(), String> {
    match fs::read_dir(folder).map(|mut entries| entries.next().is_none()) {
        Ok(true) => Ok(()),
        Ok(false) => Err(format!("{} is not empty", folder.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("cannot use {}: {error}", folder.display())),
    }
}

fn starter(folder: &Path) -> Result<(), String> {
    empty_folder(folder)?;
    crate::package::init(folder, "universal")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ubi tools é {name} {}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_starter_never_goes_into_a_used_folder() {
        let dir = folder("starter");
        assert!(empty_folder(&dir).is_ok());
        assert!(empty_folder(&dir.join("new")).is_ok());
        fs::write(dir.join("notes.txt"), "mine").unwrap();
        assert!(empty_folder(&dir).unwrap_err().contains("not empty"));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "needs Rust and a linker"]
    fn a_working_rust_links() {
        // Setup's own folder belongs to the real installation. This test runs
        // alone, because it is ignored.
        let home = folder("rust");
        env::set_var("UBI_HOME", &home);
        links(&detect::cargo().unwrap().with_file_name(exe("rustc"))).unwrap();
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn rustup_leaves_path_alone_when_asked() {
        assert!(rustup_options(true, false).is_empty());
        assert_eq!(rustup_options(false, false), ["-y"]);
        assert_eq!(rustup_options(false, true), ["-y", "--no-modify-path"]);
        assert_eq!(rustup_options(true, true), ["--no-modify-path"]);
    }

    #[test]
    fn an_extension_the_user_had_is_recognised() {
        assert!(lists_extension("ms-python.python\r\nUbi-Lang.ubi-lang\r\n"));
        assert!(!lists_extension(
            "ms-python.python\nubi-lang.ubi-lang-extra\n"
        ));
    }

    #[test]
    fn licenses_count_once_accepted() {
        let sdk = folder("sdk");
        assert!(!licensed(&sdk));
        fs::create_dir_all(sdk.join("licenses")).unwrap();
        fs::write(sdk.join("licenses/android-sdk-license"), "\nabc").unwrap();
        assert!(licensed(&sdk));
        fs::remove_dir_all(sdk).unwrap();
    }

    #[test]
    fn the_license_is_read_from_the_package_index() {
        let index = "<x><license id=\"other\" type=\"text\">no</license>\
            <license id=\"android-sdk-license\" type=\"text\">\n1. Read &quot;this&quot; &amp; &lt;that&gt;\n</license></x>";
        assert_eq!(
            license_text(index).as_deref(),
            Some("1. Read \"this\" & <that>")
        );
        assert_eq!(license_text("<x/>"), None);
        let empty = "<license id=\"android-sdk-license\" type=\"text\"> </license>";
        assert_eq!(license_text(empty), None);
    }

    #[test]
    fn only_the_typed_word_accepts_a_license() {
        assert!(accepts("accept\r\n") && accepts(" Accept \n"));
        for answer in ["", "\n", "y\n", "yes\n", "don't accept\n"] {
            assert!(!accepts(answer), "{answer:?}");
        }
    }

    #[test]
    fn the_jdk_answer_names_a_file_with_its_checksum() {
        let answer = r#"[{"binary":{"package":{"name":"jdk.zip","link":"https://x/jdk.zip","checksum":"ab"},"installer":{"name":"jdk.msi"}}}]"#;
        let expected = ("jdk.zip".into(), "https://x/jdk.zip".into(), "ab".into());
        assert_eq!(jdk_package(answer), Some(expected));
        assert_eq!(jdk_package("[]"), None);
    }
}
