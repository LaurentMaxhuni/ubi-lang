//! Runs every program in tests/conformance, and every example in SPEC.md sections 2-7,
//! on each backend and compares it with the result written beside it. Expected results come from SPEC.md, never from a backend.
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::{fs, rc::Rc};

use serde_json::{json, Value as Json};
use ubi_lang::{Compiler, ProgramHost, Severity};

/// `rules` holds the examples from SPEC.md.
const TOPICS: [&str; 8] = [
    "numbers",
    "strings",
    "control",
    "data",
    "functions",
    "types",
    "collections",
    "rules",
];
const EFFECTS: &str = include_str!("conformance/effects.ubi");
const EFFECT_LINES: [&str; 7] = ["left", "right 💧", "first", "second", "0", "1", "before"];

struct Case {
    topic: &'static str,
    name: String,
    expected: String,
}

/// Numbers compare by their bits, except that every NaN is the same.
fn number(value: f64) -> String {
    format!("number {value:?}")
}

fn directive(line: &str) -> Option<String> {
    if let Some(code) = line.strip_prefix("// fault ") {
        return Some(format!("fault {code}"));
    }
    let text = line.strip_prefix("// expect ")?;
    Some(match text {
        "NaN" => number(f64::NAN),
        "Infinity" => number(f64::INFINITY),
        "-Infinity" => number(f64::NEG_INFINITY),
        _ => match serde_json::from_str(text).unwrap_or_else(|e| panic!("{line}: {e}")) {
            Json::Number(_) => number(text.parse().unwrap()),
            Json::String(text) => format!("string {text:?}"),
            Json::Bool(value) => format!("bool {value}"),
            Json::Null => "unit".into(),
            other => panic!("cases return scalars, found {other}"),
        },
    })
}

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance")
}

/// The Ubi examples of the core language, as the label after "ubi" and the program.
fn examples() -> Vec<(String, String)> {
    let spec = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("SPEC.md")).unwrap();
    let spec = spec.replace("\r\n", "\n");
    let (core, _) = spec
        .split_once("\n## 8. ")
        .expect("SPEC.md has a section 8");
    core.split("\n```ubi")
        .skip(1)
        .map(|block| {
            let (label, rest) = block.split_once('\n').unwrap();
            let (program, _) = rest.split_once("\n```").unwrap();
            (label.trim().to_owned(), program.to_owned())
        })
        .collect()
}

fn source(file: &str) -> String {
    if file != "rules" {
        return fs::read_to_string(folder().join(format!("{file}.ubi"))).unwrap();
    }
    // Examples share one module, so later ones can use earlier declarations.
    let accepted: Vec<_> = examples()
        .into_iter()
        .filter(|(label, _)| label.is_empty())
        .map(|(_, program)| program)
        .collect();
    assert!(!accepted.is_empty());
    accepted.join("\n")
}

fn cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for topic in TOPICS {
        let source = source(topic);
        let mut expected = None;
        for line in source.lines() {
            if let Some(found) = directive(line) {
                assert!(expected.replace(found).is_none(), "{topic}: unused {line}");
            } else if let Some(rest) = line.strip_prefix("export fn ") {
                let name = rest.split('(').next().unwrap().to_owned();
                let expected = expected
                    .take()
                    .unwrap_or_else(|| panic!("{topic}/{name} needs an expected result"));
                cases.push(Case {
                    topic,
                    name,
                    expected,
                });
            }
        }
        assert!(expected.is_none(), "{topic}: result without a program");
    }
    cases
}

fn compiler() -> Compiler {
    let mut compiler = Compiler::new();
    for file in TOPICS.into_iter().chain(["lib/shapes"]) {
        compiler
            .add_source(format!("{file}.ubi"), source(file))
            .unwrap();
    }
    compiler
}

/// Report every mismatch at once.
fn compare(backend: &str, actual: impl IntoIterator<Item = String>) {
    let cases = cases();
    let actual: Vec<_> = actual.into_iter().collect();
    assert_eq!(actual.len(), cases.len(), "{backend} skipped some programs");
    let mut wrong = String::new();
    for (case, actual) in cases.iter().zip(actual) {
        if case.expected != actual {
            let Case {
                topic,
                name,
                expected,
            } = case;
            writeln!(wrong, "{topic}/{name}: expected {expected}, got {actual}").unwrap();
        }
    }
    assert!(
        wrong.is_empty(),
        "{backend} disagrees with SPEC.md:\n{wrong}"
    );
}

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("ubi-conformance-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn run(&self, program: &str, arguments: &[&str]) -> String {
        let output = Command::new(program)
            .current_dir(&self.0)
            .args(arguments)
            .output()
            .unwrap();
        success(&output);
        String::from_utf8(output.stdout).unwrap()
    }
    /// JavaScript for the whole project, including its host support file.
    fn javascript(&self, compiler: &Compiler) {
        let build = compiler.build();
        assert!(build.diagnostics.is_empty(), "{:?}", build.diagnostics);
        for (file, text) in build.javascript.unwrap() {
            self.write(&file, &text);
        }
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn success(output: &Output) {
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn rust(compiler: &Compiler, entry: &str) -> String {
    let (checked, source) = compiler.build_rust(entry);
    source.unwrap_or_else(|| panic!("{entry}: {:?}", checked.diagnostics))
}

/// One crate holds every topic, so each target needs a single rustc run.
fn rust_cases(folder: &Folder) -> String {
    let compiler = compiler();
    let mut out = String::from(
        "trait Show { fn show(self) -> String; }
        impl Show for i32 { fn show(self) -> String { format!(\"number {:?}\", f64::from(self)) } }
        impl Show for f64 { fn show(self) -> String { format!(\"number {self:?}\") } }
        impl Show for bool { fn show(self) -> String { format!(\"bool {self}\") } }
        impl Show for String { fn show(self) -> String { format!(\"string {self:?}\") } }
        impl Show for () { fn show(self) -> String { \"unit\".into() } }\n",
    );
    for topic in TOPICS {
        folder.write(
            &format!("{topic}.rs"),
            &rust(&compiler, &format!("{topic}.ubi")),
        );
        writeln!(out, "mod {topic};").unwrap();
    }
    out.push_str("fn case(index: usize) -> Option<String> { Some(match index {\n");
    for (index, Case { topic, name, .. }) in cases().iter().enumerate() {
        writeln!(
            out,
            "{index} => match {topic}::ubi_{name}() {{ Ok(v) => v.show(), Err(e) => format!(\"fault {{}}\", e.code) }},"
        )
        .unwrap();
    }
    out + "_ => return None }) }\n"
}

#[test]
fn interpreter_follows_the_specification() {
    let runtime = compiler().runtime().unwrap();
    compare(
        "interpreter",
        cases().iter().map(|case| {
            let floats = case.expected.starts_with("number");
            match runtime.invoke(&format!("{}.ubi", case.topic), &case.name, &[]) {
                Ok(Json::Number(n)) => number(n.as_f64().unwrap()),
                // JSON has no spelling for these floats.
                Ok(Json::String(s)) if floats => match s.as_str() {
                    "NaN" => number(f64::NAN),
                    "+Infinity" => number(f64::INFINITY),
                    "-Infinity" => number(f64::NEG_INFINITY),
                    "-0" => number(-0.0),
                    _ => format!("string {s:?}"),
                },
                Ok(Json::String(s)) => format!("string {s:?}"),
                Ok(Json::Bool(b)) => format!("bool {b}"),
                Ok(Json::Null) => "unit".into(),
                Ok(other) => other.to_string(),
                Err(error) => format!("fault {}", error.0.split(':').next().unwrap()),
            }
        }),
    );
}

#[test]
fn javascript_follows_the_specification() {
    let folder = Folder::new("javascript");
    folder.javascript(&compiler());
    let mut script = String::from(
        "const out = [];
        const show = v => typeof v === 'number' ? ['number', Object.is(v, -0) ? '-0' : String(v)] : [typeof v, v];
        const run = f => { try { out.push(show(f())); } catch (e) { out.push(['fault', e.code ?? String(e)]); } };\n",
    );
    for topic in TOPICS {
        writeln!(script, "import * as {topic} from './{topic}.mjs';").unwrap();
    }
    for Case { topic, name, .. } in cases() {
        writeln!(script, "run({topic}.{name});").unwrap();
    }
    script.push_str("console.log(JSON.stringify(out));");
    folder.write("verify.mjs", &script);
    let results: Vec<(String, Json)> = serde_json::from_str(&folder.run("node", &["verify.mjs"]))
        .unwrap_or_else(|e| panic!("{e}"));
    compare(
        "JavaScript",
        results
            .into_iter()
            .map(|(kind, value)| match (kind.as_str(), value) {
                ("number", Json::String(n)) => number(n.parse().unwrap()),
                ("string", Json::String(s)) => format!("string {s:?}"),
                ("boolean", Json::Bool(b)) => format!("bool {b}"),
                ("undefined", _) => "unit".into(),
                ("fault", Json::String(code)) => format!("fault {code}"),
                other => format!("{other:?}"),
            }),
    );
}

#[test]
fn rust_follows_the_specification() {
    let folder = Folder::new("rust");
    let source = rust_cases(&folder)
        + "fn main() {
            // Generated programs use the same stack size.
            std::thread::Builder::new().stack_size(64 << 20).spawn(|| {
                let mut index = 0;
                loop {
                    match std::panic::catch_unwind(|| case(index)) {
                        Ok(Some(result)) => println!(\"{result}\"),
                        Ok(None) => break,
                        Err(_) => println!(\"panic\"),
                    }
                    index += 1;
                }
            }).unwrap().join().unwrap();
        }";
    folder.write("main.rs", &source);
    let app = format!("app{}", std::env::consts::EXE_SUFFIX);
    folder.run(
        "rustc",
        &[
            "--edition=2021",
            "--cap-lints=allow",
            "-O",
            "main.rs",
            "-o",
            &app,
        ],
    );
    let output = folder.run(folder.0.join(&app).to_str().unwrap(), &[]);
    compare("Rust", output.lines().map(str::to_owned));
}

/// `ubi build --fast` skips rustc for these. Listed so that a silent fallback to Rust
/// fails the test. Each program becomes `main`, which keeps its number of nested calls.
#[cfg(feature = "cranelift")]
const FAST: &str = "
    minimumLiteral minimumWithLeadingZero minimumPattern addOverflow
    subtractOverflow multiplyOverflow multiplyToMinimum negateMinimum divideMinimum
    remainderMinimum divisionTruncates remainderKeepsDividendSign
    remainderIgnoresDivisorSign divideByZero remainderByZero hugeProduct
    leadingZeroes precedence subtractionAssociatesLeft parseIntAcceptsPlus
    addToMaximum addToMinimum addBelowMinimum subtractToMaximum subtractAboveMaximum
    multiplyValuesToMinimum multiplyAboveMaximum multiplyToMaximum
    multiplyMinimumByMinusOne multiplyMinimumByItself productZeroIsPositive
    lengthCountsScalars combiningMarksStaySeparate noNormalization
    indexReturnsOneScalar indexPastEnd negativeIndex escapes sliceUsesScalars
    sliceClamps sliceReversed trimAscii trimKeepsOtherSpaces replaceDoesNotOverlap
    replaceEmptyNeedle replacementIsLiteral needleIsLiteral emptyNeedleMatches
    toStringScalars interpolation iteration operandsRunLeftToRight
    argumentsRunLeftToRight tupleItemsRunLeftToRight fieldsRunInWrittenOrder
    updateFieldsRunInWrittenOrder namedArgumentsRunInParameterOrder
    discardedValuesStillFault andSkipsRight orSkipsRight fallbackIsLazy branchIsLazy
    pipelinePassesFirstArgument namedArguments shadowingEndsWithBlock
    assignmentReachesOuterBlock returnLeavesNestedExpression returnLeavesLoop
    returnInsideAddition faultBeforeReturn continueInsideCondition emptyRange
    inclusiveRange breakAndContinueUseInnerLoop tupleAssignmentReadsFirst
    deepestCall tooManyCalls unitResult skippedReturnContinues
    skippedReturnContinuesOr takenReturnInAnd returnOnTheRightKeepsBool
    returnBeforeCall returnBeforeSecondArgument returnBeforeUnresolvedCall
    returnBeforeBranches returnBeforeLoop returnInsideTuple returnInsideOption
    breakInInnerCondition skippedTailMayDiffer skippedReturnMayDiffer
    skippedCodeSeesBindings skippedArrowKeepsItsType skippedAfterBreak
    returnBeforeFallback returnBeforeCatch returnBeforeMatch updateLeavesOriginal
    recordsCompareByValue recursiveEnum importedEnum stringPatterns tuplePatterns
    nestedDestructuring recordDestructuring singletonTuple singletonTuplePattern
    propagatesOk firstErrorWins catchDoesNotHideFaults catchRecovers
    unusedEnumParameter propagateThenFallBack privateFunctionInfersResult
    mutualRecursion nestedGenericRecords returnsOnEveryPath unreachableArmIsAllowed
    shadowingMayChangeType defaultRemainderAndMinimum refinementMinimum
    leadingZeroIsDecimal commentsDoNotNest escapeIsOneScalar templateInsertsValues
    operatorContinuesLine semicolonEndsStatement multiplicationFirst
    subtractionGroupsLeft andBeforeOr prefixBeforeComparison sumBeforeRange
    fallbackGroupsRight initializerSeesOuterName assignmentKeepsOtherNames
    swapReadsBothFirst blockHasValue leavingBranchHasNoType inclusiveRangeSums
    inclusiveRangeNeedsNextInt loopsStopEarly defaultsAndNames dotAndPipelineCalls
    additionOverflows minimumIsALiteral divisionDropsFraction remainderFollowsLeft
    divisionByZeroFaults lengthIsInScalars indexIsInScalars updateMakesNewRecord
    optionalField nestedTuplePattern propagationTakesPayload firstErrorIsReturned
    operandsReadInOrder namedArgumentsFollowParameters compoundAssignmentReadsFirst
    skippedSideNeverRuns firstFaultWins catchDoesNotStopFaults
";

#[cfg(feature = "cranelift")]
#[test]
fn fast_builds_follow_the_specification() {
    let programs: Vec<_> = cases()
        .into_iter()
        .filter_map(|case| {
            let text = source(case.topic).replacen(
                &format!("export fn {}(", case.name),
                "export fn main(",
                1,
            );
            let mut compiler = Compiler::new();
            compiler
                .add_source("lib/shapes.ubi", source("lib/shapes"))
                .unwrap();
            let entry = format!("{}.ubi", case.topic);
            compiler.add_source(&entry, text.as_str()).unwrap();
            compiler.native_object(&entry).ok().map(|_| (case, text))
        })
        .collect();
    let names: Vec<_> = programs.iter().map(|(case, _)| &*case.name).collect();
    assert_eq!(names, FAST.split_whitespace().collect::<Vec<_>>());

    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ubi-home");
    let check = |folder: &Folder, case: &Case, text: &str| {
        let Case { name, expected, .. } = case;
        folder.write("main.ubi", text);
        let build = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&folder.0)
            .env("UBI_HOME", &home)
            .args(["build", "main.ubi", "--backend", "native", "--fast"])
            .output()
            .unwrap();
        success(&build);
        assert!(build.stderr.is_empty(), "{name} fell back: {build:?}");
        let app = format!(".ubi-build/ubi-app{}", std::env::consts::EXE_SUFFIX);
        let output = Command::new(folder.0.join(app)).output().unwrap();
        let printed = String::from_utf8(output.stdout).unwrap();
        let actual = match output.status.code() {
            Some(0) if expected.starts_with("string") => {
                format!("string {:?}", printed.strip_suffix('\n').unwrap())
            }
            Some(0) if expected.starts_with("number") => {
                number(printed.trim_end().parse().unwrap())
            }
            Some(0) if printed == "\n" => "unit".into(),
            Some(0) => format!("bool {}", printed.trim_end()),
            Some(1) if printed.is_empty() => {
                let error = String::from_utf8(output.stderr).unwrap();
                format!("fault {}", error.trim_end())
            }
            _ => panic!("{name}: {:?} {printed:?}", output.status),
        };
        assert_eq!(&actual, expected, "{name}");
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for worker in 0..4 {
            let (next, check, programs) = (&next, &check, &programs);
            scope.spawn(move || {
                let folder = Folder::new(&format!("fast-{worker}"));
                folder.write("lib/shapes.ubi", &source("lib/shapes"));
                while let Some((case, text)) =
                    programs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    check(&folder, case, text);
                }
            });
        }
    });
}

#[test]
fn webassembly_follows_the_specification() {
    let target = "wasm32-unknown-unknown";
    let installed = Command::new("rustc")
        .args(["--print", "target-libdir", "--target", target])
        .output()
        .unwrap();
    if !Path::new(String::from_utf8(installed.stdout).unwrap().trim()).is_dir() {
        eprintln!("{target} is not installed; skipping WebAssembly conformance");
        return;
    }
    let folder = Folder::new("wasm");
    let source = rust_cases(&folder)
        + "static mut OUT: Vec<u8> = Vec::new();
        #[no_mangle] pub extern \"C\" fn run(index: usize) -> i32 {
            let Some(result) = case(index) else { return -1 };
            unsafe { OUT = result.into_bytes(); (*std::ptr::addr_of!(OUT)).len() as i32 }
        }
        #[no_mangle] pub extern \"C\" fn byte(at: usize) -> u8 {
            unsafe { (*std::ptr::addr_of!(OUT))[at] }
        }";
    folder.write("main.rs", &source);
    folder.run(
        "rustc",
        &[
            "--edition=2021",
            "--cap-lints=allow",
            "-O",
            "main.rs",
            "-o",
            "app.wasm",
            "--target",
            target,
            "--crate-type=cdylib",
            "-Clink-arg=-zstack-size=8388608",
        ],
    );
    folder.write(
        "verify.mjs",
        "import fs from 'node:fs';
        const module = new WebAssembly.Module(fs.readFileSync('app.wasm'));
        const out = [];
        for (let index = 0; ; index++) {
            // A trap can leave an instance unusable, so each program gets its own.
            const { run, byte } = new WebAssembly.Instance(module).exports;
            try {
                const length = run(index);
                if (length < 0) break;
                out.push(Buffer.from(Array.from({ length }, (_, at) => byte(at))).toString());
            } catch (error) { out.push('trap ' + error.message); }
        }
        console.log(JSON.stringify(out));",
    );
    let results: Vec<String> = serde_json::from_str(&folder.run("node", &["verify.mjs"])).unwrap();
    compare("WebAssembly", results);
}

#[test]
fn side_effects_run_in_order_and_stop_at_a_fault() {
    let mut compiler = Compiler::new();
    compiler.add_source("main.ubi", EFFECTS).unwrap();

    let lines = Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = lines.clone();
    let host = ProgramHost {
        console: Box::new(move |line| {
            log.borrow_mut().push(line.to_owned());
            Ok(())
        }),
        storage: None,
    };
    let fault = compiler
        .runtime()
        .unwrap()
        .run_program("main.ubi", &[], host)
        .expect_err("the program divides by zero");
    assert!(fault.0.starts_with("UBI-R0002"), "{fault}");
    assert_eq!(*lines.borrow(), EFFECT_LINES);

    let expected = json!([EFFECT_LINES, "UBI-R0002"]);
    let folder = Folder::new("effects");
    folder.javascript(&compiler);
    folder.write(
        "verify.mjs",
        "import { main } from './main.mjs';
        import { createConsoleCapability } from './.ubi-host.mjs';
        const lines = [];
        const log = createConsoleCapability(line => { lines.push(line); return JSON.stringify({ tag: 'Ok', values: [null] }); });
        let code = null;
        try { main(log); } catch (error) { code = error.code ?? String(error); }
        console.log(JSON.stringify([lines, code]));",
    );
    let output: Json = serde_json::from_str(&folder.run("node", &["verify.mjs"])).unwrap();
    assert_eq!(output, expected, "JavaScript");

    folder.write("ubi.rs", &rust(&compiler, "main.ubi"));
    folder.write(
        "main.rs",
        "mod ubi;
        fn main() {
            let log: ubi::Console = std::rc::Rc::new(|line| { println!(\"{line}\"); Ok(()) });
            println!(\"{}\", ubi::ubi_main(log).err().unwrap().code);
        }",
    );
    let app = format!("app{}", std::env::consts::EXE_SUFFIX);
    folder.run(
        "rustc",
        &["--edition=2021", "--cap-lints=allow", "main.rs", "-o", &app],
    );
    let output = folder.run(folder.0.join(&app).to_str().unwrap(), &[]);
    let actual: Vec<_> = output.lines().collect();
    assert_eq!(actual, [&EFFECT_LINES[..], &["UBI-R0002"]].concat(), "Rust");

    // WebAssembly has no console, so the build must say so instead of dropping output.
    let (checked, source) = compiler.rust_source("main.ubi", ubi_lang::RustTarget::Wasm);
    assert!(source.is_none());
    assert!(checked.diagnostics.iter().any(|d| d.code == "UBI0091"));
}

#[test]
fn invalid_programs_are_rejected_before_any_backend_runs() {
    let text = fs::read_to_string(folder().join("rejected.txt")).unwrap();
    let mut text = text.replace("\r\n", "\n");
    for (index, (label, program)) in examples().iter().enumerate() {
        if !label.is_empty() {
            let code = label
                .strip_prefix("reject ")
                .unwrap_or_else(|| panic!("unknown example label: {label}"));
            write!(
                text,
                "\n## {code} SPEC.md example {}\n{program}\n",
                index + 1
            )
            .unwrap();
        }
    }
    let mut seen = BTreeSet::new();
    let mut wrong = String::new();
    for section in text.split("\n## ").skip(1) {
        let (title, program) = section.split_once('\n').unwrap();
        assert!(seen.insert(title), "{title} appears twice");
        // A comment for the next group is not part of this program.
        let program = program.split("\n# ").next().unwrap();
        let mut compiler = Compiler::new();
        let mut place = None;
        for (index, file) in program.split("\n--- ").enumerate() {
            let (name, marked) = match index {
                0 => ("main.ubi", file),
                _ => file.split_once('\n').unwrap(),
            };
            if let Some(start) = marked.find('«') {
                let end = marked.find('»').unwrap() - '«'.len_utf8();
                place = Some((name.to_owned(), start, end));
            }
            compiler
                .add_source(name, marked.replace(['«', '»'], ""))
                .unwrap();
        }
        let code = title.split(' ').next().unwrap();
        let errors: Vec<_> = compiler
            .check()
            .diagnostics
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .collect();
        let found = errors.iter().any(|d| {
            let span = &d.primary;
            d.code == code
                && place.as_ref().is_none_or(|(file, start, end)| {
                    (file, start, end) == (&span.source_id, &span.start, &span.end)
                })
        });
        if !found {
            let errors: Vec<_> = errors
                .iter()
                .map(|d| format!("{} {}..{}", d.code, d.primary.start, d.primary.end))
                .collect();
            writeln!(wrong, "{title}: wanted {place:?}, got {errors:?}").unwrap();
        }
        let built = compiler.runtime().is_ok()
            || compiler.build().javascript.is_some()
            || compiler.build_rust("main.ubi").1.is_some();
        if built {
            writeln!(wrong, "{title}: a backend still produced output").unwrap();
        }
    }
    assert!(!seen.is_empty());
    assert!(
        wrong.is_empty(),
        "the checker disagrees with SPEC.md:\n{wrong}"
    );
}
