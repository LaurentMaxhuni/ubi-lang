//! The `ubi setup` command as the install scripts call it.
#![cfg(feature = "native-ui")]

use std::process::{Command, Stdio};

fn setup(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ubi"))
        .arg("setup")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn probe_is_silent() {
    let output = setup(&["--probe"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
}

#[test]
fn unknown_argument_is_rejected() {
    let output = setup(&["--nope"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--nope"));
}

#[test]
fn menu_without_a_terminal_explains_itself() {
    let output = setup(&[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--yes"));
}

/// A machine of its own: nothing here touches the real installation.
struct Sandbox(std::path::PathBuf);

impl Sandbox {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("Ubi Tëst {name} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn bin(&self) -> std::path::PathBuf {
        self.0.join("bin")
    }

    fn ubi(&self) -> std::path::PathBuf {
        self.bin()
            .join(format!("ubi{}", std::env::consts::EXE_SUFFIX))
    }

    fn run(&self, program: &std::path::Path, args: &[&str]) -> (Option<i32>, String) {
        let output = Command::new(program)
            .arg("setup")
            .args(args)
            .arg("--dir")
            .arg(self.bin())
            .env("UBI_HOME", self.0.join("home"))
            .env("ANDROID_HOME", self.0.join("sdk"))
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.code(),
            String::from_utf8_lossy(&text).into_owned(),
        )
    }

    fn install(&self) {
        let result = self.run(env!("CARGO_BIN_EXE_ubi").as_ref(), &["--yes", "--no-path"]);
        assert_eq!(result.0, Some(0), "{}", result.1);
    }

    fn version(&self) -> String {
        let output = Command::new(self.ubi()).arg("--version").output().unwrap();
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const VERSION: &str = concat!("ubi ", env!("CARGO_PKG_VERSION"));

#[test]
fn installs_unattended() {
    let sandbox = Sandbox::new("install");
    sandbox.install();
    assert_eq!(sandbox.version(), VERSION);
    let state = std::fs::read_to_string(sandbox.0.join("home/setup.json")).unwrap();
    assert!(state.contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn replaces_a_running_copy() {
    let sandbox = Sandbox::new("running");
    sandbox.install();
    let mut server = Command::new(sandbox.ubi())
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    sandbox.install();
    assert_eq!(sandbox.version(), VERSION);
    assert!(
        server.try_wait().unwrap().is_none(),
        "the old copy was killed"
    );
    server.kill().unwrap();
    server.wait().unwrap();
    // The next run clears the copy that was still in use.
    sandbox.install();
    assert_eq!(std::fs::read_dir(sandbox.bin()).unwrap().count(), 1);
}

#[test]
fn a_dry_run_lists_actions_and_writes_nothing() {
    let sandbox = Sandbox::new("dry");
    let (code, text) = sandbox.run(
        env!("CARGO_BIN_EXE_ubi").as_ref(),
        &["--dry-run", "--yes", "--with", "android"],
    );
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains("Ubi") && text.contains("Android SDK"),
        "{text}"
    );
    assert_eq!(std::fs::read_dir(&sandbox.0).unwrap().count(), 0);
}

#[test]
fn uninstall_removes_only_what_setup_added() {
    let sandbox = Sandbox::new("uninstall");
    sandbox.install();
    std::fs::write(sandbox.bin().join("mine.txt"), "keep").unwrap();
    std::fs::create_dir_all(sandbox.0.join("sdk/platform-tools")).unwrap();
    let (code, text) = sandbox.run(&sandbox.ubi(), &["--uninstall", "--yes"]);
    assert_eq!(code, Some(0), "{text}");
    for _ in 0..100 {
        if std::fs::read_dir(sandbox.bin()).unwrap().count() == 1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(!sandbox.ubi().exists());
    assert_eq!(std::fs::read_dir(sandbox.bin()).unwrap().count(), 1);
    assert!(sandbox.bin().join("mine.txt").exists());
    assert!(sandbox.0.join("sdk/platform-tools").exists());
    assert!(!sandbox.0.join("home/setup.json").exists());
}

#[test]
fn unknown_extras_are_rejected() {
    let sandbox = Sandbox::new("extras");
    let (code, text) = sandbox.run(
        env!("CARGO_BIN_EXE_ubi").as_ref(),
        &["--yes", "--with", "android,ruby"],
    );
    assert_eq!(code, Some(2));
    assert!(text.contains("ruby"));
}

impl Sandbox {
    /// Runs setup for a folder of its own choosing, seeing only `path`.
    fn at(&self, dir: &str, path: &[std::path::PathBuf], args: &[&str]) -> (Option<i32>, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .arg("setup")
            .args(args)
            .arg("--dir")
            .arg(self.0.join(dir))
            .env("UBI_HOME", self.0.join("home"))
            .env("ANDROID_HOME", self.0.join("sdk"))
            .env("PATH", std::env::join_paths(path).unwrap())
            .env_remove("JAVA_HOME")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.code(),
            String::from_utf8_lossy(&text).into_owned(),
        )
    }

    /// Records a JDK as setup's own, as installing Android tools would.
    fn own_jdk(&self) -> std::path::PathBuf {
        let jdk = self.0.join("home/tools/jdk");
        std::fs::create_dir_all(jdk.join("bin")).unwrap();
        std::fs::write(jdk.join("bin/lib.txt"), "x").unwrap();
        let file = self.0.join("home/setup.json");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("\"tools\": []"), "{text}");
        std::fs::write(file, text.replace("\"tools\": []", "\"tools\": [\"jdk\"]")).unwrap();
        jdk
    }
}

#[test]
fn each_folder_keeps_its_own_record() {
    let sandbox = Sandbox::new("folders");
    for dir in ["one", "two"] {
        let (code, text) = sandbox.at(dir, &[], &["--yes", "--no-path"]);
        assert_eq!(code, Some(0), "{text}");
    }
    let jdk = sandbox.own_jdk();
    let (code, text) = sandbox.at("two", &[], &["--uninstall", "--yes"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(jdk.exists(), "the other installation still uses it");
    let (code, text) = sandbox.at("one", &[], &["--uninstall", "--yes"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(!jdk.exists());
    assert!(!sandbox.0.join("home/setup.json").exists());
}

#[test]
fn uninstall_works_when_the_program_is_already_gone() {
    let sandbox = Sandbox::new("gone");
    sandbox.install();
    let jdk = sandbox.own_jdk();
    std::fs::remove_file(sandbox.ubi()).unwrap();
    let (code, text) = sandbox.at("bin", &[], &["--uninstall", "--yes"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(!jdk.exists());
}

#[cfg(windows)]
#[test]
fn a_blocked_uninstall_changes_nothing_and_can_be_repeated() {
    use std::os::windows::fs::OpenOptionsExt;
    let sandbox = Sandbox::new("blocked");
    sandbox.install();
    let jdk = sandbox.own_jdk();
    std::fs::write(jdk.join("a.txt"), "deleted first").unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(jdk.join("bin/lib.txt"))
        .unwrap();
    let (code, text) = sandbox.at("bin", &[], &["--uninstall", "--yes"]);
    assert_eq!(code, Some(1), "{text}");
    assert!(sandbox.ubi().exists(), "{text}");
    assert!(jdk.join("a.txt").exists(), "half a JDK was left");
    drop(held);
    let (code, text) = sandbox.at("bin", &[], &["--uninstall", "--yes"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(!jdk.exists());
}

#[cfg(not(target_os = "macos"))]
#[test]
fn an_extension_that_cannot_be_installed_is_reported() {
    let sandbox = Sandbox::new("editor");
    let (code, text) = sandbox.at("bin", &[], &["--yes", "--dry-run", "--with", "vscode"]);
    assert_eq!(code, Some(0));
    assert!(text.contains("VS Code extension: "), "{text}");
}

/// A program that only prints `text`.
#[cfg(unix)]
fn prints(folder: &std::path::Path, name: &str, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(folder).unwrap();
    let program = folder.join(name);
    std::fs::write(&program, format!("#!/bin/sh\necho '{text}'\n")).unwrap();
    std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A program that only prints `text`. Windows needs a real one.
#[cfg(windows)]
fn prints(folder: &std::path::Path, name: &str, text: &str) {
    std::fs::create_dir_all(folder).unwrap();
    let source = folder.join(format!("{name}.rs"));
    std::fs::write(&source, format!("fn main() {{ println!({text:?}) }}")).unwrap();
    let program = folder.join(format!("{name}.exe"));
    let status = Command::new("rustc")
        .arg(source)
        .arg("-o")
        .arg(program)
        .status();
    assert!(status.unwrap().success());
}

#[test]
fn an_old_java_first_on_path_is_not_a_working_jdk() {
    let sandbox = Sandbox::new("java");
    let (old, new) = (sandbox.0.join("old"), sandbox.0.join("jdk/bin"));
    prints(&old, "java", "java version \"1.8.0_401\"");
    prints(&new, "java", "openjdk version \"21.0.5\" 2024-10-15");
    prints(&new, "javac", "javac 21.0.5");
    std::fs::write(sandbox.0.join("jdk/release"), "").unwrap();
    let args = ["--yes", "--dry-run", "--with", "android"];
    let (_, text) = sandbox.at("bin", &[new.clone(), old.clone()], &args);
    assert!(!text.contains("JDK 21"), "a good JDK is reused: {text}");
    let (_, text) = sandbox.at("bin", &[old, new], &args);
    assert!(text.contains("JDK 21"), "{text}");
}

/// The terminal may still know a folder that was removed from the saved PATH.
#[cfg(windows)]
#[test]
fn path_is_judged_by_what_new_terminals_get() {
    let sandbox = Sandbox::new("path");
    let (_, text) = sandbox.at("bin", &[sandbox.bin()], &["--yes", "--dry-run"]);
    assert!(text.contains("PATH entry"), "{text}");
}
