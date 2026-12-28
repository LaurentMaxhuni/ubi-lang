//! Single-file CLIs: built without Rust, and matching the compiled route.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

struct Project(PathBuf);

impl Project {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "ubi-standalone-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    /// Runs `ubi` with an empty PATH, so nothing can reach rustc or Node.js.
    fn alone(&self, args: &[&str]) -> Output {
        self.command(args).env("PATH", "").output().unwrap()
    }

    fn ubi(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ubi"));
        command.current_dir(&self.0).args(args);
        command
    }

    fn app(&self, dir: &str, args: &[&str]) -> Output {
        let name = format!("ubi-app{}", std::env::consts::EXE_SUFFIX);
        Command::new(self.0.join(dir).join(name))
            .current_dir(&self.0)
            .env("PATH", "")
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn success(output: &Output) {
    assert!(output.status.success(), "{output:?}");
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

const PACKAGE: [&str; 5] = ["package", "main.ubi", "--target", "cli", "--standalone"];

fn both(project: &Project) {
    let mut args = PACKAGE.to_vec();
    args.extend(["--out-dir", "bundled"]);
    success(&project.alone(&args));
    let mut args = PACKAGE.to_vec();
    args.extend(["--backend", "native", "--out-dir", "compiled"]);
    success(&project.ubi(&args));
}

/// Fault wording differs, so stderr is compared only for messages the program wrote.
fn same(project: &Project, args: &[&str], code: i32, out: &str, err: Option<&str>) {
    for dir in ["bundled", "compiled"] {
        let _ = fs::remove_file(project.0.join("out.txt"));
        let run = project.app(dir, args);
        assert_eq!(run.status.code(), Some(code), "{dir} {args:?} {run:?}");
        assert_eq!(text(&run.stdout), out, "{dir} {args:?}");
        match err {
            Some(err) => assert_eq!(text(&run.stderr), err, "{dir} {args:?}"),
            None => assert!(!run.stderr.is_empty(), "{dir} {args:?}"),
        }
    }
}

#[test]
fn rejected_input_goes_to_stderr_with_exit_code_2() {
    let p = Project::new();
    p.write(
        "main.ubi",
        r#"export fn main(args: List<string>) -> Result<string, string> {
    if (length(args) == 1) { Result.Ok(join(args, "")) } else { Result.Err("Usage: NAME\n  one name") }
}
export fn other() -> Result<string, string> { Result.Err("data") }"#,
    );
    both(&p);
    same(&p, &["Ada"], 0, "Ada\n", Some(""));
    same(&p, &[], 2, "", Some("Usage: NAME\n  one name\n"));
    // `--licenses` alone prints notices. Any other use reaches the program.
    same(
        &p,
        &["--licenses", "x"],
        2,
        "",
        Some("Usage: NAME\n  one name\n"),
    );
    // Node takes aggregates as serialized JSON strings.
    for (engine, good, bad) in [
        ("interpreter", r#"[["Ada"]]"#, "[[]]"),
        ("node", r#"["[\"Ada\"]"]"#, r#"["[]"]"#),
    ] {
        let good = p.ubi(&["run", "main.ubi", "--engine", engine, "--args", good]);
        success(&good);
        assert_eq!(text(&good.stdout), "Ada\n");
        let bad = p.ubi(&["run", "main.ubi", "--engine", engine, "--args", bad]);
        assert_eq!(bad.status.code(), Some(2), "{engine} {bad:?}");
        assert!(bad.stdout.is_empty());
        assert_eq!(text(&bad.stderr), "Usage: NAME\n  one name\n");
        // Only main has this meaning.
        let other = p.ubi(&["run", "main.ubi", "--engine", engine, "--function", "other"]);
        success(&other);
        assert!(text(&other.stdout).contains("Err"), "{other:?}");
    }
    let wasm = p.ubi(&["build", "main.ubi", "--backend", "wasm"]);
    assert!(text(&wasm.stderr).contains("UBI0091"));
}

#[test]
fn bundled_and_compiled_programs_print_the_same_values() {
    for (source, out) in [
        ("export fn main() -> float { 42.0 }", "42\n"),
        ("export fn main() -> float { 0.0 - 1.5 }", "-1.5\n"),
        ("export fn main() -> float { 1.0 / 0.0 }", "inf\n"),
        ("export fn main() -> int { 7 }", "7\n"),
        ("export fn main() -> bool { true }", "true\n"),
        ("export fn main() -> string { \"NaN\" }", "NaN\n"),
        (
            "export fn main(c: Console) -> unit effects(console) { consoleLog(c, \"hi\"); () }",
            "hi\n",
        ),
    ] {
        let p = Project::new();
        p.write("main.ubi", source);
        both(&p);
        same(&p, &[], 0, out, Some(""));
    }
}

#[test]
fn bundled_programs_use_console_and_report_faults() {
    let p = Project::new();
    p.write(
        "main.ubi",
        r#"export fn main(args: List<string>, console: Console) -> Result<string, HostError> effects(console) {
    consoleLog(console, "first")?;
    if (length(args) == 1) { return Result.Err(HostError.Failure("no " + join(args, ""))); };
    if (length(args) == 2) { consoleLog(console, toString(1 / 0))?; };
    Result.Ok("last")
}"#,
    );
    both(&p);
    same(&p, &[], 0, "first\nlast\n", Some(""));
    same(&p, &["disk"], 1, "first\n", Some("no disk\n"));
    same(&p, &["a", "b"], 1, "first\n", None);
}

#[test]
fn bundled_programs_keep_explicit_file_grants() {
    let p = Project::new();
    p.write("main.ubi", include_str!("../examples/node-free/report.ubi"));
    p.write("notes.txt", "note");
    both(&p);
    let grants = [
        "--read-file",
        "input=notes.txt",
        "--create-file",
        "output=out.txt",
    ];
    let mut args = vec!["Title"];
    args.extend(grants);
    same(&p, &args, 0, "Created report\n", Some(""));
    assert_eq!(
        fs::read_to_string(p.0.join("out.txt")).unwrap(),
        "Title\n\nnote"
    );
    same(&p, &["Title"], 1, "", None);
    same(&p, &[], 2, "", None);
    same(&p, &["Title", "--read-file", "bad"], 2, "", None);
    same(&p, &["Title", "--other", "x=y"], 2, "", None);
}

#[test]
fn standalone_cli_packages_keep_the_entry_rules() {
    let p = Project::new();
    p.write("main.ubi", "export fn main(count: int) -> int { count }");
    let refused = p.alone(&PACKAGE);
    assert_eq!(refused.status.code(), Some(1));
    assert!(text(&refused.stderr).contains("UBI0091"));
    assert!(!Path::new(&p.0.join(".ubi-dist")).exists());
    for args in [
        &[
            "package",
            "main.ubi",
            "--target",
            "cli",
            "--backend",
            "native",
        ][..],
        &[
            "package",
            "main.ubi",
            "--target",
            "cli",
            "--standalone",
            "--backend",
            "rust",
        ],
        &[
            "package",
            "main.ubi",
            "--target",
            "desktop",
            "--backend",
            "native",
        ],
    ] {
        assert_eq!(p.alone(args).status.code(), Some(2), "{args:?}");
    }
}
