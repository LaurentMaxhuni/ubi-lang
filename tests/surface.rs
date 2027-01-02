use ubi_lang::Compiler;

#[test]
fn tuple_swap() {
    check(
        "export fn main() bool { let mut a=1; let mut b=2; (a,b)=(b,a); a==2 && b==1 }",
        true,
    );
    check("fn f() int { let mut a=1; (a,a)=(1,2); a }", false);
    check("fn f() int { let a=1; let mut b=2; (a,b)=(b,a); a }", false);
}

#[test]
fn lazy_fallback() {
    check(
        r#"export fn main() bool { let n = parseInt("x") ?? parseInt("2") ?? 3; n == 2 && (Option.Some(0) ?? 1 / 0) == 0 }"#,
        true,
    );
    check("fn f() int { 1 ?? 2 }", false);
}

#[test]
fn comprehension() {
    check(
        "export fn main() bool { let k = 3; [for n: int in [1,2,3] if n > 1 => n*k] == [6,9] }",
        true,
    );
    check(
        "export fn main() bool { [for n: int in [1] if n => n] == [1] }",
        false,
    );
}

#[test]
fn named_calls() {
    check("fn sub(a: int, b: int = 2, c: int = 3) int { a-b-c } export fn main() bool { sub(c: 1, a: 9) == 6 && sub(9, b: 1) == 5 }",true);
    check("fn f(n: int) int { n } fn g() int { f(1,n: 2) }", false);
    check("fn f(n: int) int { n } fn g() int { f(k: 1) }", false);
}

#[test]
fn scalar_defaults() {
    check(
        r#"fn repeat(n: int, by: int = 2) int { n * by } export fn main() bool { repeat(3) == 6 && repeat(3, 4) == 12 }"#,
        true,
    );
    check("fn bad(x: int = true) int { x }", false);
    check("fn bad(x: int = 0, y: int) int { y }", false);
}

#[test]
fn loop_ranges() {
    check("export fn main() bool { let mut s=0; for (i in 1..4) { s=s+i; } for (j in 2..=3) { s=s+j; } s==11 }",true);
}

#[test]
fn compound() {
    check(
        "export fn main() bool { let mut a=4; a+=2; a*=3; a-=4; a/=2; a==7 }",
        true,
    );
    check("fn f() int { let a=1; a+=2; a }", false);
}

#[test]
fn inferred_items() {
    check(
        r#"export fn main() bool { let xs=["a","abc"]; let ns=[for x in xs if length(x)>1 => length(x)]; ns==[3] }"#,
        true,
    );
}

#[test]
fn expression_defaults() {
    check(
        "fn f(a:int=2*3+1,b:bool=!false) bool { a==7 && b } export fn main() bool { f() }",
        true,
    );
    check("fn f(a:int=1+true) int { a }", false);
}

#[test]
fn record_fields() {
    check(
        "record P { x:int, y:int } export fn main() bool { let {x,y:z}=P{x:3,y:4}; x+z==7 }",
        true,
    );
    check("fn f() int { let {x}=1; x }", false);
}

#[test]
fn pipes() {
    check("fn twice(x:int) int { x*2 } fn inc(x:int) int { x+1 } export fn main() bool { let n=1+2 |> twice |> inc; n==7 }",true);
}

#[test]
fn refinement_literals_and_constraints() {
    let mut compiler = Compiler::new();
    compiler
        .add_source(
            "age.ubi",
            "export type Age = int where 0 <= value && value <= 150",
        )
        .unwrap();
    compiler
        .add_source(
            "main.ubi",
            r#"import { Age } from "./age.ubi";
        export fn main() -> Age { Age { value: -5 } }"#,
        )
        .unwrap();
    assert!(compiler
        .check()
        .diagnostics
        .iter()
        .any(|d| d.code == "UBI0020" && d.message.contains("Age value must be between 0 and 150")));
    check("type Small = int where -4 < value && value < 2\nexport fn main() bool { Small { value: -3 }.value == -3 }",true);
    check(
        "type Name = string where length(value) >= 3\nfn bad() Name { Name { value: \"a💧\" } }",
        false,
    );
    for predicate in [
        "value > 0 && value < 1",
        "value > 2147483647",
        "value < -2147483648",
        "value >= 1 || value < 0",
        "length(value) > 0",
        "other > 0",
        "1 < 2",
    ] {
        check(&format!("type Bad = int where {predicate}"), false);
    }
    for body in [
        "fn bad(n: int) Age { Age { value: n } }",
        "fn bad(x: Age) Age { Age { ...x, value: -1 } }",
        "fn bad() Option<Age> { refine(true) }",
        "fn bad() Option<int> { refine(2) }",
        "fn bad() Age { 3 }",
        "fn bad() Age { Other { value: 1 } }",
    ] {
        check(
            &format!("type Age = int where value >= 0\ntype Other = int where value >= 0\n{body}"),
            false,
        );
    }
}

#[test]
fn list_inference_from_later_elements() {
    check(
        r#"export fn main() bool {
            let rows = [[], [], [1], []];
            let ops = [x => x + 1, (x: int) => x * 2];
            rows == [[], [], [1], []] && ops.map(f => f(3)) == [4, 6]
        }"#,
        true,
    );
    check("fn bad() int { let xs = [[], []]; 0 }", false);
    check("fn bad() int { let xs = [[], [1], [true]]; 0 }", false);
    check(
        "fn bad() int { let fs = [x => true, (x: int) => x]; 0 }",
        false,
    );
}

#[test]
fn inferred_arrow_parameters() {
    let source = r#"
        record User { name: string, active: bool }
        fn apply<T>(callback: fn(T) -> T, value: T) -> T { callback(value) }
        fn transform<T, U>(value: T, callback: fn(T) -> U) -> U { callback(value) }
        fn add(n: int) -> fn(int) -> int { x => n + x }
        export fn main() bool {
            let users = [User { name: "Jo", active: true }, User { name: "Li", active: false }];
            let names = users.filter(user => user.active).map(user => user.name).join(", ");
            let twice: fn(int) -> int = (x) => { return x * 2; };
            let xs = [1, 2];
            let flag = true;
            let ys = [for i in xs if flag => i];
            let text = ys.fold("", (s, n: int) => s + n.toString());
            let label = transform(42, n => n.toString());
            names == "Jo" && text == "12" && twice(3) == 6 && label == "42" &&
            apply(x => x + 1, 3) == 4 && add(2)(3) == 5 &&
            [for i in xs => i] == xs && [for i in xs if i > 1 => i] == [2]
        }"#;
    check(source, true);
    let formatted = ubi_lang::format_source(source).unwrap();
    check(&formatted, true);
    assert_eq!(formatted, ubi_lang::format_source(&formatted).unwrap());
    check("fn bad() int { [1].filter(x => x + 1).length() }", false);
    check("fn bad() int { [1].fold(0, (a, a) => a) }", false);
    check("fn bad() int { [1].fold(0, a => a) }", false);
    check("fn bad() int { [1].map((x, y) => x).length() }", false);
    let mut c = Compiler::new();
    c.add_source("main.ubi", "fn bad() int { let f = x => x; f(1) }")
        .unwrap();
    assert!(c.check().diagnostics.iter().any(|d| d
        .message
        .contains("Cannot infer type of closure parameter x")));
}

#[test]
fn chained_calls() {
    let source = r#"
        enum Choice { adjust(int) }
        record Ops { map: fn(int) -> int, run: fn(int) -> int }
        fn adjust(n: int, by: int = 2, offset: int = 1) int { n * by + offset }
        export fn main() bool {
            let ops = Ops { map: (n: int) => n + 1, run: (n: int) => n * 3 };
            let result = [1, 2, 3]
                .filter((n: int) => n > 1)
                .map((n: int) => n.adjust(offset: 0))
                .fold(0, (sum: int, n: int) => sum + n);
            let choice = Choice.adjust(3);
            choice == Choice.adjust(3) && result == 10 && ops.run(4) == 12 && ops.map(3) == 4 && (ops.map)(3) == 4 &&
            "  hi  ".trim().asciiUpper() == "HI" && result.adjust() == 21
        }"#;
    check(source, true);
    let formatted = ubi_lang::format_source(source).unwrap();
    check(&formatted, true);
    assert!(formatted.contains("\n        .filter("));
    assert_eq!(formatted, ubi_lang::format_source(&formatted).unwrap());
    check("fn bad(xs: List<int>) int { xs.length(3) }", false);
    check("fn bad(x: string) int { x.unknown() }", false);
    check("fn bad(x: int) int { x.trim() }", false);
}

#[test]
fn callback_fields_win_over_functions_in_dot_calls() {
    check(
        r#"
        record Ops { map: fn(int) -> int, trim: fn(string) -> string, twice: fn(int) -> int, size: int }
        record Outer { filter: fn(int) -> Ops }
        record Plain { map: int }
        fn twice(n: int, by: int = 2) int { n * by }
        fn length2(p: Plain) int { p.map }
        fn ops() Ops {
            Ops { map: (n: int) => n + 1, trim: (s: string) => s + "!", twice: (n: int) => n * 100, size: 7 }
        }
        fn generic<T>(items: List<T>, f: fn(T) -> T) List<T> { items.map(f) }
        export fn main() bool {
            let o = ops();
            let outer = Outer { filter: (n: int) => Ops { ...ops(), size: n } };
            let listed = [1, 2].map(n => o.map(n)).map(n => o.twice(n));
            ops().map(1) == 2 && o.trim("hi") == "hi!" && o.twice(3) == 300 && 3.twice() == 6 &&
            twice(3) == 6 && outer.filter(4).map(5) == 6 && listed == [200, 300] &&
            o.size == 7 && Plain { map: 3 }.length2() == 3 &&
            generic([1], n => o.map(n)) == [2]
        }"#,
        true,
    );
    // A same-named field without a function type does not capture the call.
    check(
        "record P { length: int } fn bad(p: P) int { p.length() }",
        false,
    );
    // The field's own signature applies, not the function's.
    check(
        "record P { map: fn(int) -> int } fn bad(p: P) int { p.map(\"x\") }",
        false,
    );
    // Long chains must not recheck receivers exponentially.
    let chain = ".trim()".repeat(12);
    check(
        &format!("record R {{ trim: fn() -> string }} export fn main() bool {{ \" x \"{chain} == \"x\" }}"),
        true,
    );
}

#[test]
fn pipeline_arguments() {
    let formatted =
        ubi_lang::format_source(include_str!("../examples/foundations/main.ubi")).unwrap();
    assert!(formatted.contains(".filter("));
    assert_eq!(ubi_lang::format_source(&formatted).unwrap(), formatted);
    check(
        r#"
        fn add(n: int) -> fn(int) -> int { (x: int) => x + n }
        fn adjust(n: int, by: int = 2, offset: int = 1) int { n * by + offset }
        export fn main() bool {
            let n = 1 + 2 |> adjust(offset: 4) |> adjust(3, 0,);
            let sub = (x: int, y: int) => x - y;
            n == 30 && (5 |> sub(2)) == 3 && (2 |> adjust()) == 5 &&
            (3 |> add)(4) == 7 && (8 |> sub(1 |> adjust)) == 5
        }"#,
        true,
    );
    check(
        "fn f(x:int, y:int) int { x+y } fn bad() int { 1 |> f(x:2,y:3) }",
        false,
    );
    check("fn bad() int { 1 |> length(2) }", false);
    check("fn bad() int { 1 |> f(by: 2, 3) }", false);
    check(
        "fn bad() int { [1] |> map((s:string) => s) |> length }",
        false,
    );
}

#[test]
fn local_uses() {
    let mut c = Compiler::new();
    let s = "fn f() int { let mut x=1; x+=1; x } fn g() int { let x=2; x }";
    c.add_source("main.ubi", s).unwrap();
    assert_eq!(
        c.local_references("main.ubi", s.find('x').unwrap())
            .unwrap()
            .len(),
        3
    );
}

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
fn inferred_hints() {
    let mut c = Compiler::new();
    c.add_source("main.ubi", "fn f() int { let a=1; let b:int=a; b }")
        .unwrap();
    let hints = c.binding_hints("main.ubi");
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].1, "int");
}

#[test]
fn interpolation_expressions() {
    check(
        r#"export fn main() bool { let x = 4; f"π {(x * 2)} {(max(x, 6))}" == "π 8 6" }"#,
        true,
    );
    check(r#"export fn main() string { f"{(1 + )}" }"#, false);
}

#[test]
fn a_wrong_subject_is_one_error_without_hidden_names() {
    for (body, message) in [
        ("5 ?? 3", "The left side of `??` must be an Option"),
        (
            "try Option.Some(1) catch e { length(e) }",
            "`try ... catch` requires a Result",
        ),
        ("missing() ?? 3", "Unknown name: missing"),
        (
            "try missing() catch e { length(e) }",
            "Unknown name: missing",
        ),
        (
            "match (5) { Option.Some(n) => n, _ => 3 }",
            "Option pattern requires Option subject",
        ),
        (
            "match (5) { (a, b) => a + b }",
            "Tuple pattern requires a tuple of the same arity",
        ),
        (
            "for x in missing() { toString(x); } 1",
            "Unknown name: missing",
        ),
    ] {
        let mut compiler = ubi_lang::Compiler::new();
        compiler
            .add_source("main.ubi", format!("export fn main() -> int {{ {body} }}"))
            .unwrap();
        let errors = compiler.check().diagnostics;
        let messages: Vec<_> = errors.iter().map(|d| d.message.as_str()).collect();
        assert_eq!(messages, [message], "{body}");
    }
}

#[test]
fn interpolation_expressions_can_contain_strings() {
    for (value, expected) in [
        (r#"f"{(join(["a", "b"], ", "))}""#, r#""a, b""#),
        (r#"f"<{("}")}> {("{")} {{x}}""#, r#""<}> { {x}""#),
        (r#"f"{(join(["a", "b"], "\""))}\"""#, r#""a\"b\"""#),
        (r#"f"{("\\")}{("\u{7d}")}""#, r#""\\}""#),
        (r#"f"{(f"{(f"{("deep")}!")}?")}""#, r#""deep!?""#),
        (r#"f"{(if 1 < 2 { "yes" } else { "no" })}""#, r#""yes""#),
        (r#"f"{("a // b")}""#, r#""a // b""#),
        (r#"f"{(length("é"))} é {("é")}""#, r#""1 é é""#),
    ] {
        let source = format!("export fn main() -> bool {{\n    {value} == {expected}\n}}\n");
        check(&source, true);
        assert_eq!(ubi_lang::format_source(&source).unwrap(), source);
    }
}

#[test]
fn broken_interpolations_say_what_is_wrong() {
    let message = |body: &str| {
        let mut compiler = ubi_lang::Compiler::new();
        let source = format!("export fn main() -> string {{\n{body}\n}}");
        match compiler.add_source("main.ubi", source) {
            Err(error) => format!("{error:?}"),
            Ok(_) => format!("{:?}", compiler.check().diagnostics),
        }
    };
    for body in [
        r#"f"{name""#,
        r#"f"{(join(a, ", ")""#,
        r#"f"{("a}")""#,
        r#"f"{ {a} ""#,
    ] {
        let found = message(body);
        assert!(found.contains("Unclosed interpolation"), "{body}: {found}");
    }
    let found = message(r#"f"{join(a, ", ")}""#);
    assert!(found.contains("other expression in parentheses"), "{found}");
}

#[test]
fn hostile_interpolations_finish_quickly() {
    let started = std::time::Instant::now();
    for text in [
        "f\"{".repeat(50_000),
        "f\"{(".repeat(50_000),
        format!("f\"{}\"", "{ ".repeat(100_000)),
        format!("{}1{}", "f\"{(".repeat(5_000), ")}\"".repeat(5_000)),
    ] {
        let mut compiler = ubi_lang::Compiler::new();
        let _ = compiler.add_source(
            "main.ubi",
            format!("export fn main() -> string {{ {text} }}"),
        );
        assert!(!compiler.check().diagnostics.is_empty());
    }
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
}
