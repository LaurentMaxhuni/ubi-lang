use std::time::Instant;

use ubi_lang::Compiler;

/// Small functions spread over many modules, all reachable from `main.ubi`.
fn project(modules: usize, edit: usize) -> (Compiler, usize) {
    let mut compiler = Compiler::new();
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
    let (compiler, _) = project(250, 0);
    let build = compiler.build();
    assert!(build.diagnostics.is_empty(), "{:?}", build.diagnostics);
    assert_eq!(build.javascript.unwrap().len(), 251);
}

#[test]
#[ignore = "release check benchmark"]
fn benchmark_large_project_check() {
    for modules in [50, 250] {
        let mut lines = 0;
        let mut samples: Vec<_> = (0..7)
            .map(|edit| {
                let (compiler, count) = project(modules, edit);
                lines = count;
                let start = Instant::now();
                assert!(compiler.check().diagnostics.is_empty());
                start.elapsed()
            })
            .collect();
        samples.sort();
        println!(
            "{modules} modules, {lines} lines: median check {:?}",
            samples[3]
        );
    }
}
