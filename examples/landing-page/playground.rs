//! Browser entry point for a single, in-memory Ubi module.
#![cfg(any(target_arch = "wasm32", test))]

use serde_json::{json, Value};
use ubi_lang::{format_source, Compiler, Diagnostic, Severity};

fn diagnostics(items: &[Diagnostic]) -> Value {
    let errors: Vec<_> = items
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .take(20)
        .map(|d| json!({"message": d.message, "code": d.code, "offset": d.primary.start}))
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
    let mut compiler = Compiler::new();
    if compiler.add_source("main.ubi", source).is_err() {
        return json!({"error": "Invalid source for main.ubi."});
    }
    let runtime = match compiler.runtime() {
        Ok(runtime) => runtime,
        Err(errors) => return diagnostics(&errors),
    };
    match runtime.invoke("main.ubi", "main", &[]) {
        Ok(value) => json!({"result": value}),
        Err(error) => json!({"error": error.to_string()}),
    }
}

// The worker owns a fresh instance per request. It fills the reserved bytes,
// calls execute once, then reads the returned JSON from the same buffer.
#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::RefCell;
    thread_local! {
        static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    #[no_mangle]
    pub extern "C" fn reserve(len: usize) -> *mut u8 {
        BUFFER.with_borrow_mut(|bytes| {
            bytes.resize(len.min(65536), 0);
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
