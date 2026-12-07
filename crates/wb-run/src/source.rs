//! What a run that rebuilds from text checks against. Each build holds the `Checked` it was
//! built from (bench-eval's `HeldProgram`), so a `Checked` lives as long as some build, a parked
//! one a rewind may bring back included, or a host's holder of it, and no longer.

use bench_check::SourceProvider;
use std::collections::BTreeMap;

/// What a run needs to rebuild from text: where the entry file is and what it says now, where every
/// other file comes from, and each package's content key (kit/package's, for the build key). Cheap
/// to copy.
#[derive(Clone)]
pub struct Source<'a> {
    pub provider: &'a dyn SourceProvider,
    pub entry_path: &'a str,
    pub entry_text: &'a str,
    pub packages: BTreeMap<String, String>,
}

impl<'a> Source<'a> {
    pub fn new(provider: &'a dyn SourceProvider, entry_path: &'a str, entry_text: &'a str) -> Source<'a> {
        Source {
            provider,
            entry_path,
            entry_text,
            packages: BTreeMap::new(),
        }
    }

    /// Adds a package's content key.
    pub fn with_package(mut self, name: &str, content_key: &str) -> Source<'a> {
        self.packages.insert(name.to_string(), content_key.to_string());
        self
    }
}
