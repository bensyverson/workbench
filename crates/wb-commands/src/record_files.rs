//! The package files a workbench record carries (`WorkbenchRecord::versions`, leaf CkayRv): each version a rebuild of its
//! log names, read as the host's own package files with the record's texts over them, so `wb play --replay` rebuilds on
//! what the run rebuilt on.

use bench_check::{PackageNote, SourceProvider};
use wb_run::{Input, InputKind, RecordVersion};

/// One version of the package files: the host's, with the record's files in their place.
pub(crate) struct Overlay<'h> {
    host: &'h dyn SourceProvider,
    /// `(package, path in the package, text)`.
    files: Vec<(String, String, String)>,
}

impl<'h> Overlay<'h> {
    pub(crate) fn new(host: &'h dyn SourceProvider, version: &RecordVersion) -> Overlay<'h> {
        let files = version
            .files
            .iter()
            .filter_map(|(path, text)| {
                let (package, path) = path.split_once('/')?;
                Some((package.to_owned(), path.to_owned(), text.clone()))
            })
            .collect();
        Overlay { host, files }
    }

    fn get(&self, package: &str, path: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|(p, f, _)| p == package && f == path)
            .map(|(_, _, t)| t.as_str())
    }
}

impl SourceProvider for Overlay<'_> {
    fn file(&self, path: &str) -> Option<String> {
        self.host.file(path)
    }

    fn package(&self, name: &str) -> Option<String> {
        // a package of one file: the record names it by the package and its file
        if self.host.package_paths(name).is_none()
            && let Some((_, _, text)) = self.files.iter().find(|(p, f, _)| p == name && f.ends_with(".bench"))
        {
            return Some(text.clone());
        }
        self.host.package(name)
    }

    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.host.package_paths(name)
    }

    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        match self.get(name, path) {
            Some(text) => Some(text.to_owned()),
            None => self.host.package_file(name, path),
        }
    }

    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        match package.and_then(|p| self.get(p, path)) {
            Some(text) => Some(text.as_bytes()),
            None => self.host.data_file(package, path),
        }
    }

    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        self.host.data_glob(package, pattern)
    }

    fn package_notes(&self, name: &str) -> Vec<PackageNote> {
        self.host.package_notes(name)
    }
}

/// The first rebuild of `inputs` that names a version of the package files `versions` holds no text for (a record written
/// before records carried them): its stamp and the version.
pub(crate) fn missing_version<'r>(inputs: &'r [Input], versions: &[RecordVersion]) -> Option<&'r Input> {
    inputs
        .iter()
        .find(|i| i.kind == InputKind::Rebuild && !i.name.is_empty() && !versions.iter().any(|v| v.version == i.name))
}
