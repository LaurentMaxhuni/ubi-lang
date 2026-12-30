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
