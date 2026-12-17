//! Public conformance cases for SPEC §30. Check each backend against fixed results.
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ubi-rust-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn ubi(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }

    fn run(&self, command: &str, args: &[&str]) {
        success(
            Command::new(command)
                .current_dir(&self.0)
                .args(args)
                .output()
                .unwrap(),
        );
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn success(output: Output) {
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn rust_and_javascript_obey_scalar_and_fault_contracts() {
    let p = Project::new("scalar");
    fs::write(
        p.0.join("control.ubi"),
        include_str!("../examples/core/control.ubi"),
    )
    .unwrap();
    fs::write(
        p.0.join("main.ubi"),
        [
            r#"import { factorial, branch } from "./control.ubi";
        export fn score(n: int) -> int {
            let mut i = 0;
            let mut total = 0;
            while (i < n) {
                i = i + 1;
                if (i == 2) { continue; };
                if (i == 4) { break; };
                total = total + factorial(i);
            }
            total + branch(true)
        }
        export fn label(s: string) -> string { s + "💧" + s }
        export fn half(n: float) -> float { n / 2.0 }
        export fn depth(n: int) -> int { if (n == 0) { 0 } else { depth(n - 1) } }
        export fn exhaust() -> int { let mut n = 0; while (n < 1000000) { n = n + 1; } n }
        "#,
            include_str!("../examples/core/arithmetic.ubi"),
            include_str!("../examples/core/short-circuit.ubi"),
            include_str!("../examples/faults/overflow.ubi"),
            include_str!("../examples/faults/evaluation-order.ubi"),
        ]
        .join("\n"),
    )
    .unwrap();
    success(p.ubi(&["build", "main.ubi"]));
    success(p.ubi(&[
        "build",
        "main.ubi",
        "--backend",
        "rust",
        "--out-dir",
        "native",
    ]));

    let mut js = String::from(
        "import * as u from './.ubi-build/main.mjs'; import assert from 'node:assert/strict';\n",
    );
    let mut rust = String::from("#[path=\"native/ubi.rs\"] mod u; fn main() {\n");
    for (call, code) in [
        ("addition()", "UBI-R0001"),
        ("subtraction()", "UBI-R0001"),
        ("multiplication()", "UBI-R0001"),
        ("negation()", "UBI-R0001"),
        ("division()", "UBI-R0001"),
        ("arguments()", "UBI-R0002"),
        ("operands()", "UBI-R0002"),
        ("depth(32)", "UBI-R0005"),
        ("exhaust()", "UBI-R0005"),
    ] {
        js.push_str(&format!(
            "assert.throws(() => u.{call}, {{code: '{code}'}});\n"
        ));
        rust.push_str(&format!("let e = u::ubi_{call}.err().unwrap(); assert_eq!(e.code, \"{code}\"); assert!(!e.message.is_empty());\n"));
    }
    for (call, expected) in [
        ("score(8)", "14"),
        ("half(3.0)", "1.5"),
        ("depth(31)", "0"),
        ("evaluate()", "-15"),
        ("minimum()", "-2147483648"),
        ("minimumRemainder()", "0"),
        ("run()", "true"),
        ("selectedBranch()", "8"),
    ] {
        js.push_str(&format!("assert.equal(u.{call}, {expected});\n"));
        rust.push_str(&format!(
            "assert_eq!(u::ubi_{call}.ok().unwrap(), {expected});\n"
        ));
    }
    js.push_str("assert.equal(u.label('λ'), 'λ💧λ');");
    rust.push_str(r#"assert_eq!(u::ubi_label("λ".into()).ok().unwrap(), "λ💧λ"); }"#);
    fs::write(p.0.join("verify.mjs"), js).unwrap();
    fs::write(p.0.join("verify.rs"), rust).unwrap();
    p.run("node", &["verify.mjs"]);
    let executable = format!("verify{}", std::env::consts::EXE_SUFFIX);
    p.run(
        "rustc",
        &["--edition=2021", "-O", "verify.rs", "-o", &executable],
    );
    success(Command::new(p.0.join(executable)).output().unwrap());
}

#[test]
fn rust_rejection_precedes_writes_and_preserves_source_diagnostics() {
    let p = Project::new("reject");
    for (source, code) in [
        (
            "fn unused() -> string { toString(42) } export fn main() -> int { 1 }",
            "UBI0091",
        ),
        ("export fn main() -> int { missing }", "UBI0010"),
    ] {
        fs::write(p.0.join("main.ubi"), source).unwrap();
        let out = p.ubi(&["build", "main.ubi", "--backend", "rust", "--json"]);
        assert!(!out.status.success());
        assert!(
            String::from_utf8_lossy(&out.stdout).contains(code),
            "{out:?}"
        );
        assert!(!p.0.join(".ubi-build").exists());
    }
    fs::write(p.0.join("main.ubi"), "export fn main() -> int { 42 }").unwrap();
    for args in [
        ["build", "main.ubi", "--backend", "invalid"],
        ["check", "main.ubi", "--backend", "rust"],
    ] {
        assert!(!p.ubi(&args).status.success());
    }
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    assert!(p.0.join(".ubi-build/ubi.rs").is_file());
    assert!(!p.0.join(".ubi-build/main.mjs").exists());
}
