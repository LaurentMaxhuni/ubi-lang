use ubi_lang::{Compiler, ParseCache, RustTarget};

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

/// Reusing earlier work must never change what a fresh compiler reports.
fn same_as_fresh(step: &str, files: &Files, parses: &ParseCache) -> usize {
    let reused = compile(files, parses.clone());
    let fresh = compile(files, ParseCache::default());
    assert_eq!(reused.check(), fresh.check(), "check after {step}");
    assert_eq!(reused.inspect(), fresh.inspect(), "inspect after {step}");
    assert_eq!(reused.build(), fresh.build(), "build after {step}");
    let rust = |compiler: &Compiler| compiler.rust_source("main.ubi", RustTarget::Library);
    assert_eq!(rust(&reused), rust(&fresh), "Rust after {step}");
    for (id, source) in files {
        assert_eq!(
            reused.binding_hints(id),
            fresh.binding_hints(id),
            "hints in {id} after {step}"
        );
        for offset in 0..source.len() {
            assert_eq!(
                reused.local_references(id, offset),
                fresh.local_references(id, offset),
                "locals at {id}:{offset} after {step}"
            );
            assert_eq!(
                reused.function_references(id, offset),
                fresh.function_references(id, offset),
                "references at {id}:{offset} after {step}"
            );
        }
    }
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

/// Functions checked again after one edit, and the problems it causes.
fn edit(files: &mut Files, parses: &ParseCache, file: &str, from: &str, to: &str) -> [usize; 2] {
    let source = &mut files.iter_mut().find(|(id, _)| *id == file).unwrap().1;
    assert_eq!(source.matches(from).count(), 1, "{from}");
    *source = source.replacen(from, to, 1);
    let step = format!("`{from}` became `{to}`");
    [
        checked_functions(files, parses),
        same_as_fresh(&step, files, parses),
    ]
}

/// Uses its own copy of the earlier results, so a comparison can still follow.
fn checked_functions(files: &Files, parses: &ParseCache) -> usize {
    compile(files, parses.snapshot()).checked_functions()
}

fn valid(step: &str, files: &Files, parses: &ParseCache) {
    let problems = compile(files, ParseCache::default()).check().diagnostics;
    assert!(problems.is_empty(), "{step}: {problems:?}");
    same_as_fresh(step, files, parses);
}

fn library_project() -> Files {
    vec![
        (
            "main.ubi",
            r#"import { area, sides } from "./shapes.ubi";
import { glue, note, first, plain } from "./text.ubi";
export fn main() -> string { glue(toString(area(2)), "!") }
export fn head() -> Option<bool> { first([true]) }
export fn report(c: Console) -> Result<unit, HostError> effects(console) { note(c, "done") }
export fn total() -> int { plain() + fold(sides(), 0, (a, b) => a + b) }
"#
            .into(),
        ),
        (
            "shapes.ubi",
            r#"export fn area(size: int) -> int { square(size) }
fn square(n: int) { n * n }
export fn sides() -> List<int> { [1, 2] }
"#
            .into(),
        ),
        (
            "text.ubi",
            r#"export fn glue(a: string, b: string, times: int = 1) -> string { a + b + toString(times) }
export fn note(c: Console, message: string) -> Result<unit, HostError> effects(console) { consoleLog(c, message) }
export fn plain() -> int { 1 }
export fn first<T: Equatable>(items: List<T>) -> Option<T> { items[0] }
"#
            .into(),
        ),
        (
            "wide.ubi",
            r#"fn pairs() -> int { let (n, _) = (1, "a"); n }
fn options() -> int { let o = Option.Some(1.5); match (o) { Option.Some(_) => 1, _ => 2 } }
fn nested() -> int { let n = [[true]]; length(n) }
"#
            .into(),
        ),
    ]
}

#[test]
fn an_edit_rechecks_only_the_modules_it_affects() {
    let parses = ParseCache::default();
    let mut files = library_project();
    assert_eq!(checked_functions(&files, &parses), 14);
    valid("start", &files, &parses);
    assert_eq!(checked_functions(&files, &parses), 0);

    let mut step = |file: &str, from: &str, to: &str| edit(&mut files, &parses, file, from, to);
    // A body, then a comment that only moves code. Callers keep their results.
    assert_eq!(step("shapes.ubi", "n * n", "n * n + 0"), [3, 0]);
    assert_eq!(
        step("shapes.ubi", "fn square", "// Area\nfn square"),
        [3, 0]
    );
    // The return type of a private function is inferred again.
    assert_eq!(step("shapes.ubi", "n * n + 0", "toString(n)")[1], 1);
    // Errors are fixed against the last valid check, not from the start.
    assert_eq!(step("shapes.ubi", "toString(n)", "n * 2"), [3, 0]);
    // Importers see parameters, defaults, their positions and effects.
    assert_eq!(step("text.ubi", "times: int = 1", "times: int = 2"), [8, 0]);
    assert_eq!(
        step("text.ubi", "export fn glue", "// Join\nexport fn glue"),
        [8, 0]
    );
    assert_eq!(step("main.ubi", "area(2)", "area(3)"), [4, 0]);
}

#[test]
fn interface_edits_match_a_fresh_compiler() {
    let parses = ParseCache::default();
    let mut files = library_project();
    valid("start", &files, &parses);

    // Each edit breaks an importer in another module, and undoing it repairs it.
    for (file, from, to) in [
        // One more effect, then one fewer.
        (
            "text.ubi",
            "fn plain() -> int {",
            "fn plain() -> int effects(console) {",
        ),
        ("main.ubi", "HostError> effects(console) {", "HostError> {"),
        ("text.ubi", "export fn plain", "export async fn plain"),
        (
            "shapes.ubi",
            "area(size: int)",
            "area(size: int, more: int)",
        ),
        (
            "shapes.ubi",
            "sides() -> List<int> { [1, 2] }",
            "sides() -> List<bool> { [true] }",
        ),
        ("text.ubi", "times: int = 1", "times: int"),
        ("text.ubi", "first<T: Equatable>", "first<T: Comparable>"),
        ("main.ubi", "first([true])", "first([() => 1])"),
        (
            "wide.ubi",
            "fn nested() -> int { let n",
            "fn pairs() -> int { let n",
        ),
    ] {
        assert_ne!(edit(&mut files, &parses, file, from, to)[1], 0, "{to}");
        assert_eq!(edit(&mut files, &parses, file, to, from)[1], 0, "{from}");
    }
}

#[test]
fn new_and_removed_types_match_a_fresh_compiler() {
    let parses = ParseCache::default();
    let mut files = library_project();
    valid("start", &files, &parses);
    let mut step = |file: &str, from: &str, to: &str| edit(&mut files, &parses, file, from, to)[1];
    for (file, from, to) in [
        ("shapes.ubi", "n * n", "{ let m = [(n, 2.5)]; n * length(m) }"),
        ("shapes.ubi", "[(n, 2.5)]", "[Option.Some([n])]"),
        ("shapes.ubi", "{ let m = [Option.Some([n])]; n * length(m) }", "n"),
        ("wide.ubi", "(1, \"a\")", "(1, [2.5])"),
        ("wide.ubi", "(1, [2.5])", "(1, \"a\")"),
        ("text.ubi", "export fn note", "export record Box<T> { value: T }\nexport fn note"),
        ("text.ubi", "consoleLog(c, message)", "let b = Box { value: [1.5] }; consoleLog(c, message)"),
        ("text.ubi", "[1.5]", "\"one\""),
        ("text.ubi", "let b = Box { value: \"one\" }; ", ""),
        ("text.ubi", "export record Box<T> { value: T }\n", ""),
        ("wide.ubi", "fn nested", "enum Tree<T> { Leaf(T), Node(List<Tree<T>>) }\nfn tree() -> int { let t = Tree.Node([Tree.Leaf(1)]); 1 }\nfn nested"),
        ("wide.ubi", "Tree.Leaf(1)", "Tree.Leaf(\"a\")"),
    ]
    {
        assert_eq!(step(file, from, to), 0, "{to}");
    }
}

#[test]
fn callback_field_calls_match_a_fresh_compiler() {
    let parses = ParseCache::default();
    let mut files: Files = vec![
        (
            "main.ubi",
            r#"import { Button, run } from "./button.ubi";
fn press(n: int) -> int { n + 1 }
export fn main() -> int { let b = Button { press: n => n * 2 }; b.press(4) + run(b) }
"#
            .into(),
        ),
        (
            "button.ubi",
            r#"export record Button { press: fn(int) -> int }
export fn run(b: Button) -> int { b.press(1) }
"#
            .into(),
        ),
        ("other.ubi", "export fn other() -> int { 1 }\n".into()),
    ];
    valid("start", &files, &parses);
    let mut step = |file: &str, from: &str, to: &str| edit(&mut files, &parses, file, from, to);
    assert_eq!(step("other.ubi", "{ 1 }", "{ 2 }")[1], 0);
    assert_eq!(step("main.ubi", "fn press", "// Moved\nfn press")[1], 0);
    assert_eq!(step("button.ubi", "press(1)", "press(2)")[1], 0);
    // Without the field, the same call means the function again.
    assert_ne!(
        step(
            "button.ubi",
            "record Button { press",
            "record Button { push"
        )[1],
        0
    );
    assert_eq!(
        step(
            "button.ubi",
            "record Button { push",
            "record Button { press"
        )[1],
        0
    );
}

/// Source files of a real project, including its installed packages.
fn sources(root: &std::path::Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut folders = vec![root.join("src"), root.join("ubi_modules")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "ubi") {
                let id = path.strip_prefix(root).unwrap().to_str().unwrap();
                let source = std::fs::read_to_string(&path).unwrap();
                found.push((id.replace('\\', "/"), source));
            }
        }
    }
    found.sort();
    found
}

/// Remove, repeat or move lines of real projects, often breaking them.
#[test]
fn random_edits_to_real_projects_match_a_fresh_compiler() {
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let mut random: u64 = 7;
    let mut next = |limit: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        (random % limit as u64) as usize
    };
    let mut reused = 0;
    let mut valid_edits = 0;
    for name in ["landing-page", "ui"] {
        let original = sources(&examples.join(name));
        assert!(!original.is_empty(), "{name}");
        let compiler = |files: &[(String, String)], parses: ParseCache| {
            let mut compiler = Compiler::with_parse_cache(parses);
            for (id, source) in files {
                compiler.add_source(id, source.as_bytes().to_vec()).unwrap();
            }
            compiler
        };
        let parses = ParseCache::default();
        let first = compiler(&original, parses.clone());
        assert!(first.check().diagnostics.is_empty(), "{name}");
        let all = first.checked_functions();
        let mut files = original.clone();
        for step in 0..60 {
            let file = next(files.len());
            let mut lines: Vec<_> = files[file].1.lines().map(str::to_owned).collect();
            let line = next(lines.len());
            match next(4) {
                0 => drop(lines.remove(line)),
                1 => lines.insert(line, "// moved".into()),
                2 => lines.insert(line, "fn added() -> List<List<int>> { [[1]] }".into()),
                _ => lines[line] = lines[line].replace("text(", "paragraph(").replace('1', "2"),
            }
            files[file].1 = lines.join("\n");
            let incremental = compiler(&files, parses.clone());
            let fresh = compiler(&files, ParseCache::default());
            let context = format!("{name} step {step}: {}:{line}", files[file].0);
            assert_eq!(incremental.check(), fresh.check(), "{context}");
            if fresh.check().diagnostics.is_empty() {
                assert_eq!(incremental.build(), fresh.build(), "{context}");
                valid_edits += 1;
                reused += usize::from(incremental.checked_functions() < all / 2);
            } else {
                files = original.clone();
            }
        }
    }
    assert!(
        valid_edits > 20 && reused > 10,
        "{valid_edits} valid, {reused} reused"
    );
}
