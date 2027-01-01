use ubi_lang::Compiler;

#[test]
fn arity() {
    check(
        "fn inc(n: int) -> int { n + 1 } export fn f() -> int { inc() }",
        &["inc expects 1 argument, found 0"],
    );
}

#[test]
fn unknown_variants() {
    check(
        "enum E { A } fn f() -> E { E.B } fn g() -> E { E.C(1) } fn h(e: E) -> int { match (e) { E.D => 1, _ => 2 } }",
        &["Unknown enum variant B", "Unknown enum variant C", "Unknown enum pattern variant D"],
    );
}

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
        &[
            "Duplicate field x in record R",
            "Unknown field y in record R",
        ],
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

#[test]
fn misspelled_names_suggest_the_closest_one() {
    check(
        "fn total() -> int { 1 } export fn main() -> int { totla() }",
        &["Unknown name: totla. Did you mean `total`?"],
    );
    check(
        "export fn main() -> int { let mut count = 1; cuont = 2; lenght([count]) }",
        &[
            "Unknown name: cuont. Did you mean `count`?",
            "Unknown name: lenght. Did you mean `length`?",
        ],
    );
    check(
        "export fn main() -> int { let total = 1; giraffe + tx }",
        &["Unknown name: giraffe", "Unknown name: tx"],
    );
}

#[test]
fn misspelled_fields_suggest_the_closest_one() {
    let record = "record User { name: string, age: int }";
    check(
        &format!("{record} export fn f(u: User) -> string {{ u.nmae }}"),
        &["Record has no field named nmae. Did you mean `name`?"],
    );
    check(
        &format!("{record} export fn f() -> User {{ User {{ nmae: \"a\", age: 1 }} }}"),
        &["Unknown field nmae in record User. Did you mean `name`?"],
    );
}

#[test]
fn a_match_names_the_cases_it_misses() {
    let types = "enum Light { Red, Yellow, Green } enum Shape { Dot, Box(int, Light) }";
    for (subject, arms, hint) in [
        (
            "Light.Red",
            "Light.Red => 1",
            "Missing: Light.Green, Light.Yellow",
        ),
        (
            "Light.Red",
            "Light.Red => 1, Light.Green => 2",
            "Missing: Light.Yellow",
        ),
        (
            "Light.Red",
            "Light.Red => 1, Light.Green => 2, Light.Yellow if (false) => 3",
            "Missing: Light.Yellow",
        ),
        (
            "Option.Some(1)",
            "Option.Some(_) => 1",
            "Missing: Option.None",
        ),
        (
            "Option.Some(1)",
            "Option.Some(1) => 1",
            "Missing: Option.Some(_), Option.None",
        ),
        ("5", "1 => 1", "Add a `_` case"),
        ("true", "true => 1", "Missing: false"),
        (
            "(true, 1)",
            "(true, _) => 1, (_, 1) => 2",
            "Missing: (false, _)",
        ),
        (
            "Shape.Dot",
            "Shape.Dot => 1, Shape.Box(1, _) => 2, Shape.Box(_, Light.Red) => 3",
            "Missing: Shape.Box(_, Light.Green), Shape.Box(_, Light.Yellow)",
        ),
    ] {
        check(
            &format!("{types} export fn main() -> int {{ match ({subject}) {{ {arms} }} }}"),
            &[&format!("Match patterns are not exhaustive. {hint}")],
        );
    }
}

#[test]
fn a_long_list_of_missing_cases_is_cut() {
    let cases: Vec<_> = (10..30).map(|n| format!("C{n}")).collect();
    let shown: Vec<_> = (11..21).map(|n| format!("E.C{n}")).collect();
    check(
        &format!(
            "enum E {{ {} }} export fn f(e: E) -> int {{ match (e) {{ E.C10 => 1 }} }}",
            cases.join(", ")
        ),
        &[&format!(
            "Match patterns are not exhaustive. Missing: {} and more",
            shown.join(", ")
        )],
    );
}
