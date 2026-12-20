use ubi_lang::Compiler;

#[test]
fn field_access() {
    check(
        "record R { x: int } export fn f(r: R) -> int { r.foo } export fn g(i: int) -> int { i.bar }",
        &["Record has no field named foo", "Field bar requires a record receiver"],
    );
}

#[test]
fn missing_fields() {
    check(
        "record R { z: int, x: int, a: int } export fn f() -> R { R { x: 1 } }",
        &["Missing fields in R: a, z"],
    );
}

#[test]
fn field_errors() {
    check(
        "record R { x: int } export fn f() -> R { R { x: 1, x: 2, y: 3 } }",
        &["Duplicate field x in record R", "Unknown field y in record R"],
    );
}

fn check(source: &str, expected: &[&str]) {
    let mut compiler = Compiler::new();
    compiler.add_source("main.ubi", source).unwrap();
    let report = compiler.check();
    for message in expected {
        assert!(
            report.diagnostics.iter().any(|d| d.message == *message),
            "Missing {message} in {:?}",
            report.diagnostics
        );
    }
}
