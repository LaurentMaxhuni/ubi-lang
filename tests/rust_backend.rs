//! Public conformance cases for SPEC §§30–33. Check each backend against fixed results.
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

    fn verify_rust(&self, rust: &str) {
        fs::write(self.0.join("verify.rs"), rust).unwrap();
        let executable = format!("verify{}", std::env::consts::EXE_SUFFIX);
        self.run(
            "rustc",
            &["--edition=2021", "-O", "verify.rs", "-o", &executable],
        );
        success(Command::new(self.0.join(executable)).output().unwrap());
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
fn refinement_boundaries() {
    use serde_json::json;
    let p = Project::new("refinements");
    let source = include_str!("../examples/refinements.ubi");
    let mut compiler = ubi_lang::Compiler::new();
    compiler.add_source("main.ubi", source).unwrap();
    let rt = compiler.runtime().unwrap();
    let valid = json!({"name":{"value":"A💧B"},"age":{"value":150}});
    let invalid = json!({"name":{"value":"A💧B"},"age":{"value":151}});
    let none = json!({"tag":"None"});
    let some = json!({"tag":"Some","value":valid});
    assert!(rt
        .invoke("main.ubi", "years", &[json!({"value":151})])
        .is_err());
    assert_eq!(
        rt.invoke("main.ubi", "years", &[json!({"value":0})])
            .unwrap(),
        json!(0)
    );
    assert_eq!(
        rt.invoke("main.ubi", "profile", &[json!("A💧B"), json!(150)])
            .unwrap(),
        some
    );
    assert_eq!(
        rt.invoke("main.ubi", "profile", &[json!("A💧"), json!(0)])
            .unwrap(),
        none
    );
    assert_eq!(
        rt.invoke("main.ubi", "profile", &[json!("Ada"), json!(-1)])
            .unwrap(),
        none
    );
    assert_eq!(
        rt.invoke("main.ubi", "readProfile", &[json!(invalid.to_string())])
            .unwrap(),
        none
    );
    let formatted = ubi_lang::format_source(source).unwrap();
    fs::write(p.0.join("main.ubi"), formatted).unwrap();
    success(p.ubi(&["build", "main.ubi"]));
    fs::write(
        p.0.join("check.mjs"),
        r#"
import assert from "node:assert/strict";
import {profile, readProfile, years} from "./.ubi-build/main.mjs";
assert.throws(() => years('{"value":-1}'));
assert.equal(years('{"value":150}'),150);
const value = {name:{value:"A💧B"},age:{value:150}};
assert.deepEqual(profile("A💧B",150),{tag:"Some",value});
assert.equal(profile("A💧",1).tag,"None");
assert.equal(profile("Ada",151).tag,"None");
assert.equal(readProfile(JSON.stringify(value)).tag,"Some");
value.age.value=-1;
assert.equal(readProfile(JSON.stringify(value)).tag,"None");
"#,
    )
    .unwrap();
    p.run("node", &["check.mjs"]);
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    p.verify_rust(r##"
#[path=".ubi-build/ubi.rs"] mod api;
fn main() {
    assert!(api::ubi_profile("A💧B".into(),150).unwrap().is_some());
    assert!(api::ubi_profile("A💧".into(),0).unwrap().is_none());
    assert!(api::ubi_profile("Ada".into(),-1).unwrap().is_none());
    assert!(api::U0_Age::try_new(151).is_none());
    assert_eq!(api::ubi_years(api::U0_Age::try_new(150).unwrap()).unwrap(),150);
    assert!(api::ubi_readProfile(r#"{"name":{"value":"Ada"},"age":{"value":0}}"#.into()).unwrap().is_some());
    assert!(api::ubi_readProfile(r#"{"name":{"value":"Ada"},"age":{"value":151}}"#.into()).unwrap().is_none());
}
"##);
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
        export fn clipped() -> string { replace(slice("λ💧aba", 1, 99), "a", "!") }
        export fn firstMatch() -> int { indexOf("💧λaaa", "aa") }
        export fn overlappingMatch() -> int { lastIndexOf("💧λaaa", "aa") }
        export fn emptyNeedle() -> int { lastIndexOf("💧λ", "") }
        export fn missingNeedle() -> int { lastIndexOf("💧λ", "x") }
        export fn leapCentury() -> int { daysInMonth(2000, 2) }
        export fn commonCentury() -> int { daysInMonth(1900, 2) }
        export fn mapEquality() -> bool {
            let empty: Map<string, int> = mapEmpty();
            let a = mapSet(mapSet(empty, "a", 1), "b", 2);
            let b = mapSet(mapRemove(a, "a"), "a", 1);
            a == b && a != mapSet(b, "a", 9) && a != mapRemove(b, "b")
                && join(mapKeys(a), "") == "ab" && join(mapKeys(b), "") == "ba"
                && [a] == [b]
        }
        export fn number(s: string) -> Option<float> { parseFloat(s) }
        export fn integer(n: float) -> Option<int> { toInt(n) }
        export fn bounds(x: float) -> float { clamp(max(min(x, 8.0), -2.0), 0.0, 5.0) }
        export fn badBounds() -> float { clamp(0.0, 2.0, 1.0) }
        export fn power(x: float) -> float { pow(1.0, x) }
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
        ("badBounds()", "UBI-R0003"),
        ("addition()", "UBI-R0001"),
        ("subtraction()", "UBI-R0001"),
        ("multiplication()", "UBI-R0001"),
        ("negation()", "UBI-R0001"),
        ("division()", "UBI-R0001"),
        ("arguments()", "UBI-R0002"),
        ("operands()", "UBI-R0002"),
        ("depth(1000)", "UBI-R0005"),
    ] {
        js.push_str(&format!(
            "assert.throws(() => u.{call}, {{code: '{code}'}});\n"
        ));
        rust.push_str(&format!("let e = u::ubi_{call}.err().unwrap(); assert_eq!(e.code, \"{code}\"); assert!(!e.message.is_empty());\n"));
    }
    for (call, expected) in [
        ("bounds(9.0)", "5.0"),
        ("firstMatch()", "2"),
        ("overlappingMatch()", "3"),
        ("emptyNeedle()", "2"),
        ("missingNeedle()", "-1"),
        ("leapCentury()", "29"),
        ("commonCentury()", "28"),
        ("mapEquality()", "true"),
        ("score(8)", "14"),
        ("half(3.0)", "1.5"),
        ("depth(999)", "0"),
        ("exhaust()", "1000000"),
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
    rust.push_str(
        r#"
        assert_eq!(u::ubi_clipped().unwrap(), "💧!b!");
        assert_eq!(u::ubi_number("+1.2e2".into()).unwrap(), Some(120.0));
        for invalid in [".2", "1.", "1e999", "NaN"] {
            assert_eq!(u::ubi_number(invalid.into()).unwrap(), None);
        }
        assert_eq!(u::ubi_integer(-3.9).unwrap(), Some(-3));
        assert_eq!(u::ubi_integer(2147483648.0).unwrap(), None);
        assert!(u::ubi_bounds(f64::NAN).unwrap().is_nan());
        assert!(u::ubi_power(f64::INFINITY).unwrap().is_nan());
    "#,
    );
    js.push_str("assert.equal(u.label('λ'), 'λ💧λ');");
    rust.push_str(r#"assert_eq!(u::ubi_label("λ".into()).ok().unwrap(), "λ💧λ"); }"#);
    fs::write(p.0.join("verify.mjs"), js).unwrap();
    p.run("node", &["verify.mjs"]);
    p.verify_rust(&rust);
}

#[test]
fn option_dates_agree_across_interpreter_javascript_and_compiled_wasm() {
    let p = Project::new("option-dates");
    fs::write(
        p.0.join("main.ubi"),
        include_str!("fixtures/option_dates.ubi"),
    )
    .unwrap();
    fs::write(p.0.join("date.ubi"), include_str!("../std/date/lib.ubi")).unwrap();
    check_boolean_program(&p);
}

#[test]
fn json_decimals_round_like_parse_float_across_backends() {
    let p = Project::new("decimal-roundtrip");
    let samples = (1..=80)
        .map(|i| format!("\"{}e-{i}\"", 123456789123456781_i64 + 33 * i))
        .collect::<Vec<_>>()
        .join(",");
    let source = r#"
fn same(text: string) -> bool {
    let number: Option<float> = jsonDecode(text);
    number == parseFloat(text) && number != Option.None
}
export fn main() -> bool {
    allMatch([SAMPLES], same) &&
    allMatch(["-123456789123456946e-5", "1.7976931348623157e308", "5e-324"], same)
}"#;
    fs::write(p.0.join("main.ubi"), source.replace("SAMPLES", &samples)).unwrap();
    check_boolean_program(&p);
}

#[test]
fn comparable_constraints_across_backends() {
    let p = Project::new("comparable");
    fs::write(
        p.0.join("ordering.ubi"),
        r#"
export fn larger<T: Comparable>(a: T, b: T) -> T {
    if (a > b) { a } else { b }
}
export fn below<T: Comparable>(a: T, b: T) -> bool { a < b }
"#,
    )
    .unwrap();
    fs::write(
        p.0.join("main.ubi"),
        r#"
import { larger, below } from "./ordering.ubi";
record Bounds<T: Comparable> { low: T, high: T }
enum Edge<T: Comparable> { At(T) }
fn same<T: Equatable>(a: T, b: T) -> bool { a == b }
fn inside<T: Comparable>(x: T, bounds: Bounds<T>) -> bool {
    x >= bounds.low && (x <= bounds.high || same(x, bounds.high))
}
export fn main() -> bool {
    let bounds = Bounds { low: 2, high: 6 };
    let cmp: fn(float, float) -> bool = below;
    let upper = [2, 6, 3].fold(0, (a, b) => larger(a, b));
    let edge = Edge.At(larger(1.5, 2.5));
    inside(upper, bounds) && upper == 6 && cmp(1.5, 2.5) &&
    !cmp(0.0 / 0.0, 1.0) && !cmp(-0.0, 0.0) && edge == Edge.At(2.5)
}
"#,
    )
    .unwrap();
    check_boolean_program(&p);
}

#[test]
fn surface_syntax_runs_across_backends() {
    let p = Project::new("surface");
    fs::write(
        p.0.join("math.ubi"),
        "export fn scale(n: int, by: int = 2) int { n * by }",
    )
    .unwrap();
    fs::write(
        p.0.join("main.ubi"),
        r#"
import { scale } from "./math.ubi";
record User { name: string, active: bool }
fn transform<T, U>(value: T, callback: fn(T) -> U) -> U { callback(value) }
export fn main() bool {
    let mut a = 1;
    let mut b = 3;
    (a, b) = (b, a);
    let xs = [for x: int in [a,b] if x > 1 => scale(n: x)];
    let first = xs[0] ?? 1 / 0;
    let sum = [a, b, 2]
        |> filter((x: int) => x > b)
        |> map((x: int) => x |> scale(by: 3))
        |> fold(0, (total: int, x: int) => total + x);
    let chained = [a, b, 2]
        .filter(x => x > b)
        .map(x => x.scale(by: 3))
        .fold(0, (total, x) => total + x);
    let text = xs.fold("", (s, n) => s + n.toString());
    let plus: fn(int) -> int = n => { return n + b; };
    b = 5;
    let users = [User { name: "Jo", active: true }, User { name: "Li", active: false }];
    let names = users.filter(user => user.active).map(user => user.name).join(", ");
    let label = transform(42, n => n.toString());
    f"{(first + plus(0))}" == "7" && text == "6" && scale(by: 3, n: 2) == 6 &&
    sum == 15 && chained == sum && names == "Jo" && label == "42"
}"#,
    )
    .unwrap();
    check_boolean_program(&p);
}

#[test]
fn integer_negation_preserves_json_zero_across_backends() {
    let p = Project::new("signed-zero");
    fs::write(
        p.0.join("main.ubi"),
        include_str!("fixtures/signed_zero.ubi"),
    )
    .unwrap();
    check_boolean_program(&p);
}

#[test]
fn generic_results_preserve_integer_boundaries_across_backends() {
    let p = Project::new("generic-boundaries");
    fs::write(
        p.0.join("main.ubi"),
        r#"
fn require<T>(value: Option<T>) -> Result<T, string> {
    match (value) {
        Option.Some(x) => Result.Ok(x),
        Option.None => Result.Err("invalid")
    }
}
fn decode(s: string) -> Result<int, string> { require(parseInt(s)) }
export fn main() -> bool {
    let values = map(["-2147483648", "2147483647", "-2147483649", "2147483648", "1x"], decode);
    let bad: Result<int, string> = Result.Err("invalid");
    values == [Result.Ok(-2147483647 - 1), Result.Ok(2147483647), bad, bad, bad] &&
    require(Option.Some(["λ", "😀"])) == Result.Ok(["λ", "😀"])
}
"#,
    )
    .unwrap();
    check_boolean_program(&p);
}

#[test]
fn collection_predicates_and_slices_agree_across_backends() {
    let p = Project::new("predicates");
    fs::write(
        p.0.join("main.ubi"),
        r#"
fn positive(n: int) -> bool { n > 0 }
fn risky(n: int) -> bool { 10 / n > 0 }
fn merge<T>(a: List<T>, b: List<T>) -> List<T> { concatLists(a, b) }
export fn main() -> bool {
    let empty: List<int> = [];
    let input = [1, 2, 3, 4];
    let pivot = 2;
    let part = sliceList(input, -1, 2);
    let words: List<string> = concatLists([], ["λ", "😀"]);
    let suffix = "!";
    let labels = map(words, (s: string) => s + suffix);
    let saved = (n: int) => n > pivot;
    labels == ["λ!", "😀!"] && suffix == "!" &&
    fold(filter(input, saved), 1, (a: int, b: int) => a * b) == 12 &&
    anyMatch([1, 0], risky) && !allMatch([-1, 0], risky) &&
    allMatch(empty, positive) && !anyMatch(empty, positive) &&
    countWhere(input, (n: int) => n > pivot) == 2 &&
    findIndex(input, (n: int) => n > pivot) == 2 &&
    findIndex([1, 0], risky) == 0 && findIndex(empty, positive) == -1 &&
    findIndex([-1], positive) == -1 && countWhere(empty, positive) == 0 &&
    merge(part, sliceList(input, 2, 99)) == input && length(input) == 4 &&
    sliceList(input, 3, 1) == empty && sliceList(input, 0, -1) == empty &&
    sliceList(words, 1, 2) == ["😀"] && concatLists(input, []) == input
}
"#,
    )
    .unwrap();
    check_boolean_program(&p);
    for expression in [
        "anyMatch([1], (n: int) => n)",
        "allMatch([1], (n: string) => true)",
        "countWhere(1, positive)",
        "findIndex([1], false)",
        "sliceList([1], false, 2)",
        "concatLists([1], [true])",
    ] {
        fs::write(p.0.join("main.ubi"), format!("fn positive(n: int) -> bool {{ n > 0 }} export fn main() -> bool {{ let bad = {expression}; true }}")).unwrap();
        let out = p.ubi(&["check", "main.ubi"]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains("UBI0020"),
            "{expression}: {out:?}"
        );
    }
}

#[test]
fn filtered_sums_keep_overflow_without_a_work_limit() {
    let p = Project::new("reductions");
    fs::write(
        p.0.join("main.ubi"),
        r#"
export fn pipeline(xs: List<int>) -> int {
    let kept = filter(xs, (i: int) => i > 0);
    fold(kept, 0, (a: int, b: int) => a + b)
}
export fn negative(xs: List<int>) -> int {
    fold(filter(xs, (x: int) => x <= 0), 7, (a: int, b: int) => a + b)
}
export fn mixed(xs: List<int>) -> int {
    fold(filter(xs, (x: int) => x < 10), 0, (a: int, b: int) => a + b)
}
export fn twice(xs: List<int>) -> int {
    pipeline(xs) + pipeline(xs)
}
export fn direct(xs: List<int>) -> int {
    let mut n = 0;
    for (x in xs) {
        if (x > 0) { n = n + x; }
    }
    n
}
export fn main() -> bool {
    pipeline([]) == 0 && pipeline([1, 0, -3, 4]) == 5 &&
    negative([1, -3, -4, 0]) == 0 && direct([3, -4, 5]) == 8
}
"#,
    )
    .unwrap();
    check_boolean_program(&p);
    let source = fs::read_to_string(p.0.join(".ubi-build/ubi.rs")).unwrap();
    assert_eq!(source.matches("fn dispatch(").count(), 3);
    p.verify_rust(
        r#"#[path=".ubi-build/ubi.rs"] mod api;
fn main() {
    for f in [api::ubi_pipeline, api::ubi_direct] {
        for len in 0..=129 {
            let xs: Vec<i32> = (0..len).map(|i| i % 11 - 5).collect();
            assert_eq!(f(xs.clone()).unwrap(), xs.into_iter().filter(|x| *x > 0).sum::<i32>());
        }
        assert_eq!(f(vec![i32::MIN, 0, i32::MAX]).unwrap(), i32::MAX);
        assert_eq!(f(vec![i32::MAX, 1]).unwrap_err().code, "UBI-R0001");
        assert_eq!(f(vec![1 << 30; 64]).unwrap_err().code, "UBI-R0001");
        let mut large = vec![0; 97];
        large[31] = i32::MAX;
        assert_eq!(f(large).unwrap(), i32::MAX);
    }
    assert_eq!(api::ubi_twice(vec![1; 49999]).unwrap(), 99998);
    assert_eq!(api::ubi_negative(vec![i32::MIN, -8]).unwrap_err().code, "UBI-R0001");
    assert_eq!(api::ubi_mixed(vec![i32::MIN, -1, 1]).unwrap_err().code, "UBI-R0001");
    assert_eq!(api::ubi_pipeline(vec![1; 100000]).unwrap(), 100000);
    assert_eq!(api::ubi_pipeline(vec![i32::MAX; 200000]).unwrap_err().code, "UBI-R0001");
}"#,
    );
    // Exercise compile-time SIMD as well as the default runtime dispatch.
    let exe = format!("verify-cpu{}", std::env::consts::EXE_SUFFIX);
    p.run(
        "rustc",
        &[
            "--edition=2021",
            "-O",
            "-Ctarget-cpu=native",
            "verify.rs",
            "-o",
            &exe,
        ],
    );
    success(Command::new(p.0.join(exe)).output().unwrap());
}

#[test]
fn bounded_loops_preserve_faults_and_signed_remainders() {
    let p = Project::new("bounded-loop");
    fs::write(
        p.0.join("main.ubi"),
        r#"
export fn roll(seed: int) -> int {
    let mut a = seed;
    for (i in range(1, 100)) { a = (a * 17 - i) % 257; }
    a
}
export fn tooLarge() -> int {
    let mut a = 2;
    for (i in range(0, 4)) { a = (a * 2147483647) % 5; }
    a
}
export fn longLoop() -> int {
    let mut a = 1;
    for (i in range(0, 120000)) { a = (a * 2 + i) % 13; }
    a
}
export fn main() -> bool { roll(-3) == -153 }
"#,
    )
    .unwrap();
    check_boolean_program(&p);
    p.verify_rust(
        r#"#[path=".ubi-build/ubi.rs"] mod api;
fn main() {
    for seed in [-257, -256, -1, 0, 1, 256, 257] {
        assert_eq!(api::ubi_roll(seed).unwrap(), (1..100).fold(seed, |a,i| (a*17-i)%257));
    }
    for seed in [i32::MIN,i32::MAX] {
        assert_eq!(api::ubi_roll(seed).unwrap_err().code,"UBI-R0001");
    }
    assert_eq!(api::ubi_tooLarge().unwrap_err().code,"UBI-R0001");
    assert_eq!(api::ubi_longLoop().unwrap(), (0..120000).fold(1, |a,i| (a*2+i)%13));
}"#,
    );
}

#[test]
fn owned_operations_preserve_aliases_map_order_and_json_limits() {
    let p = Project::new("data");
    fs::write(
        p.0.join("main.ubi"),
        [
            include_str!("../examples/shared-core/data.ubi"),
            r#"
export fn replaceTwice(s: string) -> string { replace(s, s, s) }
export fn ordered(keys: List<int>) -> List<int> {
    let mut index: Map<int,int> = mapEmpty();
    for (k in keys) { index = mapSet(index, k, k); }
    mapKeys(index)
}
export fn main() -> bool {
    let xs = [3, 1, 3, 2];
    let s = "café λ";
    let lower = asciiUpper(s);
    sortNumbers(xs) == [1,2,3,3] && xs == [3,1,3,2] &&
    ordered(xs) == [3,1,2] && indexKeys(xs,1) == Option.Some(1) &&
    lower == "CAFé λ" && replaceTwice(s) == s &&
    decodeNumbers("[0,-42,99]") == Option.Some([0,-42,99]) &&
    encodeNumbers([0,-42,99]) == Option.Some("[0,-42,99]")
}
"#,
        ]
        .concat(),
    )
    .unwrap();
    check_boolean_program(&p);
    p.verify_rust(
        r##"#[path=".ubi-build/ubi.rs"] mod api;
fn main() {
    use api::{ubi_decodeNumbers as decode, ubi_encodeNumbers as encode, ubi_indexKeys as index};
    let mut xs = vec![i32::MIN, i32::MAX, 0];
    for p in 0..=9 {
        let n = 10i32.pow(p);
        xs.extend([n-1,n,n+1,1-n,-n,-n-1]);
    }
    let expected = format!("[{}]", xs.iter().map(i32::to_string).collect::<Vec<_>>().join(","));
    assert_eq!(encode(xs.clone()).unwrap().unwrap(), expected);
    assert_eq!(decode(expected).unwrap().unwrap(), xs);
    for bad in ["[01]", "[+1]", "[1,]", "[-]", "[1.5]", "[2147483648]", "[-2147483649]", "[1]x"] {
        assert_eq!(decode(bad.into()).unwrap(), None, "{bad}");
    }
    assert_eq!(decode(" [ -0, 1e2, 3.0 ] ".into()).unwrap(), Some(vec![0,100,3]));
    assert_eq!(decode("[]".into()).unwrap(), Some(vec![]));
    let max = encode(vec![1;99999]).unwrap().unwrap();
    assert_eq!(decode(max).unwrap().unwrap().len(),99999);
    assert!(encode(vec![1;100000]).unwrap().is_none());
    assert!(decode(format!("[{}0]", "0,".repeat(99999))).unwrap().is_none());
    assert_eq!(index(vec![2;166666], 3).unwrap(),None);
}"##,
    );
}

fn check_boolean_program(p: &Project) {
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    p.verify_rust(
        r#"#[path=".ubi-build/ubi.rs"] mod api;
fn main(){ assert!(api::ubi_main().unwrap()); }"#,
    );
    for engine in ["interpreter", "node"] {
        let result = p.ubi(&["run", "main.ubi", "--engine", engine]);
        assert_eq!(
            String::from_utf8_lossy(&result.stdout).trim(),
            "true",
            "{result:?}"
        );
        success(result);
    }
    if target_installed("wasm32-unknown-unknown") {
        success(p.ubi(&["build", "main.ubi", "--backend", "wasm"]));
        p.run("node",&["--input-type=module","-e",r#"
            import assert from 'node:assert/strict';
            import fs from 'node:fs';
            const {instance} = await WebAssembly.instantiate(fs.readFileSync('.ubi-build/ubi.wasm'));
            const {run,byte} = instance.exports;
            assert.equal(run(),4);
            assert.equal(Buffer.from([0,1,2,3].map(i=>byte(i))).toString(),"true");
        "#]);
    }
}

#[test]
fn rust_rejection_precedes_writes_and_preserves_source_diagnostics() {
    let p = Project::new("reject");
    for (backend, source, code) in [
        (
            "wasm",
            r#"export fn main(c: Console) -> Result<unit, HostError> effects(console) { consoleLog(c, "hi") }"#,
            "UBI0091",
        ),
        ("rust", "export fn main() -> int { missing }", "UBI0010"),
    ] {
        fs::write(p.0.join("main.ubi"), source).unwrap();
        let out = p.ubi(&["build", "main.ubi", "--backend", backend, "--json"]);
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

#[test]
fn library_examples_share_fixed_results_and_explicit_async_hosts() {
    let p = Project::new("examples");
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let mut rust = String::new();
    let mut assertions = String::new();
    let mut js = String::from("import assert from 'node:assert/strict';\n");
    fs::write(
        p.0.join("main.ubi"),
        r#"
        record Pair { key: string, value: int }
        export fn main() -> int {
            let mut original = Pair { key: "key", value: 5 };
            let snapshot = (key: string) => if (original.key == key) { original.value } else { 0 };
            original = Pair { ...original, value: 10 };
            let empty: Map<string, int> = mapEmpty();
            let before = mapSet(empty, original.key, snapshot("key"));
            let after = mapRemove(before, "key");
            let mut values: List<int> = [];
            for (i in range(1, 6)) { values = append(values, i); }
            let odds = filter(values, (x: int) => x % 2 == 1);
            let selected = find(odds, (x: int) => x > 1);
            if (mapHas(after, "key") || !mapHas(before, "key")) { return -1; };
            match (mapGet(before, "key")) {
                Option.Some(value) if (value == original.value) => -4,
                Option.Some(value) => match (selected) {
                    Option.Some(first) => 100 * value + 10 * first + length(odds),
                    Option.None => -2,
                },
                Option.None => -3,
            }
        }
    "#,
    )
    .unwrap();
    success(p.ubi(&["check", "main.ubi"]));
    for (i, (name, expected)) in [
        ("maps", r#""maps: apples, pears; total=8""#),
        (
            "constraints",
            r#""constraints: pear, apple, plum; pear=3, apple=2, plum=1; pear=true""#,
        ),
        ("generics", r#""generics: first=3""#),
        ("enums", r#""enums: rectangle=12, total=22""#),
        ("function-values", "28"),
        ("results", r#""result: 15""#),
        ("collections", "533"),
        ("async", ""),
    ]
    .iter()
    .enumerate()
    {
        let root = if *name == "collections" {
            p.0.clone()
        } else {
            examples.join(name)
        };
        let build = |backend| {
            success(p.ubi(&[
                "build",
                "main.ubi",
                "--root",
                root.to_str().unwrap(),
                "--backend",
                backend,
                "--out-dir",
                name,
            ]))
        };
        build("rust");
        if *name == "async" {
            rust.push_str("#[path=\"async/ubi.rs\"] mod api;\n");
            continue;
        }
        build("javascript");
        rust.push_str(&format!("#[path=\"{name}/ubi.rs\"] mod u{i};\n"));
        assertions.push_str(&format!(
            "assert_eq!(u{i}::ubi_main().unwrap(), {expected});\n"
        ));
        js.push_str(&format!(
            "import * as u{i} from './{name}/main.mjs'; assert.equal(u{i}.main(), {expected});\n"
        ));
    }
    fs::write(p.0.join("verify.mjs"), js).unwrap();
    p.run("node", &["verify.mjs"]);
    rust.push_str("fn main() {\n");
    rust.push_str(&assertions);
    rust.push_str(r#"
        use std::{rc::Rc, cell::RefCell, future::{Future,ready,poll_fn}, task::{Context,Poll,Waker}};
        let mut ctx = Context::from_waker(Waker::noop());
        let saved = Rc::new(RefCell::new(None));
        let state = saved.clone();
        let storage: api::Host = Rc::new(move |op,args| {
            assert_eq!(args[0], "message");
            let value = match op {
                "storageSetAsync" => { state.replace(Some(args[1].clone())); None }
                "storageGetAsync" => state.borrow().clone(),
                "storageRemoveAsync" => { state.take(); None }
                _ => panic!("unexpected storage call {op}"),
            };
            Box::pin(ready(Ok(value)))
        });
        let http: api::Host = Rc::new(|op,args| {
            assert_eq!(op, "httpGet");
            assert_eq!(args, ["https://example.test/message"]);
            let mut pending = true;
            Box::pin(poll_fn(move |cx| {
                if std::mem::take(&mut pending) {
                    cx.waker().wake_by_ref();
                    Poll::Pending
                } else { Poll::Ready(Ok(Some("hello".to_owned()))) }
            }))
        });
        let mut refresh = Box::pin(api::ubi_refresh(storage.clone(),http));
        assert!(refresh.as_mut().poll(&mut ctx).is_pending());
        assert!(saved.borrow().is_none());
        assert!(matches!(refresh.as_mut().poll(&mut ctx), Poll::Ready(Ok(Ok(s))) if s=="hello"));
        assert_eq!(saved.borrow().as_deref(), Some("hello"));
        assert!(matches!(Box::pin(api::ubi_clear(storage.clone())).as_mut().poll(&mut ctx), Poll::Ready(Ok(Ok(())))));
        assert!(saved.borrow().is_none());
        let fail: api::Host = Rc::new(|_,_| Box::pin(ready(Err(api::HostError::Failure("offline".into())))));
        assert!(matches!(Box::pin(api::ubi_refresh(storage,fail)).as_mut().poll(&mut ctx),
            Poll::Ready(Ok(Err(api::HostError::Failure(s)))) if s=="offline"));
        assert!(saved.borrow().is_none());
    }"#);
    p.verify_rust(&rust);
}

#[test]
fn platform_builds_require_a_concrete_scalar_main() {
    let p = Project::new("entry");
    for source in [
        "export fn other() -> int { 1 }",
        "fn main() -> int { 1 }",
        "export fn main(x: int) -> int { x }",
        "export fn main() -> List<int> { [1] }",
    ] {
        fs::write(p.0.join("main.ubi"), source).unwrap();
        success(p.ubi(&["check", "main.ubi"]));
        for backend in ["native", "wasm"] {
            let out = p.ubi(&["build", "main.ubi", "--backend", backend]);
            assert!(!out.status.success(), "{source} {backend}");
            assert!(!p.0.join(".ubi-build").exists());
        }
    }
}

fn target_installed(target: &str) -> bool {
    let output = Command::new("rustc")
        .args(["--print", "target-libdir", "--target", target])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    PathBuf::from(String::from_utf8(output.stdout).unwrap().trim()).is_dir()
}

#[test]
fn mobile_app_projects_are_opt_in_and_preserve_host_edits() {
    let p = Project::new("mobile-shell");
    fs::write(
        p.0.join("main.ubi"),
        include_str!("../examples/node-free/mobile.ubi"),
    )
    .unwrap();
    for flags in [
        vec!["--app"],
        vec!["--backend", "native", "--app"],
        vec!["--app", "--backend", "android", "--app"],
        vec!["--backend", "android", "--ui"],
        vec!["--backend", "native", "--app", "--ui"],
        vec!["--backend", "android", "--app", "--state-key", "book"],
        vec![
            "--backend",
            "ios",
            "--app",
            "--ui",
            "--state-key",
            "../book",
        ],
    ] {
        let mut args = vec!["build", "main.ubi"];
        args.extend(flags);
        assert!(!p.ubi(&args).status.success());
    }
    assert!(!p.0.join(".ubi-build").exists());
    for (backend, target, files) in [
        (
            "android",
            "aarch64-linux-android",
            &[
                "settings.gradle",
                "build.gradle",
                "src/main/AndroidManifest.xml",
                "CMakeLists.txt",
                "bridge.c",
                "src/main/java/dev/ubi/app/MainActivity.java",
            ][..],
        ),
        (
            "ios",
            "aarch64-apple-ios",
            &[
                "UbiApp.xcodeproj/project.pbxproj",
                "App.xcconfig",
                "UbiApp.swift",
            ][..],
        ),
    ] {
        if !target_installed(target) {
            continue;
        }
        let args = [
            "build",
            "main.ubi",
            "--app",
            "--backend",
            backend,
            "--out-dir",
            "apps",
        ];
        success(p.ubi(&args));
        let project = p.0.join("apps").join(backend);
        let archive = format!("libubi_{backend}.a");
        for path in files.iter().copied().chain(["ubi.h", archive.as_str()]) {
            assert!(project.join(path).metadata().unwrap().len() > 0, "{path}");
        }
        let edited = project.join(files[0]);
        fs::write(&edited, "edited").unwrap();
        assert!(!p.ubi(&args).status.success());
        assert_eq!(fs::read_to_string(edited).unwrap(), "edited");
    }
}

#[test]
fn compiled_mobile_ui_uses_the_view_contract_and_a_separate_abi() {
    let p = Project::new("mobile-ui");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ubi-ui");
    fs::write(p.0.join("main.ubi"), "export fn main() -> int { 1 }").unwrap();
    let error = p.ubi(&["build", "main.ubi", "--backend", "android", "--app", "--ui"]);
    assert!(!error.status.success());
    assert!(String::from_utf8_lossy(&error.stderr).contains("UBI0091"));
    assert!(!p.0.join(".ubi-build").exists());
    for (platform, triple, bridge) in [
        ("android", "aarch64-linux-android", "bridge.c"),
        ("ios", "aarch64-apple-ios", "UbiApp.swift"),
    ] {
        if !target_installed(triple) {
            continue;
        }
        success(p.ubi(&[
            "build",
            "examples/mobile.ubi",
            "--root",
            root.to_str().unwrap(),
            "--backend",
            platform,
            "--app",
            "--ui",
            "--state-key",
            "reading-v1",
            "--out-dir",
            "ui",
        ]));
        let dir = p.0.join("ui").join(platform);
        let host = if platform == "android" {
            "src/main/java/dev/ubi/app/MainActivity.java"
        } else {
            "UbiApp.swift"
        };
        let source = fs::read_to_string(dir.join(host)).unwrap();
        assert!(source.contains("\"reading-v1\"") && !source.contains("__UBI_STATE_KEY__"));
        let header = fs::read_to_string(dir.join("ubi.h")).unwrap();
        assert!(header.contains("ubi_ui_send") && !header.contains("ubi_run("));
        assert!(fs::read_to_string(dir.join(bridge))
            .unwrap()
            .contains("ubi_ui_send"));
        assert!(
            dir.join(format!("libubi_{platform}.a"))
                .metadata()
                .unwrap()
                .len()
                > 8
        );
    }
}

#[test]
fn mobile_profile_restricts_permissions_and_routes() {
    let p = Project::new("mobile-profile");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ubi-ui");
    for invalid in [
        r#"{"id":"dev.ubi.tasks","actions":{"x":"http://example.org/path"}}"#,
        r#"{"id":"dev.ubi.tasks","actions":{"x":"https://user:password@example.org/"}}"#,
        r#"{"id":"dev.ubi.tasks","routes":{"x":"bad\"key"}}"#,
        r#"{"id":"dev.ubi.tasks","actions":{"x":"unknown"}}"#,
        r#"{"id":"1.app"}"#,
    ] {
        fs::write(p.0.join("profile.json"), invalid).unwrap();
        let out = p.ubi(&[
            "build",
            "main.ubi",
            "--backend",
            "android",
            "--app",
            "--ui",
            "--mobile-config",
            "profile.json",
        ]);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("Invalid mobile"));
    }
    fs::write(
        p.0.join("profile.json"),
        include_str!("../ubi-ui/examples/tasks.json"),
    )
    .unwrap();
    let missing = p.ubi(&[
        "build",
        "main.ubi",
        "--backend",
        "android",
        "--app",
        "--ui",
        "--mobile-config",
        "profile.json",
    ]);
    assert!(String::from_utf8_lossy(&missing.stderr).contains("restoreAuto requires --state-key"));
    for (platform, triple) in [
        ("android", "aarch64-linux-android"),
        ("ios", "aarch64-apple-ios"),
    ] {
        if !target_installed(triple) {
            continue;
        }
        success(p.ubi(&[
            "build",
            "examples/tasks-mobile.ubi",
            "--root",
            root.to_str().unwrap(),
            "--backend",
            platform,
            "--app",
            "--ui",
            "--mobile-config",
            "profile.json",
            "--state-key",
            "tasks-v1",
            "--out-dir",
            "tasks",
        ]));
        let dir = p.0.join("tasks").join(platform);
        let host = if platform == "android" {
            let manifest = fs::read_to_string(dir.join("src/main/AndroidManifest.xml")).unwrap();
            assert!(
                manifest.contains("android.permission.ACCESS_COARSE_LOCATION")
                    && manifest.contains("android.permission.INTERNET")
            );
            assert!(!manifest.contains("ACCESS_FINE_LOCATION"));
            assert!(manifest.contains("android.permission.BIND_JOB_SERVICE"));
            "src/main/java/dev/ubi/app/MainActivity.java"
        } else {
            assert!(fs::read_to_string(dir.join("Info.plist"))
                .unwrap()
                .contains("dev.ubi.tasks.snapshot"));
            "UbiApp.swift"
        };
        let source = fs::read_to_string(dir.join(host)).unwrap();
        assert!(source.contains("SnapshotJob") && source.contains("restoreAuto"));
        assert!(
            source.contains("pages-tab-tools")
                && source.contains("https://jsonplaceholder.typicode.com/todos/1")
        );
        assert!(!source.contains("// UBI_") && !source.contains("__UBI_"));
    }
}

#[test]
fn mobile_bridge_dispatches_only_registered_visible_controls() {
    run_ui_fixture(
        "reading",
        "examples/mobile.ubi",
        include_str!("fixtures/mobile_bridge.rs"),
    );
}

#[test]
fn mobile_tasks_validate_route_parameters_and_restore() {
    run_ui_fixture(
        "tasks",
        "examples/tasks-mobile.ubi",
        include_str!("fixtures/tasks_bridge.rs"),
    );
}

// Phone threads often have about 512 KiB of stack.
const ON_PHONE_THREAD: &str = "
fn on_phone_thread(test: fn()) {
    std::thread::Builder::new().stack_size(512 << 10).spawn(test).unwrap().join().unwrap();
}
";

#[test]
fn phone_programs_do_not_depend_on_the_caller_stack() {
    let p = Project::new("phone-stack");
    let mut compiler = ubi_lang::Compiler::new();
    compiler.add_source("main.ubi", heavy_frames(998)).unwrap();
    let (_, source) = compiler.rust_source("main.ubi", ubi_lang::RustTarget::Android);
    fs::write(p.0.join("ubi.rs"), source.unwrap()).unwrap();
    p.verify_rust(&format!(
        r#"#[path="ubi.rs"] mod api;
{ON_PHONE_THREAD}
fn main() {{
    on_phone_thread(|| {{
        assert_eq!(api::run(), 4);
        assert_eq!((0..4).map(|i| api::byte(i) as char).collect::<String>(), "2886");
    }});
}}"#
    ));
}

#[test]
fn phone_screens_do_not_depend_on_the_caller_stack() {
    let p = Project::new("phone-screen-stack");
    success(p.ubi(&["add", "@ubi/ui"]));
    let app = include_str!("../ubi-ui/examples/components/button.ubi")
        .replace("../../packages/ubi-ui/", "./ubi_modules/@ubi/ui/")
        .replace("-> int { 0 }", "-> int { heavy(200) }");
    let helper = heavy_frames(200);
    let helper = helper.split("export fn main").next().unwrap();
    let imports = app.rfind("import ").unwrap();
    let after = imports + app[imports..].find('\n').unwrap() + 1;
    fs::write(
        p.0.join("main.ubi"),
        [&app[..after], helper, &app[after..]].concat(),
    )
    .unwrap();
    let root = p.0.clone();
    build_and_run_ui(
        &p,
        &root,
        "main.ubi",
        &format!(
            r#"{ON_PHONE_THREAD}
fn main() {{
    on_phone_thread(|| unsafe {{
        let screen = ubi_ui_create();
        let reply = std::ffi::CStr::from_ptr(ubi_ui_send(screen, std::ptr::null(), 0));
        let reply: Value = serde_json::from_slice(reply.to_bytes()).unwrap();
        assert_eq!(reply["nodes"]["demo"]["text"], "Count: 492", "{{reply}}");
        ubi_ui_destroy(screen);
    }});
}}"#
        ),
    );
}

fn run_ui_fixture(name: &str, entry: &str, fixture: &str) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ubi-ui");
    build_and_run_ui(&Project::new(name), &root, entry, fixture);
}

fn build_and_run_ui(p: &Project, root: &std::path::Path, entry: &str, fixture: &str) {
    success(p.ubi(&[
        "build",
        entry,
        "--root",
        root.to_str().unwrap(),
        "--backend",
        "desktop",
        "--out-dir",
        "generated",
    ]));
    let dir = p.0.join("generated/desktop");
    let core = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ubi-ui/crates/ubi-ui-core");
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            r#"
        [workspace]
        [package]
        name = "mobile-bridge-test"
        version = "0.1.0"
        edition = "2021"
        [dependencies]
        serde = {{ version = "1", features = ["derive"] }}
        serde_json = "1"
        ubi-ui-core = {{ path = {core:?} }}
    "#
        ),
    )
    .unwrap();
    fs::write(
        dir.join("src/main.rs"),
        format!(
            "{}\n{fixture}",
            include_str!("../src/mobile/runtime.rs.in").replace(
                "include!(\"screen.rs\");",
                include_str!("../src/mobile/screen.rs")
            )
        ),
    )
    .unwrap();
    success(
        Command::new("cargo")
            .current_dir(dir)
            .args(["run", "--offline", "--quiet"])
            .output()
            .unwrap(),
    );
}

#[test]
fn mobile_builds_emit_static_archives_and_c_header() {
    use std::io::Read;

    let p = Project::new("mobile");
    fs::write(
        p.0.join("main.ubi"),
        r#"export fn main() -> string { "λ💧" }"#,
    )
    .unwrap();
    for (backend, target) in [
        ("android", "aarch64-linux-android"),
        ("ios", "aarch64-apple-ios"),
    ] {
        if !target_installed(target) {
            eprintln!("{target} missing; skipping {backend} archive");
            continue;
        }
        success(p.ubi(&[
            "build",
            "main.ubi",
            "--backend",
            backend,
            "--out-dir",
            backend,
        ]));
        let dir = p.0.join(backend);
        let mut archive = fs::File::open(dir.join(format!("libubi_{backend}.a"))).unwrap();
        let mut magic = [0u8; 8];
        archive.read_exact(&mut magic).unwrap();
        assert_eq!(&magic, b"!<arch>\n");
        assert!(archive.metadata().unwrap().len() > 8);
        let header = fs::read_to_string(dir.join("ubi.h")).unwrap();
        let words = header.split_whitespace().collect::<Vec<_>>();
        assert!(
            words.windows(2).any(|w| w == ["int32_t", "ubi_run(void);"]),
            "{header}"
        );
        assert!(
            words
                .windows(2)
                .any(|w| w[0] == "uint8_t" && w[1].starts_with("ubi_byte(uint32_t")),
            "{header}"
        );
    }
}

#[test]
fn aggregate_depth_is_checked_on_construction_and_at_export_boundaries() {
    let p = Project::new("aggregate-depth");
    let source = include_str!("fixtures/aggregate_depth.ubi");
    fs::write(p.0.join("main.ubi"), source).unwrap();
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    p.verify_rust(r#"
        #[path=".ubi-build/ubi.rs"] mod u;
        fn main() {
            let tree = u::ubi_tree(15).unwrap();
            assert_eq!(u::ubi_exactMap(), Ok(1));
            assert_eq!(u::ubi_ignore(tree.clone()), Ok(1));
            let invalid = u::U0_Node { v_children: vec![tree] };
            assert_eq!(u::ubi_ignore(invalid).unwrap_err().code, "UBI-R0005");
            assert_eq!(u::ubi_tree(16).unwrap_err().code, "UBI-R0005");
            for f in [u::ubi_throughMap, u::ubi_throughTuple, u::ubi_throughEnum, u::ubi_throughOption] {
                assert_eq!(f(14), Ok(1));
                assert_eq!(f(15).unwrap_err().code, "UBI-R0005");
            }
        }
    "#);
    for engine in ["interpreter", "node"] {
        success(p.ubi(&["run", "main.ubi", "--engine", engine]));
        let fault = p.ubi(&[
            "run",
            "main.ubi",
            "--engine",
            engine,
            "--function",
            "throughMap",
            "--args",
            "[15]",
        ]);
        assert!(
            !fault.status.success() && String::from_utf8_lossy(&fault.stderr).contains("UBI-R0005"),
            "{fault:?}"
        );
    }
}

#[test]
fn recursive_enums_preserve_json_and_depth() {
    let p = Project::new("recursive-enums");
    fs::write(
        p.0.join("main.ubi"),
        include_str!("fixtures/recursive_enum.ubi"),
    )
    .unwrap();
    for engine in ["interpreter", "node"] {
        let out = p.ubi(&["run", "main.ubi", "--engine", engine]);
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            "123",
            "{out:?}"
        );
        success(out);
    }
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    p.verify_rust(r##"
        #[path=".ubi-build/ubi.rs"] mod u;
        fn main() {
            assert_eq!(u::ubi_main(), Ok(123));
            assert_eq!(u::ubi_height(31), Ok(31));
            assert_eq!(u::ubi_height(32).unwrap_err().code, "UBI-R0005");
            let text = r#"{"tag":"Branch","values":[{"tag":"Leaf","values":[2]},{"tag":"Leaf","values":[3]}]}"#;
            assert_eq!(u::ubi_roundTrip(text.into()).unwrap().as_deref(), Some(text));
            assert_eq!(u::ubi_roundTrip(text.replace("Leaf","Missing")), Ok(None));
        }
    "##);
}

const DEEP: &str = r#"
fn nested(n: int) -> int { if (n == 0) { 0 } else { match (Option.Some(n)) { Option.Some(x) => { let r = { if (x > 0) { (1 + (0 + (0 + nested(x - 1)))) } else { 0 } }; r }, Option.None => 0 } } }
fn viaMap(n: int) -> int { if (n == 0) { 0 } else { length(map([n], (x: int) => viaMap(x - 1))) } }
"#;

// Many strings live across each call need more than a default 1 MiB stack.
fn heavy_frames(depth: i32) -> String {
    let locals: String = (0..100)
        .map(|i| format!("let s{i} = toString(n + {i});"))
        .collect();
    let used = (0..100)
        .map(|i| format!("s{i}"))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "fn heavy(n: int) -> int {{ if (n == 0) {{ 0 }} else {{ {locals} let below = heavy(n - 1); below + length(join([{used}], \"\")) - length(join([{used}], \"\")) + length(s0) }} }}
        export fn main() -> int {{ heavy({depth}) }}"
    )
}

#[test]
fn call_limit_is_lower_on_phones() {
    let p = Project::new("call-limit");
    fs::write(p.0.join("main.ubi"), "export fn main() -> int { 1 }").unwrap();
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    let source = fs::read_to_string(p.0.join(".ubi-build/ubi.rs")).unwrap();
    assert!(source.contains(
        r#"const PHONE: bool = cfg!(any(target_os = "android", target_os = "ios"));
const MAX_CALLS: u32 = if PHONE { 250 } else { 1000 };"#
    ));
}

/// rustc slows down sharply when every expression has extra parentheses.
#[test]
fn simple_expressions_are_not_wrapped() {
    let p = Project::new("wrapping");
    fs::write(
        p.0.join("main.ubi"),
        "fn twice(n: int) -> int { let m = if n > 0 { n * 2 } else { n - 1 }; m + 1 }
        export fn main() -> int { twice(-3 + 4) }",
    )
    .unwrap();
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    let source = fs::read_to_string(p.0.join(".ubi-build/ubi.rs")).unwrap();
    let functions = &source[source.find("pub fn ubi_main").unwrap()..];
    assert!(!functions.contains("({ "), "{functions}");
}

#[test]
fn native_and_wasm_run_utf8_and_report_faults() {
    let p = Project::new("platform");
    let available = target_installed("wasm32-unknown-unknown");
    if !available {
        eprintln!("wasm32-unknown-unknown missing; skipping WebAssembly execution");
    }
    let deep =
        |n: i32| format!("{DEEP}export fn main() -> int {{ nested({n}) + viaMap(499) - 1 }}");
    let (reaches, exceeds, heavy) = (deep(998), deep(999), heavy_frames(998));
    for (source, expected, fault) in [
        (reaches.as_str(), "998", false),
        (&exceeds, "UBI-R0005", true),
        (&heavy, "2886", false),
        (
            r#"export fn main() -> string { "λ💧" + toString(42) }"#,
            "λ💧42",
            false,
        ),
        ("export fn main() -> int { 42 / 0 }", "UBI-R0002", true),
        (include_str!("fixtures/aggregate_depth.ubi"), "2", false),
        (include_str!("fixtures/recursive_enum.ubi"), "123", false),
        (
            "record Node { children: List<Node> }
          export fn main() -> int {
            let mut root = Node { children: [] };
            for (i in range(0, 16)) { root = Node { children: [root] }; }
            1
          }",
            "UBI-R0005",
            true,
        ),
    ] {
        fs::write(p.0.join("main.ubi"), source).unwrap();
        success(p.ubi(&["build", "main.ubi", "--backend", "native"]));
        let exe =
            p.0.join(".ubi-build")
                .join(format!("ubi-app{}", std::env::consts::EXE_SUFFIX));
        let out = Command::new(exe).output().unwrap();
        assert_eq!(out.status.success(), !fault, "{out:?}");
        if fault {
            assert!(
                String::from_utf8_lossy(&out.stderr).contains(expected),
                "{out:?}"
            );
        } else {
            assert_eq!(
                String::from_utf8(out.stdout).unwrap(),
                format!("{expected}\n")
            );
        }
        if available {
            success(p.ubi(&["build", "main.ubi", "--backend", "wasm"]));
            p.run("node",&["--input-type=module","-e",r#"
                import assert from 'node:assert/strict';
                import fs from 'node:fs';
                const {instance} = await WebAssembly.instantiate(fs.readFileSync('.ubi-build/ubi.wasm'));
                const {run,byte} = instance.exports;
                const expected = Buffer.from(process.argv[1]);
                for(let i=0;i<2;i++) {
                    assert.equal(run(), Number(process.argv[2]) * expected.length);
                    assert.deepEqual(Buffer.from(Array.from(expected,(_,n)=>byte(n))), expected);
                }
            "#,expected,if fault {"-1"} else {"1"}]);
        }
    }
}

#[test]
fn joined_http_polls_both_branches_before_waiting() {
    let p = Project::new("join");
    fs::write(p.0.join("main.ubi"), r#"
        export async fn pair(h: Http) (Result<string, HostError>, Result<string, HostError>) effects(http) {
            await (httpGet(h, "https://example.test/a"), httpGet(h, "https://example.test/b"))
        }
        export async fn batch(h: Http) List<Result<string, HostError>> effects(http) {
            await [httpGet(h, "https://example.test/a"), httpGet(h, "https://example.test/b")]
        }
    "#).unwrap();
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    p.verify_rust(r#"
        #[path=".ubi-build/ubi.rs"] mod api;
        use std::{rc::Rc, cell::RefCell, future::{Future,poll_fn}, task::{Context,Poll,Waker}};
        fn main() {
            let polls = Rc::new(RefCell::new(Vec::new()));
            let log = polls.clone();
            let http: api::Host = Rc::new(move |op,args| {
                assert_eq!(op, "httpGet");
                let name = match args[0].as_str() {
                    "https://example.test/a" => "a",
                    "https://example.test/b" => "b",
                    _ => panic!("unexpected URL"),
                };
                let mut pending = name == "a";
                let log = log.clone();
                Box::pin(poll_fn(move |cx| {
                    log.borrow_mut().push(name);
                    if std::mem::take(&mut pending) {
                        cx.waker().wake_by_ref();
                        Poll::Pending
                    } else { Poll::Ready(Ok(Some(name.into()))) }
                }))
            });
            let mut ctx = Context::from_waker(Waker::noop());
            let mut pair = Box::pin(api::ubi_pair(http.clone()));
            assert!(pair.as_mut().poll(&mut ctx).is_pending());
            assert_eq!(*polls.borrow(), ["a","b"]);
            assert!(matches!(pair.as_mut().poll(&mut ctx), Poll::Ready(Ok((Ok(a),Ok(b)))) if a=="a" && b=="b"));
            assert_eq!(*polls.borrow(), ["a","b","a"]);
            polls.borrow_mut().clear();
            let mut batch = Box::pin(api::ubi_batch(http));
            assert!(batch.as_mut().poll(&mut ctx).is_pending());
            assert_eq!(*polls.borrow(), ["a","b"]);
            assert!(matches!(batch.as_mut().poll(&mut ctx), Poll::Ready(Ok(v)) if v == [Ok("a".into()), Ok("b".into())]));
        }
    "#);
}

#[test]
fn desktop_rejects_non_ui_entry_and_preserves_existing_project() {
    let p = Project::new("desktop");
    fs::write(p.0.join("main.ubi"), "export fn main() -> int { 42 }").unwrap();
    let invalid = p.ubi(&[
        "build",
        "main.ubi",
        "--backend",
        "desktop",
        "--out-dir",
        "out",
    ]);
    assert!(!invalid.status.success());
    let desktop = p.0.join("out/desktop");
    assert!(!desktop.exists());

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ubi-ui");
    let args = [
        "build",
        "examples/components/button.ubi",
        "--root",
        root.to_str().unwrap(),
        "--backend",
        "desktop",
        "--out-dir",
        "out",
    ];
    success(p.ubi(&args));
    let build = fs::read_to_string(desktop.join("build.rs")).unwrap();
    assert!(build.contains("cargo:rustc-link-arg-bins=/STACK:67108864"));
    let files = ["Cargo.toml", "build.rs", "src/main.rs", "src/ubi.rs"];
    for name in files {
        let path = desktop.join(name);
        assert!(fs::metadata(&path).unwrap().len() > 0);
        fs::write(path, format!("edited {name}")).unwrap();
    }
    assert!(!p.ubi(&args).status.success());
    for name in files {
        assert_eq!(
            fs::read_to_string(desktop.join(name)).unwrap(),
            format!("edited {name}")
        );
    }
}

#[test]
fn standalone_native_report_requires_explicit_file_grants_and_never_overwrites() {
    let project = Project::new("native-report");
    fs::write(
        project.0.join("main.ubi"),
        concat!(
            include_str!("../examples/node-free/report.ubi"),
            "\nexport fn remove_attempt(files: Storage) -> unit effects(storage) { storageRemove(files, \"input\"); () }\n"
        ),
    )
    .unwrap();
    success(project.ubi(&[
        "build",
        "main.ubi",
        "--backend",
        "native",
        "--out-dir",
        "build",
    ]));
    let executable = project
        .0
        .join("build")
        .join(format!("ubi-app{}", std::env::consts::EXE_SUFFIX));
    let run_dir = project.0.join("standalone");
    fs::create_dir(&run_dir).unwrap();
    let app = run_dir.join(executable.file_name().unwrap());
    fs::copy(executable, &app).unwrap();
    fs::write(run_dir.join("source note.txt"), "Original notes 🦎").unwrap();
    let run = |args: &[&str]| {
        Command::new(&app)
            .current_dir(&run_dir)
            .env("PATH", "")
            .args(args)
            .output()
            .unwrap()
    };
    let grants = [
        "Daily report",
        "--read-file",
        "input=source note.txt",
        "--create-file",
        "output=report.txt",
    ];
    let out = run(&grants);
    assert_eq!(out.stdout, b"Created report\n");
    success(out);
    let report = run_dir.join("report.txt");
    assert_eq!(
        fs::read_to_string(&report).unwrap(),
        "Daily report\n\nOriginal notes 🦎"
    );
    let repeat = run(&grants);
    assert_eq!(repeat.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&repeat.stderr).contains("refusing to overwrite"));
    assert_eq!(
        fs::read_to_string(&report).unwrap(),
        "Daily report\n\nOriginal notes 🦎"
    );
    let create_only = run(&[
        "Daily report",
        "--create-file",
        "input=source note.txt",
        "--create-file",
        "output=ungranted.txt",
    ]);
    assert_eq!(create_only.status.code(), Some(1));
    assert!(!String::from_utf8_lossy(&create_only.stderr).contains("Original notes"));
    let denied = run(&["Daily report", "--create-file", "output=ungranted.txt"]);
    assert_eq!(denied.status.code(), Some(1));
    assert!(!run_dir.join("ungranted.txt").exists());
    let invalid = run(&[
        "Daily report",
        "--read-file",
        "input=source note.txt",
        "--create-file",
        "input=report.txt",
    ]);
    assert_eq!(invalid.status.code(), Some(2));
}

#[test]
fn synchronous_storage_and_console_run_the_host_example() {
    let p = Project::new("sync-host");
    let source = concat!(
        include_str!("../examples/host/main.ubi"),
        "\nexport fn clear(s: Storage) -> Result<unit, HostError> effects(storage) { storageRemove(s, \"message\") }",
        "\nexport fn read(s: Storage) -> Result<Option<string>, HostError> effects(storage) { storageGet(s, \"message\") }"
    );
    fs::write(p.0.join("main.ubi"), source).unwrap();
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    p.verify_rust(r#"
        #[path=".ubi-build/ubi.rs"] mod u;
        use std::{cell::RefCell, rc::Rc};
        fn main() {
            let lines = Rc::new(RefCell::new(Vec::new()));
            let log = lines.clone();
            let console: u::Console = Rc::new(move |s| { log.borrow_mut().push(s.to_owned()); Ok(()) });
            let value = RefCell::new(None);
            let store: u::Host = Rc::new(move |op, args| {
                assert_eq!(args[0], "message");
                let reply = match op {
                    "storageGet" => value.borrow().clone(),
                    "storageSet" => { value.replace(Some(args[1].clone())); None }
                    "storageRemove" => { value.take(); None }
                    _ => panic!("unexpected operation {op}"),
                };
                Box::pin(std::future::ready(Ok(reply)))
            });
            assert_eq!(u::ubi_read(store.clone()).unwrap(), Ok(None));
            assert_eq!(u::ubi_main(console, store.clone()).unwrap(), Ok("Explicit capabilities".into()));
            assert_eq!(*lines.borrow(), ["Hello from Ubi host access", "Explicit capabilities"]);
            assert_eq!(u::ubi_clear(store.clone()).unwrap(), Ok(()));
            assert_eq!(u::ubi_read(store).unwrap(), Ok(None));
            let denied: u::Host = Rc::new(|_, _| {
                Box::pin(std::future::ready(Err(u::HostError::Failure("denied".into()))))
            });
            assert_eq!(u::ubi_clear(denied).unwrap(), Err(u::HostError::Failure("denied".into())));
            let pending: u::Host = Rc::new(|_,_| Box::pin(std::future::pending()));
            assert!(matches!(u::ubi_read(pending).unwrap(), Err(u::HostError::Failure(_))));
        }
    "#);
}

#[test]
fn console_preserves_lines_and_propagates_host_errors() {
    let p = Project::new("console");
    fs::write(
        p.0.join("main.ubi"),
        include_str!("../examples/node-free/console.ubi"),
    )
    .unwrap();
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    p.verify_rust(
        r#"
        #[path=".ubi-build/ubi.rs"] mod u;
        fn main() {
            let writer: u::Console = std::rc::Rc::new(|line| match line {
                "Arguments:" => Ok(()),
                "stop" => Err(u::HostError::Failure("closed".into())),
                _ => panic!("wrote after failure"),
            });
            assert_eq!(u::ubi_main(vec!["stop".into(), "later".into()], writer).unwrap(),
                Err(u::HostError::Failure("closed".into())));
        }
    "#,
    );
    let app = p.0.join(format!(
        ".ubi-build/ubi-app{}",
        std::env::consts::EXE_SUFFIX
    ));
    let run = || {
        success(p.ubi(&["build", "main.ubi", "--backend", "native"]));
        Command::new(&app)
            .env("PATH", "")
            .args(["λ💧", "", "--help"])
            .output()
            .unwrap()
    };
    let output = run();
    assert_eq!(output.stdout, "Arguments:\nλ💧\n\n--help\n".as_bytes());
    assert!(output.stderr.is_empty());
    success(output);
    fs::write(
        p.0.join("main.ubi"),
        r#"
        export fn main(c: Console) -> Result<string, HostError> effects(console) {
            consoleLog(c, "before")?;
            Result.Err(HostError.Failure("stopped"))
        }
    "#,
    )
    .unwrap();
    let error = run();
    assert_eq!(error.status.code(), Some(1));
    assert_eq!(error.stdout, b"before\n");
    assert_eq!(error.stderr, b"stopped\n");
    fs::write(
        p.0.join("main.ubi"),
        r#"
        export fn main(c: Console) -> int effects(console) {
            consoleLog(c, "answer");
            42
        }
    "#,
    )
    .unwrap();
    let scalar = run();
    assert_eq!(scalar.stdout, b"answer\n42\n");
    success(scalar);
    let wasm = p.ubi(&["build", "main.ubi", "--backend", "wasm"]);
    assert!(!wasm.status.success());
    assert!(String::from_utf8_lossy(&wasm.stderr).contains("UBI0091"));
}

#[test]
fn standalone_native_cli_passes_arguments_without_reinterpreting_them() {
    let project = Project::new("native-argv");
    fs::write(
        project.0.join("main.ubi"),
        include_str!("../examples/node-free/argv.ubi"),
    )
    .unwrap();
    success(project.ubi(&["check", "main.ubi"]));
    let wasm = project.ubi(&[
        "build",
        "main.ubi",
        "--backend",
        "wasm",
        "--out-dir",
        "wasm",
    ]);
    assert_eq!(wasm.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&wasm.stderr).contains("UBI0091"));
    success(project.ubi(&["build", "main.ubi", "--backend", "native"]));
    let shipped = project.0.join("standalone");
    fs::create_dir(&shipped).unwrap();
    let name = format!("ubi-app{}", std::env::consts::EXE_SUFFIX);
    let app = shipped.join(&name);
    fs::copy(project.0.join(".ubi-build").join(name), &app).unwrap();
    let run = |args: &[&str]| {
        Command::new(&app)
            .current_dir(&shipped)
            .env("PATH", "")
            .args(args)
            .output()
            .unwrap()
    };
    let empty = run(&[]);
    assert_eq!(String::from_utf8_lossy(&empty.stdout).trim_end(), "");
    success(empty);
    let actual = run(&[
        "two words",
        "",
        "ç🦎",
        "--help",
        "--read-file",
        "not=a-grant",
    ]);
    assert_eq!(
        String::from_utf8_lossy(&actual.stdout).trim_end(),
        "two words||ç🦎|--help|--read-file|not=a-grant"
    );
    success(actual);

    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let non_utf8 = Command::new(&app)
            .current_dir(&shipped)
            .env("PATH", "")
            .arg(std::ffi::OsStr::from_bytes(b"\xff"))
            .output()
            .unwrap();
        assert_eq!(non_utf8.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&non_utf8.stderr).contains("UTF-8"));
        assert!(non_utf8.stdout.is_empty());
    }
}

#[test]
fn typed_application_apis_run_with_explicit_rust_hosts() {
    let p = Project::new("typed-api");
    fs::write(
        p.0.join("main.ubi"),
        include_str!("fixtures/application_api.ubi"),
    )
    .unwrap();
    fs::write(p.0.join("http.ubi"), include_str!("../std/net/lib.ubi")).unwrap();
    fs::write(
        p.0.join("storage.ubi"),
        include_str!("../std/storage/lib.ubi"),
    )
    .unwrap();
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    p.verify_rust(include_str!("fixtures/application_api.rs"));
}

#[test]
fn generic_json_encoding_preserves_wire_shapes() {
    let p = Project::new("pack");
    fs::write(p.0.join("main.ubi"),r##"
record Envelope<T> { body:T }
enum Chain<T> { End, More(T,Chain<T>) }
fn pack<T:Equatable>(input:T) -> Option<string> { jsonEncode(input) }
fn wrap<T:Equatable>(input:T) -> Option<string> { jsonEncode(Envelope {body: input}) }
export fn main() -> bool {
    let m: Map<string,int> = mapEmpty();
    let chain: Chain<int> = Chain.More(7,Chain.End);
    let error: Result<int,HostError> = Result.Err(HostError.Cancelled("stop"));
    pack([1,2]) == Option.Some("[1,2]") &&
    wrap((true,"λ")) == Option.Some("{\"body\":[true,\"λ\"]}") &&
    pack(mapSet(m,"k",2)) == Option.Some("[[\"k\",2]]") &&
    pack(Option.Some(3)) == Option.Some("{\"tag\":\"Some\",\"value\":3}") &&
    pack(chain) == Option.Some("{\"tag\":\"More\",\"values\":[7,{\"tag\":\"End\",\"values\":[]}]}") &&
    pack(error) == Option.Some("{\"tag\":\"Err\",\"values\":[{\"tag\":\"Cancelled\",\"values\":[\"stop\"]}]}")
}
"##).unwrap();
    check_boolean_program(&p);
}

#[test]
fn compiled_json_and_http_use_typed_data_and_explicit_hosts() {
    let p = Project::new("json-http");
    fs::write(
        p.0.join("main.ubi"),
        [
            include_str!("../examples/developer/lib.ubi"),
            r#"
export enum Action { Add(int), Stop }
export record Payload { events: List<Action>, meta: Map<string, (int, Option<bool>)> }
export fn roundTrip(s: string) -> Option<string> {
    let data: Option<Payload> = jsonDecode(s);
    match(data) { Option.Some(v) => jsonEncode(v), Option.None => Option.None }
}
export fn readText(s: string) -> Option<string> { jsonDecode(s) }
export fn lookup(s: string, key: string) -> Option<string> {
    jsonDecodeAt(s, ["users", key, "name"])
}
export fn readNumbers(s: string) -> Option<List<int>> { jsonDecode(s) }
export fn floats(x: float) -> Option<string> { jsonEncode(x) }
export fn text(x: string) -> Option<string> { jsonEncode(x) }
"#,
        ]
        .join("\n"),
    )
    .unwrap();
    success(p.ubi(&["build", "main.ubi", "--backend", "rust"]));
    p.verify_rust(r###"
#[path=".ubi-build/ubi.rs"] mod api;
use std::{future::{Future,ready},rc::Rc,task::{Context,Waker,Poll}};
fn main(){
    let input=r#"{"events":[{"tag":"Add","values":[2]},{"tag":"Stop","values":[]}],"meta":[["a",[3,{"tag":"Some","value":false}]]]}"#;
    assert_eq!(api::ubi_roundTrip(input.into()).unwrap().as_deref(),Some(input));
    let users = r#"{"users":[{"name":"Jo","extra":1}]}"#;
    assert_eq!(api::ubi_lookup(users.into(),"0".into()).unwrap().as_deref(),Some("Jo"));
    for key in ["00","+0","1","-1",""] {
        assert!(api::ubi_lookup(users.into(),key.into()).unwrap().is_none());
    }
    for s in [input.replace("false","1"),input.replace("Add","Missing"),input.replace("[2]","[]"),
              r#"{"events":[],"meta":[["x",[1,{"tag":"None"}]],["x",[2,{"tag":"None"}]]]}"#.into()] {
        assert!(api::ubi_roundTrip(s).unwrap().is_none());
    }
    for bad in ["[01]","[+1]","[1.]","[1e]","[1e999]","[1,]","[1.1]","[2147483648]","[]x","[true]"]{
        assert!(api::ubi_readNumbers(bad.into()).unwrap().is_none(),"{bad}");
    }
    assert!(api::ubi_readNumbers(format!("[{}0]","0,".repeat(99999))).unwrap().is_none());
    assert!(api::ubi_readNumbers("[".repeat(1000)).unwrap().is_none());
    assert_eq!(api::ubi_readNumbers("[ -1.0, 2e1 ]".into()).unwrap(),Some(vec![-1,20]));
    assert!(api::ubi_text("a".repeat(4194304)).unwrap().is_none());
    assert!(api::ubi_readText(r#""\ud800""#.into()).unwrap().is_none());
    assert_eq!(api::ubi_readText(r#""\ud83d\udca7\n""#.into()).unwrap().unwrap(),"💧\n");
    assert_eq!(api::ubi_floats(-0.0).unwrap().unwrap(),r#""-0""#);
    for s in [r#"{"name":"a","quantity":2,"extra":1}"#,r#"{"name":"a"}"#,"{}"]{
        assert!(api::ubi_readItem(s.into()).unwrap().is_none());
    }
    let invoke=|result:Result<Option<String>,api::HostError>|{
        let host:api::Host=Rc::new(move |op,args|{
            assert_eq!(op,"httpRequest");
            assert_eq!(args,["POST","https://example.test",r#"{"Content-Type":"application/json"}"#,r#"{"name":"Tea","quantity":2}"#]);
            Box::pin(ready(result.clone()))
        });
        let item=api::ubi_readItem(r#"{"quantity":2,"name":"Tea"}"#.into()).unwrap().unwrap();
        let mut future=Box::pin(api::ubi_saveItem(host,"https://example.test".into(),item));
        let Poll::Ready(Ok(v))=future.as_mut().poll(&mut Context::from_waker(Waker::noop())) else{panic!()};
        v
    };
    assert_eq!(invoke(Ok(Some(r#"[404,"{}","missing"]"#.into()))),Ok((404,"{}".into(),"missing".into())));
    assert!(matches!(invoke(Ok(Some("[]".into()))),Err(api::HostError::Decode(_))));
    assert!(matches!(invoke(Err(api::HostError::Cancelled("stop".into()))),Err(api::HostError::Cancelled(_))));
}
"###);
}
