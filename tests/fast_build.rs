//! `ubi build --backend native --fast` must act like the interpreter and generated Rust.
#![cfg(feature = "cranelift")]
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ubi_lang::Compiler;

struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ubi-fast-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn build(&self, source: &str, options: &[&str]) -> Output {
        fs::write(self.0.join("main.ubi"), source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&self.0)
            .env(
                "UBI_HOME",
                Path::new(env!("CARGO_TARGET_TMPDIR")).join("ubi-home"),
            )
            .args(["build", "main.ubi", "--backend", "native"])
            .args(options)
            .output()
            .unwrap();
        assert!(output.status.success(), "{source}\n{output:?}");
        output
    }

    fn run(&self) -> (Option<i32>, String, String) {
        let app = format!(".ubi-build/ubi-app{}", std::env::consts::EXE_SUFFIX);
        let output = Command::new(self.0.join(app)).output().unwrap();
        (
            output.status.code(),
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    }

    /// Builds without rustc and runs the program.
    fn fast(&self, source: &str) -> (Option<i32>, String, String) {
        let build = self.build(source, &["--fast"]);
        assert!(build.stderr.is_empty(), "fell back: {source}\n{build:?}");
        self.run()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn output_and_exit_codes_match_generated_rust() {
    let p = Project::new("output");
    for source in [
        "export fn main() -> int { -7 % 4 }",
        "export fn main() -> bool { 3 > 2 }",
        "fn quiet(n: int) -> unit { if (n > 0) { quiet(n - 1); } }\nexport fn main() -> unit { quiet(3); }",
        "fn id(n: int) -> int { n }\nexport fn main() -> int { id(2147483647) + 1 }",
        "fn id(n: int) -> int { n }\nexport fn main() -> int { 1 / id(0) }",
        r#"fn twice(s: string) -> string { s + s } export fn main() -> string { twice("a💧") }"#,
        r#"export fn main() -> string { "" }"#,
        "fn deep(n: int) -> int { deep(n + 1) }\nexport fn main() -> int { deep(0) }",
    ] {
        let fast = p.fast(source);
        assert!(p.build(source, &[]).stderr.is_empty());
        assert_eq!(fast, p.run(), "{source}");
    }
}

#[test]
fn unsupported_programs_use_rust() {
    let p = Project::new("fallback");
    let source =
        "fn unused() -> string { \"x\" }\nexport fn main() -> int {\n    length([1, 2, 3])\n}";
    let build = p.build(source, &["--fast"]);
    assert_eq!(
        String::from_utf8(build.stderr).unwrap(),
        "Compiled with Rust instead: main.ubi:3: `length`\n"
    );
    assert_eq!(p.run(), (Some(0), "3\n".into(), String::new()));
    // JSON output stays free of notes.
    let build = p.build(source, &["--fast", "--json"]);
    assert!(build.stderr.is_empty(), "{build:?}");
    // What `main` cannot reach does not matter.
    let unused = "fn unused() -> string { \"x\" }\nexport fn main() -> int { 3 }";
    assert_eq!(p.fast(unused).1, "3\n");
}

#[test]
fn errors_are_reported_and_keep_the_previous_program() {
    let p = Project::new("errors");
    p.fast("export fn main() -> int { 1 }");
    for (source, code) in [
        ("export fn main() -> int { true }", "UBI"),
        ("export fn other() -> int { 1 }", "UBI0091"),
    ] {
        fs::write(p.0.join("main.ubi"), source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ubi"))
            .current_dir(&p.0)
            .args(["build", "main.ubi", "--backend", "native", "--fast"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains(code));
        assert_eq!(p.run().1, "1\n");
    }
}

/// Windows grows a stack one page at a time, and every frame here is larger than a page.
#[test]
fn large_frames_reach_the_call_limit() {
    let p = Project::new("frames");
    let mut source = String::from("fn big(n: int) -> int {\n");
    for i in 0..700 {
        writeln!(source, "    let v{i} = n * {} - {i};", i % 7).unwrap();
    }
    source.push_str("    let rest = if (n == 0) { 0 } else { big(n - 1) };\n    var sum = rest;\n");
    // Reading them after the call keeps every value on the stack.
    for i in 0..700 {
        writeln!(source, "    sum = (sum + v{i}) % 1000;").unwrap();
    }
    source.push_str("    sum\n}\nexport fn main() -> int { big(LAST) }\n");
    let last = source.replace("LAST", "998");
    let mut compiler = Compiler::new();
    compiler.add_source("main.ubi", last.as_str()).unwrap();
    assert!(compiler.native_object("main.ubi").is_ok());
    assert_eq!(p.fast(&last).0, Some(0));
    let (code, _, error) = p.fast(&source.replace("LAST", "999"));
    assert_eq!((code, error.trim_end()), (Some(1), "UBI-R0005"));
}

/// Writes random programs that always end.
struct Random(u64);

impl Random {
    fn next(&mut self, below: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % below
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.next(items.len() as u64) as usize]
    }

    fn int(&mut self, depth: u32, function: u64) -> String {
        let leaf = depth == 0;
        match self.next(if leaf { 5 } else { 15 }) {
            0 => self
                .pick(&["0", "1", "-1", "7", "2147483647", "(-2147483648)", "46341"])
                .into(),
            1 | 2 => "a".into(),
            3 => "b".into(),
            4 => "x".into(),
            5..=8 => {
                let operator = self.pick(&["+", "-", "*", "/", "%"]);
                let left = self.int(depth - 1, function);
                format!("({left} {operator} {})", self.int(depth - 1, function))
            }
            9 => format!("(-{})", self.int(depth - 1, function)),
            10 | 11 if function > 0 => {
                let callee = self.next(function);
                let first = self.int(depth - 1, function);
                format!("f{callee}({first}, {})", self.int(depth - 1, function))
            }
            10 | 11 => format!("{{ x = {}; x }}", self.int(depth - 1, function)),
            12 => format!("length({})", self.text(depth - 1, function)),
            13 => {
                let text = self.text(depth - 1, function);
                format!("indexOf({text}, {})", self.text(depth - 1, function))
            }
            _ => {
                let test = self.bool(depth - 1, function);
                let yes = self.int(depth - 1, function);
                let no = self.int(depth - 1, function);
                match self.next(4) {
                    0 => format!("(if ({test}) {{ return {yes}; }} else {{ {no} }})"),
                    _ => format!("(if ({test}) {{ {yes} }} else {{ {no} }})"),
                }
            }
        }
    }

    fn bool(&mut self, depth: u32, function: u64) -> String {
        if depth == 0 {
            return self.pick(&["true", "false", "(a < b)", "(x == 0)"]).into();
        }
        match self.next(8) {
            0 => format!("(!{})", self.bool(depth - 1, function)),
            6 => {
                let text = self.text(depth - 1, function);
                format!("contains({text}, {})", self.text(depth - 1, function))
            }
            7 => {
                let operator = self.pick(&["==", "!="]);
                let left = self.text(depth - 1, function);
                format!("({left} {operator} {})", self.text(depth - 1, function))
            }
            1 | 2 => {
                let operator = self.pick(&["&&", "||", "==", "!="]);
                let left = self.bool(depth - 1, function);
                format!("({left} {operator} {})", self.bool(depth - 1, function))
            }
            _ => {
                let operator = self.pick(&["<", "<=", ">", ">=", "==", "!="]);
                let left = self.int(depth - 1, function);
                format!("({left} {operator} {})", self.int(depth - 1, function))
            }
        }
    }

    fn text(&mut self, depth: u32, function: u64) -> String {
        if depth == 0 {
            return self
                .pick(&["s", "s", r#""""#, r#""a💧""#, r#"" λb ""#])
                .into();
        }
        let inner = self.text(depth - 1, function);
        let other = self.text(depth - 1, function);
        // Slices keep repeated strings short.
        match self.next(9) {
            0 | 1 => format!("slice({inner} + {other}, 0, 9)"),
            2 => format!("toString({})", self.int(depth - 1, function)),
            3 => format!("trim({inner})"),
            4 => format!("{{ s = {inner}; s }}"),
            5 => format!("slice({inner}, {}, 3)", self.int(depth - 1, function)),
            6 => format!("slice(replace({inner}, {other}, {inner}), 0, 9)"),
            7 => format!(
                "({inner} + (if ({}) {{ return x; }} else {{ {other} }}))",
                self.bool(1, function)
            ),
            _ => format!(
                "(if ({}) {{ {inner} }} else {{ {other} }})",
                self.bool(depth - 1, function)
            ),
        }
    }

    fn program(&mut self) -> String {
        let mut source = String::new();
        for function in 0..4 {
            let start = self.pick(&["a", "(a - b)", "(b * 3)", "2147483647"]);
            writeln!(source, "fn f{function}(a: int, b: int) -> int {{").unwrap();
            writeln!(source, "    let mut x = {start};").unwrap();
            let text = self.pick(&[r#""""#, r#""xλ""#, "toString(a)"]);
            writeln!(source, "    let mut s = {text};").unwrap();
            for n in 0..self.next(3) {
                let test = self.bool(2, function);
                let exit = self.pick(&["break", "continue", "return x"]);
                let value = self.int(2, function);
                let text = self.text(2, function);
                let header = match self.next(3) {
                    2 => r#"for (c in s + "é!")"#.into(),
                    0 => format!("for (i in range(-2, {}))", self.next(5)),
                    _ => format!("let mut n{n} = 0;\n    while ({{ n{n} += 1; n{n} < 5 }})"),
                };
                writeln!(
                    source,
                    "    {header} {{ let t = s; s = {text}; if ({test}) {{ {exit}; }} x = {value}; s = t; }}"
                )
                .unwrap();
            }
            writeln!(source, "    {}\n}}", self.int(3, function)).unwrap();
        }
        let (a, b) = (self.next(9), self.pick(&["3", "-5", "2147483647"]));
        writeln!(source, "export fn main() -> int {{ f3({a}, {b}) }}").unwrap();
        source
    }
}

/// The real runtime, except that it prints how many bytes `main` left allocated.
fn counted_runtime() -> String {
    let entry = "unsafe { ubi_entry(&mut value) }";
    let runtime = include_str!("../src/native_runtime.rs.in");
    assert_eq!(runtime.matches(entry).count(), 1);
    let runtime = runtime.replace(
        entry,
        r#"{
            let before = LIVE.load(Relaxed);
            let kind = unsafe { ubi_entry(&mut value) };
            println!("left {}", LIVE.load(Relaxed) - before);
            kind
        }"#,
    );
    format!(
        "#![no_main]
        #![allow(dead_code)]
        {runtime}
        {}
        use std::alloc::{{GlobalAlloc, Layout, System}};
        use std::sync::atomic::{{AtomicIsize, Ordering::Relaxed}};
        static LIVE: AtomicIsize = AtomicIsize::new(0);
        struct Counted;
        #[global_allocator]
        static ALLOCATOR: Counted = Counted;
        unsafe impl GlobalAlloc for Counted {{
            unsafe fn alloc(&self, layout: Layout) -> *mut u8 {{
                LIVE.fetch_add(layout.size() as isize, Relaxed);
                System.alloc(layout)
            }}
            unsafe fn dealloc(&self, place: *mut u8, layout: Layout) {{
                LIVE.fetch_sub(layout.size() as isize, Relaxed);
                System.dealloc(place, layout)
            }}
        }}",
        include_str!("../src/numeric.rs")
    )
}

#[test]
fn strings_are_released_on_every_path() {
    let handwritten = r#"
fn look(text: string, stop: int) -> string {
    let mut seen = "";
    for (c in text + "-") {
        let next = c + seen;
        if (length(seen) == stop) { return next + { if (stop == 2) { return seen; } "x" }; }
        if (c == " ") { continue; }
        while (contains(next, "b")) {
            let inner = next + "!";
            seen = inner + { if (stop == 5) { break; } "y" };
            if (length(inner) > 1) { break; }
        }
        seen = next;
    }
    seen;
    { let seen = "inner"; toString(seen); }
    slice(seen, 1, 3)
}
export fn main() -> int {
    let mut total = 0;
    for (i in 0..8) { total += length(look("a b💧bc", i)); }
    total
}"#;
    let random = (0..12).map(|seed| Random(seed).program());
    let p = Project::new("leaks");
    fs::write(p.0.join("main.rs"), counted_runtime()).unwrap();
    let mut checked = 0;
    for source in std::iter::once(handwritten.to_owned()).chain(random) {
        let mut compiler = Compiler::new();
        compiler.add_source("main.ubi", source.as_str()).unwrap();
        let runtime = compiler.runtime().unwrap();
        // A fault ends the program without releasing anything.
        let Ok(expected) = runtime.invoke("main.ubi", "main", &[]) else {
            continue;
        };
        checked += 1;
        let object = compiler.native_object("main.ubi").unwrap();
        fs::write(p.0.join("program.o"), object).unwrap();
        let app = p.0.join(format!("counted{}", std::env::consts::EXE_SUFFIX));
        let link = Command::new("rustc")
            .current_dir(&p.0)
            .args(["--edition=2021", "main.rs", "-Clink-arg=program.o", "-o"])
            .arg(&app)
            .output()
            .unwrap();
        assert!(link.status.success(), "{link:?}");
        let output = Command::new(&app).output().unwrap();
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            format!("left 0\n{expected}\n"),
            "{source}"
        );
    }
    assert!(checked > 3, "only {checked} programs ran");
}

#[test]
fn random_programs_match_the_interpreter() {
    let p = Project::new("random");
    let (mut values, mut faults) = (0, 0);
    for seed in 0..60 {
        let source = Random(seed).program();
        let mut compiler = Compiler::new();
        compiler.add_source("main.ubi", source.as_str()).unwrap();
        let runtime = compiler
            .runtime()
            .unwrap_or_else(|e| panic!("{e:?}\n{source}"));
        let expected = match runtime.invoke("main.ubi", "main", &[]) {
            Ok(value) => {
                values += 1;
                (Some(0), format!("{value}\n"), String::new())
            }
            Err(error) => {
                faults += 1;
                let code = error.0.split(':').next().unwrap();
                (Some(1), String::new(), format!("{code}\n"))
            }
        };
        assert_eq!(p.fast(&source), expected, "seed {seed}\n{source}");
    }
    assert!(
        values > 10 && faults > 10,
        "{values} values, {faults} faults"
    );
}
