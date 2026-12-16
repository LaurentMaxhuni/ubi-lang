//! Browser entry point for in-memory Ubi projects.
#![cfg(any(target_arch = "wasm32", test))]

use serde_json::{json, Value};
use ubi_lang::{format_source, Compiler, Diagnostic, Runtime, Severity};

fn diagnostics(items: &[Diagnostic]) -> Value {
    let errors: Vec<_> = items
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .take(20)
        .map(|d| json!({"message": d.message, "code": d.code, "offset": d.primary.start, "file": d.primary.source_id}))
        .collect();
    json!({"errors": errors})
}

fn evaluate(source: &str, format: bool) -> Value {
    if source.len() > 65536 {
        return json!({"error": "Keep main.ubi under 64 KiB."});
    }
    if format {
        return match format_source(source) {
            Ok(text) => json!({"formatted": text}),
            Err(error) => diagnostics(&[error]),
        };
    }
    project(&json!({"files":{"main.ubi":source}}), &mut None)
}

const PACKAGES: &[(&str, &str)] = &[
    ("@ubi/router", include_str!("../../std/router/lib.ubi")),
    ("@ubi/state", include_str!("../../std/state/lib.ubi")),
    ("@ubi/forms", include_str!("../../std/forms/lib.ubi")),
    ("@ubi/date", include_str!("../../std/date/lib.ubi")),
    ("@ubi/http", include_str!("../../std/net/lib.ubi")),
    ("@ubi/pattern", include_str!("../../std/pattern/lib.ubi")),
];

fn ui_source(id: String) -> Result<&'static str, String> {
    Ok(include!(concat!(env!("OUT_DIR"), "/ui_sources.rs")))
}

// Resolve only imports requested by the compiler. Bundled libraries have no
// dependencies outside their own package.
fn load_packages(compiler: &mut Compiler) -> Result<(), String> {
    let imports = compiler.check().imports;
    let mut add = |path: &str, source: &str| {
        compiler
            .add_source(path, source)
            .map_err(|_| format!("Unable to load {path}"))
    };
    for (name, source) in PACKAGES {
        let path = format!("ubi_modules/{name}/lib.ubi");
        if imports.iter().any(|i| i.target_id.as_ref() == Some(&path)) {
            add(&path, source)?;
        }
    }
    if imports.iter().any(|i| {
        i.target_id
            .as_deref()
            .is_some_and(|path| path.starts_with("ubi_modules/@ubi/ui/"))
    }) {
        add(
            "ubi_modules/@ubi/ui/lib.ubi",
            include_str!("../../ubi-ui/packages/ubi-ui/components.ubi"),
        )?;
        let names: &[&str] = include!(concat!(env!("OUT_DIR"), "/ui_files.rs"));
        for name in names {
            add(
                &format!("ubi_modules/@ubi/ui/{name}"),
                ui_source(name.to_string())?,
            )?;
        }
    }
    Ok(())
}

fn project(input: &Value, active: &mut Option<Runtime>) -> Value {
    if let Some(event) = input.get("event") {
        let Some(runtime) = active.as_ref() else {
            return json!({"error":"Run the preview again."});
        };
        return preview(
            runtime,
            runtime.invoke(
                "main.ubi",
                "update",
                &[input["model"].clone(), event.clone()],
            ),
        );
    }
    *active = None;
    let Some(files) = input["files"].as_object() else {
        return json!({"error":"Expected project files."});
    };
    if !files.contains_key("main.ubi") || files.len() > 24 {
        return json!({"error":"A project needs main.ubi and supports up to 24 files."});
    }
    let mut compiler = Compiler::new();
    for (id, value) in files {
        let Some(text) = value.as_str() else {
            return json!({"error":"Expected Ubi source."});
        };
        if text.len() > 65536
            || id.starts_with("ubi_modules/")
            || compiler.add_source(id, text).is_err()
        {
            return json!({"error":format!("Invalid file or over 64 KiB: {id}")});
        }
    }
    if let Err(error) = load_packages(&mut compiler) {
        return json!({"error":error});
    }
    let runtime = match compiler.runtime() {
        Ok(runtime) => runtime,
        Err(errors) => return diagnostics(&errors),
    };
    if input["preview"] == true {
        let result = preview(&runtime, runtime.invoke("main.ubi", "init", &[]));
        *active = Some(runtime);
        return result;
    }
    #[cfg(target_arch = "wasm32")]
    let output = runtime.invoke_playground();
    #[cfg(not(target_arch = "wasm32"))]
    let output = runtime
        .invoke("main.ubi", "main", &[])
        .map(|value| (value, false));
    match output {
        Ok((result, true)) => json!({"result":result,"echo":true}),
        Ok((result, false)) => json!({"result":result}),
        Err(error) => json!({"error":error.to_string()}),
    }
}

fn preview(runtime: &Runtime, model: Result<Value, ubi_lang::RuntimeError>) -> Value {
    let model = match model {
        Ok(value) => value,
        Err(error) => return json!({"error":error.to_string()}),
    };
    match runtime.invoke("main.ubi", "view", std::slice::from_ref(&model)) {
        Ok(view) => json!({"model":model,"view":view}),
        Err(error) => json!({"error":error.to_string()}),
    }
}
// The worker owns a fresh instance per request. It fills the reserved bytes,
// calls execute or run_project, then reads the returned JSON from the same buffer.
#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::RefCell;
    thread_local! {
        static ACTIVE: RefCell<Option<super::Runtime>> = const { RefCell::new(None) };
        static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    #[no_mangle]
    pub extern "C" fn reserve(len: usize) -> *mut u8 {
        BUFFER.with_borrow_mut(|bytes| {
            bytes.resize(len.min(2 * 1024 * 1024), 0);
            bytes.as_mut_ptr()
        })
    }

    #[no_mangle]
    pub extern "C" fn execute(format: bool) -> usize {
        BUFFER.with_borrow_mut(|bytes| {
            let source = std::str::from_utf8(bytes).unwrap_or_default();
            let response = super::evaluate(source, format);
            *bytes = response.to_string().into_bytes();
            bytes.len()
        })
    }

    #[no_mangle]
    pub extern "C" fn run_project() -> usize {
        BUFFER.with_borrow_mut(|bytes| {
            let response = match serde_json::from_slice(bytes) {
                Ok(input) => ACTIVE.with_borrow_mut(|active| super::project(&input, active)),
                Err(_) => serde_json::json!({"error":"Invalid project data."}),
            };
            *bytes = response.to_string().into_bytes();
            bytes.len()
        })
    }

    #[no_mangle]
    pub extern "C" fn output() -> *const u8 {
        BUFFER.with_borrow(|bytes| bytes.as_ptr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn evaluates_edited_source_and_reports_failures() {
        assert_eq!(
            evaluate("export fn main() int = 6 * 7", false)["result"],
            42
        );
        assert!(evaluate("export fn main() bool = 7", false)["errors"][0]["offset"].is_number());
        assert!(evaluate("export fn other() int = 1", false)["error"].is_string());
        assert!(evaluate("export fn main() int = 1", true)["formatted"].is_string());
    }
}
