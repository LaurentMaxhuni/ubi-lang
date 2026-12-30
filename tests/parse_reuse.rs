use ubi_lang::{Compiler, ParseCache};

type Files = Vec<(&'static str, String)>;

fn compile(files: &Files, parses: ParseCache) -> Compiler {
    let mut compiler = Compiler::with_parse_cache(parses);
    for (id, source) in files {
        compiler
            .add_source(*id, source.as_bytes().to_vec())
            .unwrap();
    }
    compiler
}

/// Reusing parsed files must never change what a fresh compiler reports.
fn same_as_fresh(step: &str, files: &Files, parses: &ParseCache) -> usize {
    let reused = compile(files, parses.clone());
    let fresh = compile(files, ParseCache::default());
    assert_eq!(reused.check(), fresh.check(), "check after {step}");
    assert_eq!(reused.inspect(), fresh.inspect(), "inspect after {step}");
    assert_eq!(reused.build(), fresh.build(), "build after {step}");
    reused.check().diagnostics.len()
}

#[test]
fn edits_match_a_fresh_compiler() {
    let mut files: Files = vec![
        (
            "main.ubi",
            r#"import { Task, make, twice } from "./lib.ubi";
import { label } from "./label.ubi";
export fn main() -> string {
  let task: Task = make(title: "a");
  label(task.title, twice(2))
}
"#
            .into(),
        ),
        (
            "lib.ubi",
            r#"export record Task { id: int, title: string }
export fn make(title: string, id: int = 1) -> Task { Task { id: id, title: title } }
export fn twice(n: int) -> int { n.double() }
fn double(n: int) -> int { n * 2 }
"#
            .into(),
        ),
        (
            "label.ubi",
            "export fn label(name: string, n: int) -> string { name + toString(n) }\n".into(),
        ),
    ];
    let parses = ParseCache::default();
    assert_eq!(same_as_fresh("start", &files, &parses), 0);
    let original = files.clone();

    // (step, file, from, to, whether the project still compiles)
    for (step, file, from, to, valid) in [
        ("a body edit", 1, "n * 2", "n * 3", true),
        ("a changed default", 1, "id: int = 1", "id: int = 7", true),
        ("a removed default", 1, "id: int = 7", "id: int", false),
        ("a restored default", 1, "id: int)", "id: int = 7)", true),
        ("broken syntax", 2, "{ name", "{{{ name", false),
        ("repaired syntax", 2, "{{{ name", "{ name", true),
        ("a renamed export", 2, "fn label", "fn caption", false),
        (
            "the new name imported",
            0,
            "{ label }",
            "{ caption }",
            false,
        ),
        ("the new name called", 0, "label(task", "caption(task", true),
        (
            "a changed type",
            1,
            "title: string }",
            "title: int }",
            false,
        ),
        (
            "a removed import",
            0,
            "import { caption } from \"./label.ubi\";\n",
            "",
            false,
        ),
    ] {
        assert!(files[file].1.contains(from), "{step}");
        files[file].1 = files[file].1.replacen(from, to, 1);
        let problems = same_as_fresh(step, &files, &parses);
        assert_eq!(problems == 0, valid, "{step}");
    }

    // Undo everything, then drop a file the project no longer supplies.
    assert_eq!(same_as_fresh("undo", &original, &parses), 0);
    let mut removed = original;
    removed.pop();
    assert_ne!(same_as_fresh("a deleted file", &removed, &parses), 0);
}
