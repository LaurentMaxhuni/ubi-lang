// Compiler library; source loading stays independent of filesystem access.

mod analyzer;
#[cfg(feature = "cranelift")]
mod cranelift_backend;
mod diagnostics;
mod edit;
mod effects;
mod formatter;
mod inspect;
mod interpreter;
mod ir;
mod js_backend;
mod lexer;
#[cfg(not(target_arch = "wasm32"))]
mod native_store;
// Generated Rust includes this file and uses the rest of it.
#[allow(dead_code)]
mod ordered_map;
mod parse_cache;
mod parser;
mod runtime;
mod rust_backend;
#[cfg(not(target_arch = "wasm32"))]
pub mod serve;
mod source;
mod span;
#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub mod terminal;
#[cfg(feature = "native-ui")]
pub mod ui;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use analyzer::Analysis;
use diagnostics::sort_diagnostics;
use parser::Module;
use source::SourceSet;

pub use analyzer::BUILTINS;
pub use diagnostics::{Diagnostic, RelatedDiagnostic, Severity};
pub use edit::{EditError, FunctionBodyEdit, PreparedBodyEdit};
pub use formatter::format_source;
pub use inspect::{
    DeclarationSummary, ExportSummary, ImportSummary, ModuleInspection, ModuleSummary,
    ParameterSummary, TypeParameterSummary, VariantSummary,
};
pub use lexer::KEYWORDS;
pub use parse_cache::ParseCache;
#[cfg(not(target_arch = "wasm32"))]
pub use runtime::{
    CliInvocationError, ConsoleHost, ProgramHost, ProgramInput, ProgramOutput, StorageHost,
};
pub use runtime::{Runtime, RuntimeError};
pub use rust_backend::RustTarget;
pub use source::{valid_package_name, SourceError};
pub use span::Span;

/// Declaration and name spans with LSP SymbolKind, independent of type checking.
pub fn editor_outline(source: &str) -> Vec<(Span, Span, u8)> {
    use parser::Declaration;
    let Ok(module) = parser::parse("", source) else {
        return Vec::new();
    };
    module
        .declarations
        .into_iter()
        .map(|decl| match decl {
            Declaration::Function(f) => (f.span, f.name.span, 12),
            Declaration::Enum(e) => (e.span, e.name.span, 10),
            Declaration::Record(r) => (r.span, r.name.span, if r.interface { 11 } else { 23 }),
        })
        .collect()
}

/// Token offsets where a new statement starts without an explicit delimiter.
pub fn editor_statement_breaks(source: &str) -> Vec<usize> {
    parser::parse("", source)
        .map(|module| module.breaks)
        .unwrap_or_default()
}

/// Byte spans for editor navigation excluding comments and EOF.
pub fn editor_tokens(source: &str) -> Vec<Span> {
    if source.len() > MAX_SOURCE_BYTES {
        return Vec::new();
    }
    lexer::lex("", source)
        .map(|tokens| {
            tokens
                .tokens
                .into_iter()
                .filter(|token| token.kind != lexer::TokenKind::Eof)
                .map(|token| token.span)
                .collect()
        })
        .unwrap_or_default()
}

pub const MAX_SOURCE_BYTES: usize = source::MAX_SOURCE_BYTES;
pub const MAX_PROJECT_BYTES: usize = source::MAX_PROJECT_BYTES;
pub const MAX_MODULES: usize = source::MAX_MODULES;
pub const MAX_PACKAGE_BYTES: usize = source::MAX_PACKAGE_BYTES;
pub const MAX_PACKAGE_MODULES: usize = source::MAX_PACKAGE_MODULES;

/// Filesystem-independent entry point for checking and compiling supplied sources.
#[derive(Default)]
pub struct Compiler {
    sources: SourceSet,
    analysis: OnceLock<(Arc<Analysis>, usize)>,
    parses: ParseCache,
}

impl std::fmt::Debug for Compiler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Compiler")
            .field("sources", &self.sources)
            .finish()
    }
}

impl Compiler {
    fn analysis(&self) -> &Arc<Analysis> {
        &self.checked().0
    }

    fn checked(&self) -> &(Arc<Analysis>, usize) {
        self.analysis.get_or_init(|| {
            let mut checked = BTreeSet::new();
            let analysis = analyzer::analyze_reusing(&self.sources, &self.parses, &mut checked);
            (analysis, checked.len())
        })
    }

    /// How many functions this compiler had to check. The rest were unaffected
    /// by edits since the last valid check that shares its `ParseCache`.
    pub fn checked_functions(&self) -> usize {
        self.checked().1
    }

    /// Checked types of unannotated bindings directly inside each function.
    pub fn binding_hints(&self, id: &str) -> Vec<(Span, String)> {
        let a = self.analysis();
        let mut hints = vec![];
        if let Some(module) = a.modules.get(id) {
            for decl in &module.declarations {
                let parser::Declaration::Function(f) = decl else {
                    continue;
                };
                let Some(facts) = a.facts.get(&(id.to_owned(), f.name.name.clone())) else {
                    continue;
                };
                for s in &f.body.statements {
                    let parser::StatementKind::Let {
                        name,
                        annotation: None,
                        value,
                        ..
                    } = &s.kind
                    else {
                        continue;
                    };
                    if name.name.starts_with('$') {
                        continue;
                    }
                    if let Some(ty) = facts.expression_types.get(&value.span) {
                        if let Ok(label) = inspect::type_name(a, *ty, &name.span) {
                            hints.push((name.span.clone(), label));
                        }
                    }
                }
            }
        }
        hints
    }

    pub fn local_references(&self, id: &str, offset: usize) -> Option<Vec<Span>> {
        let locals: BTreeMap<&Span, usize> = self
            .analysis()
            .facts
            .iter()
            .filter(|((module, _), _)| module == id)
            .flat_map(|(_, facts)| facts.locals.iter().map(|(span, start)| (span, *start)))
            .collect();
        let (start, selected) = locals.iter().find_map(|(s, k)| {
            (s.source_id == id && s.start <= offset && offset < s.end).then_some((*k, *s))
        })?;
        let bytes = self.source_bytes(id)?;
        let name = bytes.get(selected.start..selected.end)?;
        let group: Vec<_> = locals
            .iter()
            .filter(|(s, k)| s.source_id == id && **k == start)
            .map(|(s, _)| (*s).clone())
            .collect();
        if group.first()?.start != start
            || group
                .iter()
                .any(|s| bytes.get(s.start..s.end) != Some(name))
        {
            return None;
        }
        Some(group)
    }

    /// Declaration first, followed by explicit imports and resolved use sites.
    pub fn function_references(&self, id: &str, offset: usize) -> Option<Vec<Span>> {
        let analysis = self.analysis();
        let mut groups = std::collections::BTreeMap::new();
        for (module_id, module) in &analysis.modules {
            for decl in &module.declarations {
                if let parser::Declaration::Function(f) = decl {
                    groups.insert(
                        (module_id.clone(), f.name.name.clone()),
                        vec![f.name.span.clone()],
                    );
                }
            }
        }
        for (module_id, module) in &analysis.modules {
            let symbols = analysis.module_symbols.get(module_id)?;
            for name in module.imports.iter().flat_map(|import| &import.names) {
                if let Some(group) = symbols.get(&name.name).and_then(|key| groups.get_mut(key)) {
                    group.push(name.span.clone());
                }
            }
        }
        for (span, target) in analysis
            .facts
            .values()
            .flat_map(|facts| &facts.reference_targets)
        {
            if let Some(group) = groups.get_mut(target) {
                if self
                    .source_bytes(&span.source_id)?
                    .get(span.start..span.end)
                    == Some(target.1.as_bytes())
                {
                    group.push(span.clone());
                }
            }
        }
        groups.into_values().find(|spans| {
            spans
                .iter()
                .any(|s| s.source_id == id && s.start <= offset && offset < s.end)
        })
    }

    pub fn new() -> Self {
        Self::default()
    }

    /// Start a compiler that reuses files parsed and functions checked by earlier ones.
    pub fn with_parse_cache(parses: ParseCache) -> Self {
        Self {
            parses,
            ..Self::default()
        }
    }

    pub fn parse_cache(&self) -> ParseCache {
        self.parses.clone()
    }

    pub fn add_source(
        &mut self,
        id: impl Into<String>,
        bytes: impl Into<Vec<u8>>,
    ) -> Result<(), SourceError> {
        let id = id.into();
        self.sources
            .insert(source::SourceFile::new(&id, bytes.into())?)?;
        self.analysis.take();
        Ok(())
    }

    pub fn contains_source(&self, id: &str) -> bool {
        self.sources.get(id).is_some()
    }

    /// The exact bytes covered by the registered source revision.
    pub fn source_bytes(&self, id: &str) -> Option<&[u8]> {
        self.sources.get(id).map(source::SourceFile::bytes)
    }

    pub fn source_revisions(&self) -> Vec<SourceRevision> {
        self.sources
            .iter()
            .map(|source| SourceRevision {
                id: source.id().to_owned(),
                revision: source.revision().to_owned(),
            })
            .collect()
    }

    pub fn check(&self) -> CheckResult {
        check_result(self.analysis())
    }

    /// Summarize checked public interfaces without executing or generating code.
    pub fn inspect(&self) -> Result<ModuleInspection, Vec<Diagnostic>> {
        inspect::inspect(self.analysis(), &self.sources)
    }

    /// Prepare one checked body replacement without changing supplied sources.
    pub fn prepare_function_body_edit(
        &self,
        request: &FunctionBodyEdit,
    ) -> Result<PreparedBodyEdit, EditError> {
        edit::prepare(self, request)
    }

    /// Prepare bounded, synchronous native execution of checked pure exports.
    /// Existing JavaScript compilation and host capabilities are unaffected.
    pub fn runtime(&self) -> Result<Runtime, Vec<Diagnostic>> {
        let analysis = self.analysis();
        if analysis
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
        {
            Err(analysis.diagnostics.clone())
        } else {
            Ok(Runtime::new(Arc::clone(analysis)))
        }
    }

    /// Emit a standalone Rust library (SPEC sections 30–31).
    pub fn build_rust(&self, entry: &str) -> (CheckResult, Option<String>) {
        self.rust_source(entry, RustTarget::Library)
    }

    pub fn rust_source(&self, entry: &str, target: RustTarget) -> (CheckResult, Option<String>) {
        let analysis = self.analysis();
        let mut checked = check_result(analysis);
        if checked
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
        {
            return (checked, None);
        }
        match ir::lower(analysis).and_then(|program| rust_backend::emit(&program, entry, target)) {
            Ok(source) => (checked, Some(source)),
            Err(error) => {
                checked.diagnostics.push(error);
                sort_diagnostics(&mut checked.diagnostics);
                (checked, None)
            }
        }
    }

    /// Machine code for a program that this CLI can compile without rustc, or what
    /// stopped it. Errors in the program are left for the other backends to report.
    #[cfg(feature = "cranelift")]
    pub fn native_object(&self, entry: &str) -> Result<Vec<u8>, String> {
        let program = ir::lower(self.analysis()).map_err(|error| error.message)?;
        cranelift_backend::compile(&program, entry).map_err(|stopped| {
            let place = stopped.span.and_then(|span| {
                let source = std::str::from_utf8(self.source_bytes(&span.source_id)?).ok()?;
                let line = source.get(..span.start)?.matches('\n').count() + 1;
                Some(format!("{}:{line}: ", span.source_id))
            });
            format!("{}{}", place.unwrap_or_default(), stopped.reason)
        })
    }

    pub fn build(&self) -> BuildResult {
        let analysis = self.analysis();
        let checked = check_result(analysis);
        if checked
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Error)
        {
            return BuildResult {
                diagnostics: checked.diagnostics,
                imports: checked.imports,
                javascript: None,
            };
        }

        let mut diagnostics = checked.diagnostics.clone();
        let javascript = match ir::lower(analysis).and_then(|program| js_backend::emit(&program)) {
            Ok(files) => Some(files),
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                sort_diagnostics(&mut diagnostics);
                None
            }
        };
        BuildResult {
            diagnostics,
            imports: checked.imports,
            javascript,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRevision {
    pub id: String,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRequest {
    pub importer_id: String,
    pub path: String,
    pub target_id: Option<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    pub diagnostics: Vec<Diagnostic>,
    pub imports: Vec<ImportRequest>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildResult {
    pub diagnostics: Vec<Diagnostic>,
    pub imports: Vec<ImportRequest>,
    pub javascript: Option<BTreeMap<String, String>>,
}

fn check_result(analysis: &Analysis) -> CheckResult {
    let imports = analysis
        .modules
        .iter()
        .flat_map(|(importer_id, module): (&String, &Arc<Module>)| {
            module.imports.iter().map(move |import| ImportRequest {
                importer_id: importer_id.clone(),
                path: import.path.clone(),
                target_id: source::resolve_import_id(importer_id, &import.path).ok(),
                span: import.path_span.clone(),
            })
        })
        .collect();
    CheckResult {
        diagnostics: analysis.diagnostics.clone(),
        imports,
    }
}

#[cfg(test)]
#[path = "lexer_tests.rs"]
mod lexer_tests;

#[cfg(test)]
#[path = "source_tests.rs"]
mod source_tests;

#[cfg(test)]
#[path = "parser_tests.rs"]
mod parser_tests;

#[cfg(test)]
#[path = "analysis_tests.rs"]
mod analysis_tests;

#[cfg(test)]
#[path = "ir_tests.rs"]
mod ir_tests;

#[cfg(test)]
#[path = "interpreter_tests.rs"]
mod interpreter_tests;

#[cfg(test)]
#[path = "js_backend_tests.rs"]
mod js_backend_tests;

#[cfg(test)]
#[path = "../benchmarks/m1/grade.rs"]
mod benchmark_grade;

#[cfg(test)]
#[path = "records_tests.rs"]
mod records_tests;

#[cfg(test)]
#[path = "foundations_tests.rs"]
mod foundations_tests;

#[cfg(test)]
#[path = "enums_tests.rs"]
mod enums_tests;

#[cfg(test)]
#[path = "generics_tests.rs"]
mod generics_tests;

#[cfg(test)]
mod function_values_tests;

#[cfg(test)]
mod tuples_tests;

#[cfg(test)]
mod constraints_tests;

#[cfg(test)]
#[path = "result_tests.rs"]
mod result_tests;

#[cfg(test)]
#[path = "maps_tests.rs"]
mod maps_tests;

#[cfg(test)]
#[path = "effects_tests.rs"]
mod effects_tests;

#[cfg(test)]
#[path = "async_tests.rs"]
mod async_tests;

#[cfg(test)]
#[path = "formatter_tests.rs"]
mod formatter_tests;

#[cfg(test)]
#[path = "ui_tests.rs"]
mod ui_tests;
