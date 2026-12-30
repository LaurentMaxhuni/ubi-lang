use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::parser::{parse, Module, ParseError};
use crate::source::SourceFile;

/// Far above one project's module limit, so only long sessions reach it.
const MAX_ENTRIES: usize = 4096;

/// Parsed files that compilers can share between edits.
///
/// A file is parsed again whenever its contents change, so sharing never
/// affects results.
#[derive(Clone, Default)]
pub struct ParseCache(Arc<Mutex<BTreeMap<String, Entry>>>);

struct Entry {
    revision: String,
    module: Arc<Module>,
}

impl ParseCache {
    /// Analysis rewrites calls inside modules, so callers get their own copy.
    pub(crate) fn module(&self, file: &SourceFile, text: &str) -> Result<Module, ParseError> {
        let known = self
            .entries()
            .get(file.id())
            .filter(|entry| entry.revision == file.revision())
            .map(|entry| entry.module.clone());
        if let Some(module) = known {
            return Ok((*module).clone());
        }
        let module = parse(file.id(), text)?;
        let mut entries = self.entries();
        if entries.len() >= MAX_ENTRIES {
            entries.clear();
        }
        entries.insert(
            file.id().to_owned(),
            Entry {
                revision: file.revision().to_owned(),
                module: Arc::new(module.clone()),
            },
        );
        Ok(module)
    }

    fn entries(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(cache: &ParseCache, source: &str) -> Module {
        let file = SourceFile::new("main.ubi", source.as_bytes().to_vec()).unwrap();
        cache.module(&file, source).unwrap()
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
}
