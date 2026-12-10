//! One Version of the package files a composed run keeps (C8KSPq). Every rebuild the run logs names the Version it was built
//! on, and a rewind or a replay builds from each, so none can be dropped; a drag on a literal of a package file makes one
//! per frame. A Version therefore stores only the files that differ from the files the run opened with, and of a module
//! only the span that differs from the opened text, and reads the rest through the opened files: a Version costs what
//! its edit changed, not a copy of every file.

use crate::sources::sources_of;
use bench_check::{MemorySources, PackageNote, SourceProvider};
use std::borrow::Cow;
use std::rc::Rc;
use wb_abi::RunFile;
use wb_package::MANIFEST_PATH;

/// The files the run opened with and the sources they make, shared by every Version of the run.
struct Base {
    files: Vec<RunFile>,
    sources: MemorySources,
}

/// A file's bytes as text: a module is text, and a data file that is not (a picture) is never edited, so what a lossy
/// reading drops is never written back.
fn lossy(file: &RunFile) -> Cow<'_, str> {
    String::from_utf8_lossy(&file.bytes)
}

/// How a changed file is held.
enum Edit {
    /// The whole file: a data file, which a provider lends as bytes.
    Whole(Vec<u8>),
    /// A module as the opened text with its middle replaced: the opened text's first `prefix` bytes, `middle`, and its
    /// last `suffix` bytes.
    Patch {
        prefix: usize,
        suffix: usize,
        middle: String,
    },
}

/// A file of a Version that differs from the opened one at its path.
struct Changed {
    /// The index of the opened file it replaces: two packages may share a label, so a path may name two files.
    at: usize,
    pkg: u32,
    path: String,
    edit: Edit,
    /// Whether the opened sources expose a file at this path, as a module (`.bench`) or as data: only then does the new
    /// text show through them, as it would in sources made from the whole list (a file the sources leave out, like a
    /// package's examples, stays out).
    live: bool,
}

impl Changed {
    fn of(at: usize, file: RunFile, opened: &str, live: bool) -> Changed {
        let edit = if file.path.ends_with(".bench") {
            let text = lossy(&file);
            let (prefix, suffix) = common_ends(opened, &text);
            Edit::Patch {
                prefix,
                suffix,
                middle: text[prefix..text.len() - suffix].to_owned(),
            }
        } else {
            Edit::Whole(file.bytes)
        };
        Changed {
            at,
            pkg: file.pkg,
            path: file.path,
            edit,
            live,
        }
    }

    /// The text, given the opened text at its path.
    fn text<'t>(&'t self, opened: &'t str) -> Cow<'t, str> {
        match &self.edit {
            Edit::Whole(bytes) => String::from_utf8_lossy(bytes),
            Edit::Patch { prefix, suffix, middle } => {
                Cow::Owned([&opened[..*prefix], middle, &opened[opened.len() - suffix..]].concat())
            }
        }
    }

    fn stored_bytes(&self) -> usize {
        match &self.edit {
            Edit::Whole(bytes) => bytes.len(),
            Edit::Patch { middle, .. } => middle.len(),
        }
    }
}

/// How many bytes `a` and `b` share at their start and at their end (the end not overlapping the start), each a
/// boundary of both.
fn common_ends(a: &str, b: &str) -> (usize, usize) {
    let mut prefix = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    while !(a.is_char_boundary(prefix) && b.is_char_boundary(prefix)) {
        prefix -= 1;
    }
    let room = a.len().min(b.len()) - prefix;
    let mut suffix = a
        .bytes()
        .rev()
        .zip(b.bytes().rev())
        .take(room)
        .take_while(|(x, y)| x == y)
        .count();
    while !(a.is_char_boundary(a.len() - suffix) && b.is_char_boundary(b.len() - suffix)) {
        suffix -= 1;
    }
    (prefix, suffix)
}

/// A Version that is not the opened files with some texts changed: it has files the opened ones lack or lacks ones they
/// have, or it changes the manifest (which decides which files load), so it keeps its own copy and sources.
struct Own {
    files: Vec<RunFile>,
    sources: MemorySources,
}

/// One version of the package files: its name in the run's log (empty: the files the run opened with), and its files.
pub(super) struct Version {
    pub(super) label: String,
    base: Rc<Base>,
    changed: Vec<Changed>,
    own: Option<Own>,
}

impl Version {
    /// The version of the files the run opened with.
    pub(super) fn opened(files: Vec<RunFile>) -> Version {
        let sources = sources_of(&files);
        Version {
            label: String::new(),
            base: Rc::new(Base { files, sources }),
            changed: Vec::new(),
            own: None,
        }
    }

    /// The version named `label` of `files`, over the files `self` (the opened version) holds.
    pub(super) fn derive(&self, label: String, files: Vec<RunFile>) -> Version {
        let base = &self.base;
        let same_paths =
            files.len() == base.files.len() && files.iter().zip(&base.files).all(|(f, b)| f.path == b.path);
        let manifest_changed = files
            .iter()
            .zip(&base.files)
            .any(|(f, b)| f != b && f.path.split_once('/').is_some_and(|(_, p)| p == MANIFEST_PATH));
        if !same_paths || manifest_changed {
            let sources = sources_of(&files);
            return Version {
                label,
                base: Rc::clone(base),
                changed: Vec::new(),
                own: Some(Own { files, sources }),
            };
        }
        let changed = files
            .into_iter()
            .zip(&base.files)
            .enumerate()
            .filter(|(_, (f, b))| f != *b)
            .map(|(at, (file, b))| {
                // sources read the first file of a path, so a later file at the same path shows through nothing
                let first = base.files.iter().position(|o| o.path == file.path) == Some(at);
                let live = first
                    && match file.path.split_once('/') {
                        Some((package, path)) if path.ends_with(".bench") => base
                            .sources
                            .package_paths(package)
                            .is_some_and(|paths| paths.iter().any(|p| p == path)),
                        Some((package, path)) => base.sources.data_file(Some(package), path).is_some(),
                        None => false,
                    };
                Changed::of(at, file, &lossy(b), live)
            })
            .collect();
        Version {
            label,
            base: Rc::clone(base),
            changed,
            own: None,
        }
    }

    /// Whether `files` are the files this (the opened) version holds.
    pub(super) fn is_files_of_opened(&self, files: &[RunFile]) -> bool {
        self.base.files == files
    }

    /// Whether this and `other` hold the same files: a version's label is a hash of what its files say, so
    /// equal labels are equal files (the opened version's empty label is its own).
    pub(super) fn same_files(&self, other: &Version) -> bool {
        self.label == other.label
    }

    /// The text of the file a job names `path` (`<package label>/<path in the package>`).
    pub(super) fn file(&self, path: &str) -> Option<Cow<'_, str>> {
        if let Some(o) = &self.own {
            return o.files.iter().find(|f| f.path == path).map(lossy);
        }
        let at = self.base.files.iter().position(|f| f.path == path)?;
        let opened = lossy(&self.base.files[at]);
        match self.changed.iter().find(|c| c.at == at) {
            Some(c) => Some(Cow::Owned(c.text(&opened).into_owned())),
            None => Some(opened),
        }
    }

    /// Every file, in the order the run opened with (or the version's own).
    pub(super) fn files(&self) -> Vec<RunFile> {
        if let Some(o) = &self.own {
            return o.files.clone();
        }
        self.base
            .files
            .iter()
            .enumerate()
            .map(|(at, b)| match self.changed.iter().find(|c| c.at == at) {
                Some(c) => RunFile {
                    pkg: c.pkg,
                    path: b.path.clone(),
                    bytes: match &c.edit {
                        Edit::Whole(bytes) => bytes.clone(),
                        Edit::Patch { .. } => c.text(&lossy(b)).into_owned().into_bytes(),
                    },
                },
                None => b.clone(),
            })
            .collect()
    }

    /// These files with the one at `path` holding `text`.
    pub(super) fn with_file(&self, path: &str, text: &str) -> Vec<RunFile> {
        self.with_files(&[(path.to_owned(), text.to_owned())])
    }

    /// These files with each of `changes` (`(path, text)`) in place.
    pub(super) fn with_files(&self, changes: &[(String, String)]) -> Vec<RunFile> {
        let mut files = self.files();
        for f in &mut files {
            if let Some((_, text)) = changes.iter().find(|(p, _)| *p == f.path) {
                f.bytes = text.as_bytes().to_vec();
            }
        }
        files
    }

    /// The files whose text differs from the files the run opened with, as `(path, text)` (`WorkbenchRecord::versions`).
    pub(super) fn differing(&self) -> Vec<(String, String)> {
        self.files()
            .into_iter()
            .filter(|f| self.opened_bytes(&f.path) != Some(f.bytes.as_slice()))
            .map(|f| {
                let text = lossy(&f).into_owned();
                (f.path, text)
            })
            .collect()
    }

    /// The bytes of file text this version stores itself, the opened files' own included for the opened version.
    pub(super) fn stored_bytes(&self) -> usize {
        match &self.own {
            Some(o) => o.files.iter().map(|f| f.bytes.len()).sum(),
            None if self.label.is_empty() => self.base.files.iter().map(|f| f.bytes.len()).sum(),
            None => self.changed.iter().map(Changed::stored_bytes).sum(),
        }
    }

    fn sources(&self) -> &MemorySources {
        self.own.as_ref().map_or(&self.base.sources, |o| &o.sources)
    }

    /// The changed file of package `package` at `path` that shows through the opened sources.
    fn shown(&self, package: &str, path: &str) -> Option<&Changed> {
        self.changed
            .iter()
            .find(|c| c.live && c.path.split_once('/') == Some((package, path)))
    }

    /// The bytes the run opened with of the file at `path` (a job's path).
    fn opened_bytes(&self, path: &str) -> Option<&[u8]> {
        self.base
            .files
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.bytes.as_slice())
    }

    /// The text the run opened with of the file at `path`.
    fn opened_text(&self, path: &str) -> Option<Cow<'_, str>> {
        self.base.files.iter().find(|f| f.path == path).map(lossy)
    }
}

impl SourceProvider for Version {
    fn file(&self, path: &str) -> Option<String> {
        self.sources().file(path)
    }

    fn package(&self, name: &str) -> Option<String> {
        self.sources().package(name)
    }

    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        self.sources().package_paths(name)
    }

    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        match self.shown(name, path).filter(|_| path.ends_with(".bench")) {
            Some(c) => Some(c.text(&self.opened_text(&c.path).unwrap_or_default()).into_owned()),
            None => self.sources().package_file(name, path),
        }
    }

    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        let shown = package
            .and_then(|p| self.shown(p, path))
            .filter(|_| !path.ends_with(".bench"));
        match shown.map(|c| &c.edit) {
            Some(Edit::Whole(bytes)) => Some(bytes.as_slice()),
            _ => self.sources().data_file(package, path),
        }
    }

    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        self.sources().data_glob(package, pattern)
    }

    fn package_notes(&self, name: &str) -> Vec<PackageNote> {
        self.sources().package_notes(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, text: &str) -> RunFile {
        RunFile {
            pkg: 1,
            path: path.to_owned(),
            bytes: text.to_owned().into(),
        }
    }

    fn opened_files() -> Vec<RunFile> {
        vec![
            file("lens/lens.bench", "let radius = 1\nlet far = 2\n"),
            file("lens/glass.bench", "let index = 2\n"),
            file("lens/table.json", "{\"a\":1}"),
            file("sensor/sensor.bench", "let size = 3\n"),
        ]
    }

    /// Every read a `SourceProvider` answers, for the files of `files`, as `provider` gives them.
    fn reads(provider: &dyn SourceProvider, files: &[RunFile]) -> Vec<String> {
        let mut out = Vec::new();
        for f in files {
            let (package, path) = f.path.split_once('/').expect("a package file");
            out.push(format!("{:?}", provider.package_paths(package)));
            out.push(format!("{:?}", provider.package_file(package, path)));
            out.push(format!("{:?}", provider.data_file(Some(package), path)));
            out.push(format!("{:?}", provider.data_glob(Some(package), "*.json")));
            out.push(format!("{:?}", provider.package(package)));
        }
        out
    }

    fn derived(opened: &Version, files: &[RunFile]) -> Version {
        opened.derive("v".to_owned(), files.to_vec())
    }

    #[test]
    fn a_version_reads_every_file_as_sources_made_from_all_of_its_files_do() {
        let opened = Version::opened(opened_files());
        let mut module = opened_files();
        module[0].bytes = ("let radius = 9\nlet far = 2\n".to_owned()).into();
        let mut data = opened_files();
        data[2].bytes = ("{\"a\":2}".to_owned()).into();
        let mut both = module.clone();
        both[2].bytes = ("{\"a\":3}".to_owned()).into();
        let mut other_package = opened_files();
        other_package[3].bytes = ("let size = 4\n".to_owned()).into();
        let mut grown = opened_files();
        grown[0].bytes = ("let radius = 1\nlet near = 7\nlet far = 2\n".to_owned()).into();
        let mut shrunk = opened_files();
        shrunk[0].bytes = ("let far = 2\n".to_owned()).into();
        let mut emptied = opened_files();
        emptied[1].bytes = Vec::new();
        for files in [
            opened_files(),
            module,
            data,
            both,
            other_package,
            grown,
            shrunk,
            emptied,
        ] {
            let v = derived(&opened, &files);
            assert_eq!(reads(&v, &files), reads(&sources_of(&files), &files));
            assert_eq!(v.files(), files, "files read back in order");
            for f in &files {
                assert_eq!(v.file(&f.path).as_deref(), f.text());
            }
        }
    }

    #[test]
    fn a_patch_of_text_with_multibyte_characters_splits_on_a_boundary() {
        let opened = Version::opened(vec![file("p/a.bench", "let s = \"\u{e9}\u{e8}\"\n")]);
        for text in [
            "let s = \"\u{e8}\u{e9}\"\n",
            "let s = \"\u{e9}\u{ea}\"\n",
            "let s = \"\u{ea}\u{e8}\"\n",
            "",
        ] {
            let files = vec![file("p/a.bench", text)];
            let v = derived(&opened, &files);
            assert_eq!(v.files(), files);
            assert_eq!(v.package_file("p", "a.bench").as_deref(), Some(text));
        }
    }

    #[test]
    fn a_file_changed_then_changed_back_reads_the_opened_text() {
        let opened = Version::opened(opened_files());
        let changed = derived(
            &opened,
            &opened.with_file("lens/lens.bench", "let radius = 5\nlet far = 2\n"),
        );
        assert_eq!(
            changed.file("lens/lens.bench").as_deref(),
            Some("let radius = 5\nlet far = 2\n")
        );
        assert_eq!(
            changed.package_file("lens", "lens.bench").as_deref(),
            Some("let radius = 5\nlet far = 2\n")
        );
        let back = derived(
            &opened,
            &changed.with_file("lens/lens.bench", "let radius = 1\nlet far = 2\n"),
        );
        assert!(opened.is_files_of_opened(&back.files()));
        assert_eq!(
            back.file("lens/lens.bench").as_deref(),
            Some("let radius = 1\nlet far = 2\n")
        );
        assert_eq!(
            back.package_file("lens", "lens.bench").as_deref(),
            Some("let radius = 1\nlet far = 2\n")
        );
        assert!(back.differing().is_empty());
        assert_eq!(back.stored_bytes(), 0);
    }

    #[test]
    fn a_version_keeps_only_the_span_of_a_file_that_differs() {
        let opened = Version::opened(opened_files());
        let v = derived(
            &opened,
            &opened.with_file("lens/lens.bench", "let radius = 12\nlet far = 2\n"),
        );
        assert_eq!(v.stored_bytes(), "2".len(), "a module keeps only the span that differs");
        assert_eq!(
            v.differing(),
            vec![(
                "lens/lens.bench".to_owned(),
                "let radius = 12\nlet far = 2\n".to_owned()
            )]
        );
        assert!(v.own.is_none(), "a text change alone is an overlay");
    }

    /// Two packages may share a label (`Texts`), so two files may share a path with different opened texts: each
    /// reads back its own text, as the whole list would.
    #[test]
    fn two_files_at_one_path_each_read_back_their_own_text() {
        let long = "let radius = 1\nlet far = 2\nlet more = 3\n";
        let short = "let a = 1\n";
        let opened = Version::opened(vec![file("lens/lens.bench", long), file("lens/lens.bench", short)]);
        let files = vec![
            file("lens/lens.bench", "let radius = 9\nlet far = 2\nlet more = 3\n"),
            file("lens/lens.bench", short),
        ];
        let v = derived(&opened, &files);
        assert_eq!(v.files(), files);
        let both = vec![
            file("lens/lens.bench", "let x = 1\n"),
            file("lens/lens.bench", "let x = 1\n"),
        ];
        let v = derived(&opened, &both);
        assert_eq!(v.files(), both);
        assert_eq!(
            v.differing(),
            vec![("lens/lens.bench".to_owned(), "let x = 1\n".to_owned()); 2]
        );
    }

    #[test]
    fn a_manifest_change_or_another_set_of_files_keeps_its_own_sources() {
        let opened = Version::opened(opened_files());
        let mut added = opened_files();
        added.push(file("lens/extra.bench", "let extra = 1\n"));
        let v = derived(&opened, &added);
        assert!(v.own.is_some());
        assert_eq!(reads(&v, &added), reads(&sources_of(&added), &added));
        let mut removed = opened_files();
        removed.pop();
        let v = derived(&opened, &removed);
        assert!(v.own.is_some());
        assert_eq!(reads(&v, &removed), reads(&sources_of(&removed), &removed));
        let mut with_manifest = opened_files();
        with_manifest.push(file("lens/wb-package.json", "{}"));
        let base = Version::opened(with_manifest.clone());
        with_manifest[4].bytes = ("{\"changed\":true}".to_owned()).into();
        let v = derived(&base, &with_manifest);
        assert!(v.own.is_some());
        assert_eq!(
            reads(&v, &with_manifest),
            reads(&sources_of(&with_manifest), &with_manifest)
        );
    }
}
