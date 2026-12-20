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
        let mut files = BTreeMap::new();
        let mut dirs = vec![root.clone()];
        let mut budget = 4096usize;
        let mut bytes = 8 * MAX_SOURCE_BYTES;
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
                    if files.len() >= 128 {
                        return None;
                    }
                    let file = self.load(root, &id)?;
                    bytes = bytes.checked_sub(file.1.len())?;
                    files.insert(id, file);
                }
            }
        }
        if !files.contains_key(&entry) {
            files.insert(entry.clone(), (uri.into(), self.open.get(uri)?.clone()));
        }
        Some(Project { entry, files })
    }
}

impl Project {
    fn compiler(&self) -> Option<Compiler> {
        let mut compiler = Compiler::new();
        for (id, (_, source)) in &self.files {
            compiler.add_source(id, source.as_str()).ok()?;
        }
        Some(compiler)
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
