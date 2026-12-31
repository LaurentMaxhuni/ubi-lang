use std::time::Instant;

use ubi_lang::{Compiler, ParseCache};

/// Small functions spread over many modules, all reachable from `main.ubi`.
fn project(modules: usize, edit: usize, parses: ParseCache) -> (Compiler, usize) {
    let mut compiler = Compiler::with_parse_cache(parses);
    let mut lines = 0;
    let mut main = String::new();
    for m in 0..modules {
        let mut source: String = (0..40)
            .map(|f| {
                format!(
                    "export fn f{m}_{f}(a: int, b: int) -> int {{\n  let c = a + b;\n  if (c > {f}) {{\n    c - {m}\n  }} else {{\n    c + 1\n  }}\n}}\n\n"
                )
            })
            .collect();
        if m == 1 {
            source += &format!("fn edited() -> int {{ {edit} }}\n");
        }
        lines += source.lines().count();
        compiler.add_source(format!("m{m}.ubi"), source).unwrap();
        main += &format!("import {{ f{m}_0 }} from \"./m{m}.ubi\";\n");
    }
    main += "export fn main() -> int { f0_0(1, 2) }\n";
    lines += main.lines().count();
    compiler.add_source("main.ubi", main).unwrap();
    (compiler, lines)
}

#[test]
fn a_project_with_250_modules_and_10_000_functions_checks_and_builds() {
    let (compiler, _) = project(250, 0, ParseCache::default());
    let build = compiler.build();
    assert!(build.diagnostics.is_empty(), "{:?}", build.diagnostics);
    assert_eq!(build.javascript.unwrap().len(), 251);
}

/// Records, lists, options, callbacks and a chain of imports.
fn app(modules: usize, body: &str) -> (Vec<(String, String)>, usize) {
    let files: Vec<_> = (0..modules)
        .map(|m| {
            let mut source = String::new();
            if m > 0 {
                source += &format!(
                    "import {{ Row{0}, total{0}_0 }} from \"./m{0}.ubi\";\nfn above(row: Row{0}) -> int {{ total{0}_0([row]) }}\n",
                    m - 1
                );
            }
            source += &format!("export record Row{m} {{ id: int, name: string, tags: List<string> }}\n");
            for f in 0..30 {
                source += &format!(
                    "export fn total{m}_{f}(rows: List<Row{m}>) -> int {{\n  let named = filter(rows, (row) => length(row.name) > {f});\n  let ids = map(named, (row) => row.id);\n  match (ids[0]) {{\n    Option.Some(id) => id + fold(ids, 0, (sum, id) => sum + id),\n    _ => length(named)\n  }}\n}}\n\n"
                );
            }
            if m == modules / 2 {
                source += &format!("fn edited() -> int {{ {body} }}\n");
            }
            (format!("m{m}.ubi"), source)
        })
        .collect();
    let lines = files.iter().map(|(_, source)| source.lines().count()).sum();
    (files, lines)
}

#[test]
#[ignore = "release check benchmark"]
fn benchmark_app_recheck() {
    let check = |body: &str, parses: ParseCache| {
        let (files, lines) = app(300, body);
        let mut compiler = Compiler::with_parse_cache(parses);
        for (id, source) in files {
            compiler.add_source(id, source).unwrap();
        }
        let start = Instant::now();
        assert_eq!(compiler.check().diagnostics, []);
        (start.elapsed(), compiler.checked_functions(), lines)
    };
    for (kind, body) in [("body", "1 + N"), ("new type", "length([[N.5]])")] {
        let mut samples: Vec<_> = (0..7)
            .map(|edit| {
                let parses = ParseCache::default();
                let full = check("1", parses.clone());
                let again = check(&body.replace('N', &edit.to_string()), parses);
                (again.0, again.1, full.0, full.2)
            })
            .collect();
        samples.sort();
        let (again, checked, full, lines) = samples[3];
        println!(
            "{lines} lines, {kind} edit: {again:?} for {checked} functions, full check {full:?}"
        );
    }
}

#[test]
#[ignore = "release check benchmark"]
fn benchmark_large_project_check() {
    for modules in [50, 250] {
        for session in [false, true] {
            let mut lines = 0;
            let parses = ParseCache::default();
            project(modules, 7, parses.clone()).0.check();
            let mut samples: Vec<_> = (0..7)
                .map(|edit| {
                    let parses = if session {
                        parses.clone()
                    } else {
                        ParseCache::default()
                    };
                    let (compiler, count) = project(modules, edit, parses);
                    lines = count;
                    let start = Instant::now();
                    assert!(compiler.check().diagnostics.is_empty());
                    start.elapsed()
                })
                .collect();
            samples.sort();
            let kind = if session {
                "recheck after an edit"
            } else {
                "full check"
            };
            println!(
                "{modules} modules, {lines} lines: median {kind} {:?}",
                samples[3]
            );
        }
    }
}
