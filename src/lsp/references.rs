use super::*;

pub(super) struct Project {
    pub entry: String,
    pub files: BTreeMap<String, (String, String)>,
}
impl Workspace {
    pub(super) fn project(&self, uri: &str) -> Option<Project> {
        let path = file_path(uri).and_then(|p| canonical(&p))?;
        let root = self
            .roots
            .iter()
            .filter(|p| path.starts_with(p))
            .max_by_key(|p| p.components().count())?;
        let entry = path.strip_prefix(root).ok()?.to_str()?.replace('\\', "/");
        let mut files = self.scan_modules(root)?;
        if !files.contains_key(&entry) {
            files.insert(entry.clone(), (uri.into(), self.open.get(uri)?.clone()));
        }
        Some(Project { entry, files })
    }

    fn scan_modules(&self, root: &Path) -> Option<BTreeMap<String, (String, String)>> {
        let mut files = BTreeMap::new();
        let mut dirs = vec![root.to_owned()];
        let mut budget = 4096usize;
        let mut bytes = ubi_lang::MAX_PROJECT_BYTES;
        while let Some(dir) = dirs.pop() {
            for item in fs::read_dir(dir).ok()? {
                budget = budget.checked_sub(1)?;
                let item = item.ok()?;
                let name = item.file_name();
                let name = name.to_str()?;
                if name.starts_with('.') || matches!(name, "node_modules" | "target" | "dist") {
                    continue;
                }
                let ty = item.file_type().ok()?;
                if ty.is_dir() {
                    dirs.push(item.path());
                } else if ty.is_file() && name.ends_with(".ubi") {
                    let id = item
                        .path()
                        .strip_prefix(root)
                        .ok()?
                        .to_str()?
                        .replace('\\', "/");
                    if files.len() >= ubi_lang::MAX_MODULES {
                        return None;
                    }
                    let file = self.load(root, &id)?;
                    bytes = bytes.checked_sub(file.1.len())?;
                    files.insert(id, file);
                }
            }
        }
        Some(files)
    }

    pub(super) fn symbols(&self, query: &str) -> Value {
        let needle = query.to_lowercase();
        let mut matches = vec![];
        for root in &self.roots {
            let Some(files) = self.scan_modules(root) else {
                continue;
            };
            for (uri, source) in files.values() {
                for (_, span, kind) in ubi_lang::editor_outline(source) {
                    let name = &source[span.start..span.end];
                    if name.to_lowercase().contains(&needle) {
                        matches.push(json!({"name":name,"kind":kind,"location":{"uri":uri,"range":range(source,span.start,span.end)}}));
                        if matches.len() >= 256 {
                            return Value::Array(matches);
                        }
                    }
                }
            }
        }
        Value::Array(matches)
    }
}

impl Project {
    pub(super) fn compiler(&self) -> Option<Compiler> {
        let mut compiler = Compiler::new();
        for (id, (_, source)) in &self.files {
            compiler.add_source(id, source.as_str()).ok()?;
        }
        Some(compiler)
    }
    pub(super) fn rename(mut self, params: &Value) -> Option<Value> {
        let name = params["newName"].as_str()?;
        if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            || name == "_"
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || KEYWORDS.contains(&name)
            || BUILTINS.contains(&name)
            || name.len() > 128
        {
            return None;
        }
        let cursor = offset(&self.files.get(&self.entry)?.1, &params["position"])?;
        let compiler = self.compiler()?;
        if !compiler.check().diagnostics.is_empty() {
            return None;
        }
        let local = compiler.local_references(&self.entry, cursor);
        let is_local = local.is_some();
        let mut spans = local.or_else(|| compiler.function_references(&self.entry, cursor))?;
        let declaration = spans.first()?.clone();
        if spans
            .iter()
            .any(|s| s.source_id.starts_with("ubi_modules/"))
        {
            return None;
        }
        let mut edits: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        spans.sort();
        spans.dedup();
        let mut new_start = declaration.start;
        for span in spans.iter().rev() {
            let (uri, source) = self.files.get_mut(&span.source_id)?;
            if !edits.contains_key(uri)
                && editor_tokens(source)
                    .iter()
                    .any(|t| &source[t.start..t.end] == name)
            {
                return None;
            }
            if span.source_id == declaration.source_id && span.start < declaration.start {
                new_start = new_start
                    .checked_sub(span.end - span.start)?
                    .checked_add(name.len())?;
            }
            edits
                .entry(uri.clone())
                .or_default()
                .push(json!({"range":range(source,span.start,span.end),"newText":name}));
            source.replace_range(span.start..span.end, name);
            if source.len() > MAX_SOURCE_BYTES {
                return None;
            }
        }
        let updated = self.compiler()?;
        if !updated.check().diagnostics.is_empty()
            || (if is_local {
                updated.local_references(&declaration.source_id, new_start)
            } else {
                updated.function_references(&declaration.source_id, new_start)
            })?
            .len()
                != spans.len()
        {
            return None;
        }
        Some(json!({"changes":edits}))
    }

    pub(super) fn references(&self, params: &Value) -> Option<Value> {
        let cursor = offset(&self.files.get(&self.entry)?.1, &params["position"])?;
        let spans = self.compiler()?.function_references(&self.entry, cursor)?;
        let include = params["context"]["includeDeclaration"]
            .as_bool()
            .unwrap_or(true);
        let mut locations = vec![];
        for span in spans.iter().skip(usize::from(!include)) {
            let (uri, source) = self.files.get(&span.source_id)?;
            locations.push(json!({"uri":uri,"range":range(source,span.start,span.end)}));
        }
        Some(Value::Array(locations))
    }
}

#[test]
fn renames_only_resolved_tokens() {
    let project = || Project {
        entry: "main.ubi".into(),
        files: BTreeMap::from([(
            "main.ubi".into(),
            (
                "file:///main.ubi".into(),
                "fn first() int { 2 } fn next() int { first() }".into(),
            ),
        )]),
    };
    let request = |name: &str| json!({"position":{"line":0,"character":4},"newName":name});
    assert_eq!(
        project().rename(&request("start")).unwrap()["changes"]["file:///main.ubi"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(project().rename(&request("next")).is_none());
    assert!(project().rename(&request("bad text")).is_none());
}

#[test]
fn finds_imports_and_calls_but_not_shadowed_names() {
    let mut c = Compiler::new();
    c.add_source("lib.ubi", "export fn inc(n: int) int { n+1 }")
        .unwrap();
    c.add_source(
        "main.ubi",
        r#"import { inc } from "./lib.ubi"; fn f() int { inc(2) } fn g(inc: int) int { inc }"#,
    )
    .unwrap();
    assert_eq!(c.function_references("lib.ubi", 10).unwrap().len(), 3);
}

#[test]
fn projects_past_the_old_128_file_limit_keep_symbols_and_references() {
    let root = std::env::temp_dir().join(format!("ubi-lsp-large-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let root = root.canonicalize().unwrap();
    for i in 0..200 {
        fs::write(
            root.join(format!("m{i}.ubi")),
            format!("export fn value{i}() -> int {{ {i} }}\n"),
        )
        .unwrap();
    }
    let main = "import { value199 } from \"./m199.ubi\";\nexport fn main() -> int { value199() }\n";
    fs::write(root.join("main.ubi"), main).unwrap();
    let workspace = Workspace {
        roots: vec![root.clone()],
        ..Workspace::default()
    };

    let symbols = workspace.symbols("value199");
    assert_eq!(symbols.as_array().unwrap().len(), 1);
    let project = workspace
        .project(&file_uri(&root.join("main.ubi")))
        .unwrap();
    let call = main.rfind("value199").unwrap();
    let params = json!({"position": range(main, call, call)["start"]});
    let found = project.references(&params).unwrap();
    assert!(found.as_array().unwrap().len() >= 2, "{found}");
    fs::remove_dir_all(root).unwrap();
}
