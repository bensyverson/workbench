//! What a run that rebuilds from text checks against. Each build holds the `Checked` it was
//! built from (bench-eval's `HeldProgram`), so a `Checked` lives as long as some build, a parked
//! one a rewind may bring back included, or a host's holder of it, and no longer.

use bench_check::SourceProvider;
use std::collections::BTreeMap;

/// What a run needs to rebuild from text: where the entry file is and what it says now, where every
/// other file comes from, and each package's content key (the retired JS package module's, for the build key). Cheap
/// to copy.
///
/// A package edit is a *version* of the files: `provider` is the version the run started with (named
/// by the empty string), and `versions` holds the others by label. A rebuild input names the version
/// its text is built against, so the log says which files a replay needs, and the host holds each.
#[derive(Clone)]
pub struct Source<'a> {
    pub provider: &'a dyn SourceProvider,
    pub entry_path: &'a str,
    pub entry_text: &'a str,
    pub packages: BTreeMap<String, String>,
    pub versions: BTreeMap<String, &'a dyn SourceProvider>,
    /// The package whose files the build's key covers (and the packages it `use`s): a composed run's
    /// part is built from the whole workbench file, and an edit of another package is none of its
    /// business. `None`: every file the check read.
    pub scope: Option<String>,
    /// Every part's `let`, for a composed run's part (`part_of`): what the part's key reads of the entry is found
    /// against them (`build_key::entry_of`). Empty: the whole entry.
    pub parts: Vec<String>,
}

impl<'a> Source<'a> {
    pub fn new(provider: &'a dyn SourceProvider, entry_path: &'a str, entry_text: &'a str) -> Source<'a> {
        Source {
            provider,
            entry_path,
            entry_text,
            packages: BTreeMap::new(),
            versions: BTreeMap::new(),
            scope: None,
            parts: Vec::new(),
        }
    }

    /// Adds a package's content key.
    pub fn with_package(mut self, name: &str, content_key: &str) -> Source<'a> {
        self.packages.insert(name.to_string(), content_key.to_string());
        self
    }

    /// Adds the files of the version `label` (the empty label is `provider`).
    pub fn with_version(mut self, label: &str, provider: &'a dyn SourceProvider) -> Source<'a> {
        self.versions.insert(label.to_string(), provider);
        self
    }

    /// The same source, its build's key covering only the files of `package` and what it uses.
    pub fn scoped(&self, package: &str) -> Source<'a> {
        Source {
            scope: Some(package.to_string()),
            ..self.clone()
        }
    }

    /// The same source, for one part of a composed run whose parts are the `let`s `parts`: its build's key covers the
    /// files of `package` and what it uses (`scoped`), and only the part of the entry text the part reads.
    pub fn part_of(&self, package: &str, parts: &[String]) -> Source<'a> {
        Source {
            parts: parts.to_vec(),
            ..self.scoped(package)
        }
    }

    /// The files of version `label`; `None` for a label the host never gave.
    pub fn provider_in(&self, label: &str) -> Option<&'a dyn SourceProvider> {
        if label.is_empty() {
            Some(self.provider)
        } else {
            self.versions.get(label).copied()
        }
    }
}
