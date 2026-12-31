use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::analyzer::Analysis;
use crate::parser::{parse, Module, ParseError};
use crate::source::SourceFile;

/// Far above one project's module limit, so only long sessions reach it.
const MAX_ENTRIES: usize = 4096;

/// Parsed files and checked functions that compilers can share between edits.
///
/// A file is parsed again whenever its contents change, and a function is
/// checked again whenever something it uses changes, so sharing never affects
/// results.
#[derive(Clone, Default)]
pub struct ParseCache {
    parsed: Arc<Mutex<BTreeMap<String, Entry>>>,
    /// Kept while edits have errors, so fixing one stays fast.
    valid: Arc<Mutex<Option<Arc<Analysis>>>>,
}

#[derive(Clone)]
struct Entry {
    revision: String,
    module: Arc<Module>,
}

impl ParseCache {
    /// Analysis rewrites calls inside its own copy of a module.
    pub(crate) fn module(&self, file: &SourceFile, text: &str) -> Result<Arc<Module>, ParseError> {
        let known = self
            .entries()
            .get(file.id())
            .filter(|entry| entry.revision == file.revision())
            .map(|entry| entry.module.clone());
        if let Some(module) = known {
            return Ok(module);
        }
        let module = Arc::new(parse(file.id(), text)?);
        let mut entries = self.entries();
        if entries.len() >= MAX_ENTRIES {
            entries.clear();
        }
        entries.insert(
            file.id().to_owned(),
            Entry {
                revision: file.revision().to_owned(),
                module: module.clone(),
            },
        );
        Ok(module)
    }

    /// The same earlier results, unaffected by later compilers.
    pub fn snapshot(&self) -> Self {
        let copy = Self::default();
        copy.entries().extend(
            self.entries()
                .iter()
                .map(|(id, entry)| (id.clone(), entry.clone())),
        );
        if let Some(analysis) = self.last_valid() {
            copy.keep(&analysis);
        }
        copy
    }

    pub(crate) fn last_valid(&self) -> Option<Arc<Analysis>> {
        self.valid
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn keep(&self, analysis: &Arc<Analysis>) {
        *self.valid.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(analysis));
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Entry>> {
        self.parsed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(cache: &ParseCache, source: &str) -> Module {
        let file = SourceFile::new("main.ubi", source.as_bytes().to_vec()).unwrap();
        (*cache.module(&file, source).unwrap()).clone()
    }

    #[test]
    fn an_edit_replaces_the_parsed_file() {
        let cache = ParseCache::default();
        let one = "export fn main() -> int { 1 }";
        let two = "export fn main() -> int { 2 }";
        assert_eq!(parsed(&cache, one), parse("main.ubi", one).unwrap());
        assert_eq!(parsed(&cache, two), parse("main.ubi", two).unwrap());
        assert_eq!(parsed(&cache, one), parse("main.ubi", one).unwrap());
        assert_eq!(cache.entries().len(), 1);
    }

    #[test]
    fn unchanged_files_are_not_parsed_again() {
        let cache = ParseCache::default();
        parsed(&cache, "fn a() int = 1");
        let first = cache.entries()["main.ubi"].module.clone();
        parsed(&cache, "fn a() int = 1");
        assert!(Arc::ptr_eq(&first, &cache.entries()["main.ubi"].module));
    }

    /// Type ids are table positions, so reuse must leave the same tables.
    #[test]
    fn reused_functions_leave_the_same_type_tables() {
        use crate::analyzer::{analyze, analyze_reusing};
        let types = [
            "1",
            "length([true])",
            "length([1.5])",
            "length([[1.5]])",
            "length([Box { value: 2.5 }])",
        ];
        for before in types {
            for after in types {
                let cache = ParseCache::default();
                let check = |body: &str| {
                    let mut sources = crate::source::SourceSet::default();
                    let edited =
                        format!("record Box<T> {{ value: T }}\nfn edited() -> int {{ {body} }}\n");
                    let other = "record Pair<T> { value: T }
                        fn one() -> int { length([1.5]) }
                        fn two() -> int { length([true]) + length([[1.5]]) }
                        fn three() -> int { length([Pair { value: true }]) }";
                    for (id, text) in [("a.ubi", other), ("b.ubi", &edited), ("c.ubi", other)] {
                        let file = SourceFile::new(id, text.as_bytes().to_vec()).unwrap();
                        sources.insert(file).unwrap();
                    }
                    let reused = analyze_reusing(&sources, &cache, &mut Default::default());
                    let fresh = analyze(&sources);
                    assert!(fresh.diagnostics.is_empty(), "{:?}", fresh.diagnostics);
                    assert_eq!(reused.types, fresh.types, "{before} to {after}");
                    assert_eq!(reused.records, fresh.records, "{before} to {after}");
                    for (key, facts) in &fresh.facts {
                        let known = &reused.facts[key].expression_types;
                        assert_eq!(known, &facts.expression_types, "{key:?}");
                    }
                };
                check(before);
                check(after);
            }
        }
    }
}
