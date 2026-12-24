use crate::analyzer::{analyze, Analysis, FunctionKey};
use crate::interpreter::{invoke, invoke_limited, InvocationError, Value};
use crate::source::{SourceFile, SourceSet};

fn checked(items: &[(&str, &[u8])]) -> Analysis {
    let mut sources = SourceSet::default();
    for (id, bytes) in items {
        sources
            .insert(SourceFile::new(id, bytes.to_vec()).unwrap())
            .unwrap();
    }
    let analysis = analyze(&sources);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:#?}",
        analysis.diagnostics
    );
    analysis
}

fn run(
    analysis: &Analysis,
    module: &str,
    function: &str,
    arguments: Vec<Value>,
) -> Result<Value, InvocationError> {
    let key: FunctionKey = (module.to_owned(), function.to_owned());
    invoke(analysis, &key, arguments)
}

#[test]
fn refuses_to_interpret_programs_with_frontend_errors() {
    let mut sources = SourceSet::default();
    sources
        .insert(
            SourceFile::new(
                "main.ubi",
                b"export fn answer() -> int { missing }".to_vec(),
            )
            .unwrap(),
        )
        .unwrap();
    let analysis = analyze(&sources);

    assert!(!analysis.diagnostics.is_empty());
    assert_eq!(
        run(&analysis, "main.ubi", "answer", vec![]),
        Err(InvocationError::InvalidProgram)
    );
}

#[test]
fn evaluates_arithmetic_bindings_calls_and_early_returns() {
    let arithmetic = checked(&[(
        "core/arithmetic.ubi",
        include_bytes!("../examples/core/arithmetic.ubi"),
    )]);
    assert_eq!(
        run(&arithmetic, "core/arithmetic.ubi", "evaluate", vec![]),
        Ok(Value::Int(-15))
    );
    assert_eq!(
        run(&arithmetic, "core/arithmetic.ubi", "minimum", vec![]),
        Ok(Value::Int(i32::MIN))
    );
    assert_eq!(
        run(
            &arithmetic,
            "core/arithmetic.ubi",
            "minimumRemainder",
            vec![]
        ),
        Ok(Value::Int(0))
    );

    let bindings = checked(&[(
        "core/bindings.ubi",
        include_bytes!("../examples/core/bindings.ubi"),
    )]);
    assert_eq!(
        run(&bindings, "core/bindings.ubi", "shadow", vec![]),
        Ok(Value::Int(9))
    );
    assert_eq!(
        run(&bindings, "core/bindings.ubi", "discard", vec![]),
        Ok(Value::Unit)
    );
    assert_eq!(
        run(&bindings, "core/bindings.ubi", "unitEquality", vec![]),
        Ok(Value::Bool(true))
    );

    let control = checked(&[(
        "core/control.ubi",
        include_bytes!("../examples/core/control.ubi"),
    )]);
    assert_eq!(
        run(
            &control,
            "core/control.ubi",
            "factorial",
            vec![Value::Int(5)]
        ),
        Ok(Value::Int(120))
    );
    assert_eq!(
        run(
            &control,
            "core/control.ubi",
            "branch",
            vec![Value::Bool(true)]
        ),
        Ok(Value::Int(7))
    );
    assert_eq!(
        run(
            &control,
            "core/control.ubi",
            "branch",
            vec![Value::Bool(false)]
        ),
        Ok(Value::Int(9))
    );
}

#[test]
fn evaluates_binary64_special_values_and_comparisons() {
    let analysis = checked(&[(
        "core/floats.ubi",
        include_bytes!("../examples/core/floats.ubi"),
    )]);
    assert_eq!(
        run(&analysis, "core/floats.ubi", "finite", vec![]),
        Ok(Value::Float(1.5))
    );
    assert!(
        matches!(run(&analysis, "core/floats.ubi", "negativeZero", vec![]), Ok(Value::Float(v)) if v == 0.0 && v.is_sign_negative())
    );
    assert!(
        matches!(run(&analysis, "core/floats.ubi", "positiveInfinity", vec![]), Ok(Value::Float(v)) if v == f64::INFINITY)
    );
    assert!(
        matches!(run(&analysis, "core/floats.ubi", "negativeInfinity", vec![]), Ok(Value::Float(v)) if v == f64::NEG_INFINITY)
    );
    assert!(
        matches!(run(&analysis, "core/floats.ubi", "notANumber", vec![]), Ok(Value::Float(v)) if v.is_nan())
    );
    assert_eq!(
        run(&analysis, "core/floats.ubi", "rounding", vec![]),
        Ok(Value::Float(9_007_199_254_740_992.0))
    );
    assert!(
        matches!(run(&analysis, "core/floats.ubi", "underflow", vec![]), Ok(Value::Float(v)) if v == 0.0 && !v.is_sign_negative())
    );
    assert_eq!(
        run(&analysis, "core/floats.ubi", "comparisons", vec![]),
        Ok(Value::Bool(true))
    );
}

#[test]
fn resolves_imported_calls_and_preserves_short_circuit_and_fault_order() {
    let imports = checked(&[
        (
            "modules/app/main.ubi",
            include_bytes!("../examples/modules/app/main.ubi"),
        ),
        (
            "modules/lib/math.ubi",
            include_bytes!("../examples/modules/lib/math.ubi"),
        ),
    ]);
    assert_eq!(
        run(&imports, "modules/app/main.ubi", "run", vec![]),
        Ok(Value::Int(42))
    );

    let short_circuit = checked(&[(
        "core/short-circuit.ubi",
        include_bytes!("../examples/core/short-circuit.ubi"),
    )]);
    assert_eq!(
        run(&short_circuit, "core/short-circuit.ubi", "run", vec![]),
        Ok(Value::Bool(true))
    );

    let order = checked(&[(
        "faults/evaluation-order.ubi",
        include_bytes!("../examples/faults/evaluation-order.ubi"),
    )]);
    assert_fault(
        run(&order, "faults/evaluation-order.ubi", "arguments", vec![]),
        "UBI-R0002",
    );
    assert_fault(
        run(&order, "faults/evaluation-order.ubi", "operands", vec![]),
        "UBI-R0002",
    );
    assert_eq!(
        run(
            &order,
            "faults/evaluation-order.ubi",
            "selectedBranch",
            vec![]
        ),
        Ok(Value::Int(8))
    );
}

#[test]
fn reports_checked_integer_overflow_and_zero_divisors() {
    let overflow = checked(&[(
        "faults/overflow.ubi",
        include_bytes!("../examples/faults/overflow.ubi"),
    )]);
    for function in [
        "addition",
        "subtraction",
        "multiplication",
        "negation",
        "division",
    ] {
        assert_fault(
            run(&overflow, "faults/overflow.ubi", function, vec![]),
            "UBI-R0001",
        );
    }

    let zero = checked(&[(
        "faults/zero-divisor.ubi",
        include_bytes!("../examples/faults/zero-divisor.ubi"),
    )]);
    for function in ["division", "remainder"] {
        assert_fault(
            run(&zero, "faults/zero-divisor.ubi", function, vec![]),
            "UBI-R0002",
        );
    }
}

#[test]
fn rejects_invalid_host_entrypoints_and_argument_shapes_before_execution() {
    let analysis = checked(&[(
        "core/control.ubi",
        include_bytes!("../examples/core/control.ubi"),
    )]);
    let branch: FunctionKey = ("core/control.ubi".to_owned(), "branch".to_owned());
    assert_eq!(
        invoke(&analysis, &branch, vec![Value::Int(1)]),
        Err(InvocationError::InvalidArguments)
    );

    let bindings = checked(&[(
        "core/bindings.ubi",
        include_bytes!("../examples/core/bindings.ubi"),
    )]);
    let private: FunctionKey = ("core/bindings.ubi".to_owned(), "twice".to_owned());
    assert_eq!(
        invoke(&bindings, &private, vec![Value::Int(1)]),
        Err(InvocationError::NotExported)
    );
    let missing: FunctionKey = ("core/control.ubi".to_owned(), "missing".to_owned());
    assert_eq!(
        invoke(&analysis, &missing, vec![]),
        Err(InvocationError::UnknownExport)
    );
}

#[test]
fn interprets_direct_minimum_integer_with_intervening_comment() {
    let analysis = checked(&[(
        "main.ubi",
        b"export fn minimum() -> int { - /* gap */ 2147483648 }",
    )]);
    assert_eq!(
        run(&analysis, "main.ubi", "minimum", vec![]),
        Ok(Value::Int(i32::MIN))
    );
}

#[test]
fn recursion_and_total_work_are_bounded_by_runtime_faults() {
    let deep = checked(&[(
        "main.ubi",
        b"export fn recurse(value: int) -> int { recurse(value + 1) }",
    )]);
    assert_fault(
        run(&deep, "main.ubi", "recurse", vec![Value::Int(0)]),
        "UBI-R0005",
    );

    let work = checked(&[(
        "main.ubi",
        b"export fn work(value: int) -> int { if (value <= 0) { 0 } else { work(value - 1) + work(value - 1) } }",
    )]);
    assert_fault(
        invoke_limited(
            &work,
            &("main.ubi".into(), "work".into()),
            vec![Value::Int(30)],
            Some(1_000_000),
        ),
        "UBI-R0005",
    );
}

/// Recursion and loops shared with the JavaScript limit tests.
pub(crate) const DEEP: &str = r#"
export fn depth(n: int) -> int { if (n == 0) { 0 } else { 1 + depth(n - 1) } }
export fn nested(n: int) -> int { if (n == 0) { 0 } else { match (Option.Some(n)) { Option.Some(x) => { let r = { if (x > 0) { (1 + (0 + (0 + nested(x - 1)))) } else { 0 } }; r }, Option.None => 0 } } }
export fn viaMap(n: int) -> int { if (n == 0) { 0 } else { length(map([n], (x: int) => viaMap(x - 1))) } }
export fn count(n: int) -> int { let mut t = 0; for (i in range(0, n)) { t = (t + i) % 1000; }; t }
export fn forever() -> unit { while (true) {} }
"#;

fn on_small_stack(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

fn assert_fault_message(result: Result<Value, InvocationError>, message: &str) {
    let Err(InvocationError::Runtime(fault)) = result else {
        panic!("expected {message}, got {result:?}");
    };
    assert_eq!((fault.code, fault.message.as_str()), ("UBI-R0005", message));
}

#[test]
fn deep_recursion_works_on_a_small_thread_stack() {
    let analysis = checked(&[("main.ubi", DEEP.as_bytes())]);
    on_small_stack(move || {
        for (name, input, expected) in [
            ("depth", 999, 999),
            ("nested", 999, 999),
            ("viaMap", 499, 1),
        ] {
            assert_eq!(
                run(&analysis, "main.ubi", name, vec![Value::Int(input)]),
                Ok(Value::Int(expected)),
                "{name}"
            );
            assert_fault_message(
                run(&analysis, "main.ubi", name, vec![Value::Int(input + 1)]),
                "Too many nested calls (limit 1000)",
            );
        }
    });
}

#[test]
fn deeply_nested_expressions_do_not_exhaust_the_stack() {
    let accepts = |source: &str| {
        let mut sources = SourceSet::default();
        sources
            .insert(SourceFile::new("main.ubi", source.as_bytes().to_vec()).unwrap())
            .unwrap();
        analyze(&sources).diagnostics.is_empty()
    };
    for (open, close) in [
        ("(0 + ", ")"),
        ("{ ", " }"),
        ("if (n > 0) { ", " } else { 0 }"),
        (
            "match (Option.Some(n)) { Option.Some(x) => ",
            ", Option.None => 0 }",
        ),
        ("fold([n], 0, (a: int, b: int) => ", ")"),
    ] {
        let program = |layers: usize| {
            format!(
                "export fn f(n: int) -> int {{ if (n == 0) {{ 0 }} else {{ {}f(n - 1){} }} }}",
                open.repeat(layers),
                close.repeat(layers)
            )
        };
        let layers = (1..=40)
            .rev()
            .find(|n| accepts(&program(*n)))
            .unwrap_or_else(|| panic!("no accepted nesting for {open}"));
        // Each fold layer adds one callback frame.
        let frames = if open.starts_with("fold") {
            layers + 1
        } else {
            1
        };
        let deepest = (999 / frames) as i32;
        let analysis = checked(&[("main.ubi", program(layers).as_bytes())]);
        on_small_stack(move || {
            assert_eq!(
                run(&analysis, "main.ubi", "f", vec![Value::Int(deepest)]),
                Ok(Value::Int(0))
            );
        });
    }
}

#[test]
fn steps_are_limited_only_when_requested() {
    let analysis = checked(&[("main.ubi", DEEP.as_bytes())]);
    assert_eq!(
        run(&analysis, "main.ubi", "count", vec![Value::Int(1_000_000)]),
        Ok(Value::Int((0..1_000_000).fold(0, |t, i| (t + i) % 1000)))
    );
    assert_fault_message(
        invoke_limited(
            &analysis,
            &("main.ubi".into(), "forever".into()),
            vec![],
            Some(1000),
        ),
        "Work limit reached (1000 steps)",
    );
}

fn assert_fault(result: Result<Value, InvocationError>, code: &str) {
    let Err(InvocationError::Runtime(fault)) = result else {
        panic!("expected runtime fault {code}, got {result:?}");
    };
    assert_eq!(fault.code, code);
    assert!(!fault.message.is_empty());
}

#[test]
fn append_never_changes_other_references_to_the_list() {
    let source = br#"
        export fn kept() -> string {
            var out = [1];
            let old = out;
            out = append(out, 2);
            out = append(out, length(out));
            toString(length(old)) + ":" + toString(length(out)) + ":" + toString(out[2] ?? 0)
        }
        export fn nested() -> int {
            var out = [1];
            out = append(append(out, length(out)), length(append(out, 9)));
            length(out)
        }
        export fn outer() -> int {
            var out = [1];
            for x in [1, 2, 3] { if (x != 2) { out = append(out, x); }; };
            length(out)
        }
        fn apply(xs: List<int>, add: fn(List<int>) -> List<int>) -> List<int> { add(xs) }
        export fn closure() -> string {
            let base = [1];
            let once = apply(base, (xs) => append(xs, 2));
            let captured = apply(base, (xs) => append(base, 3));
            let again = apply(base, (xs) => append(base, 4));
            toString(length(base) + length(once) + length(captured) + length(again))
        }
    "#;
    let analysis = checked(&[("main.ubi", source)]);
    let text = |value: &str| Ok(Value::String(value.to_owned()));
    let call = |name| run(&analysis, "main.ubi", name, vec![]);
    assert_eq!(call("kept"), text("1:3:2"));
    assert_eq!(call("nested"), Ok(Value::Int(3)));
    assert_eq!(call("outer"), Ok(Value::Int(3)));
    assert_eq!(call("closure"), text("7"));
}

#[test]
fn building_a_long_list_takes_linear_time() {
    let analysis = checked(&[(
        "main.ubi",
        b"export fn build() -> int { var out: List<int> = []; for x in range(0, 40000) { out = append(out, x); }; length(out) }",
    )]);
    let started = std::time::Instant::now();
    assert_eq!(
        run(&analysis, "main.ubi", "build", vec![]),
        Ok(Value::Int(40000))
    );
    // Copying the list on every step takes far longer than this.
    let elapsed = started.elapsed();
    assert!(elapsed.as_secs() < 5, "{elapsed:?}");
}
