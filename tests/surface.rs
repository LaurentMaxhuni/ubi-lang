use ubi_lang::Compiler;

fn check(source: &str, valid: bool) {
    let mut c = Compiler::new();
    c.add_source("main.ubi", source).unwrap();
    let report = c.check();
    assert_eq!(
        report.diagnostics.is_empty(),
        valid,
        "{:?}",
        report.diagnostics
    );
    if valid {
        assert_eq!(
            c.runtime()
                .unwrap()
                .invoke("main.ubi", "main", &[])
                .unwrap(),
            true
        );
    }
}

#[test]
fn interpolation_expressions() {
    check(
        r#"export fn main() bool { let x = 4; f"π {(x * 2)} {(max(x, 6))}" == "π 8 6" }"#,
        true,
    );
    check(r#"export fn main() string { f"{(1 + )}" }"#, false);
}
