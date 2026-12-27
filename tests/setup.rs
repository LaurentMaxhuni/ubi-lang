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
