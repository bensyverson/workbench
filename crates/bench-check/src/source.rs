//! Finding and parsing every file a program uses, through a trait the caller implements.

use crate::checked::{FileDiagnostic, FileId};
use crate::codes;
use bench_syntax::{Parsed, ast::Use, parse};
use wb_base::{OrderedMap, Span};

/// Where source text comes from. The checker does no I/O: a host (a test, the page, a CLI)
/// answers these two questions.
pub trait SourceProvider {
    /// The text of the file at `path`. The checker has already resolved an import against the
    /// importing file's folder (`[decide.file-imports]`), so `path` is normalized: `a/b.bench`.
    fn file(&self, path: &str) -> Option<String>;
    /// The text of a package's one file, named as `use "<name>"` writes it.
    fn package(&self, name: &str) -> Option<String>;
    /// The `.bench` paths a package's manifest lists, when it is a manifest package of several
    /// files (`[decide.package-exports]`); `None` makes `package` the package's one file.
    fn package_paths(&self, _name: &str) -> Option<Vec<String>> {
        None
    }
    /// The text of one file of a manifest package, by a path `package_paths` listed.
    fn package_file(&self, _name: &str, _path: &str) -> Option<String> {
        None
    }
    /// The bytes of a data file a `file` declaration names, by the path resolved like a `use`
    /// path (against the declaring file's folder, `a/b.json`). `None` when the host holds no such
    /// file: the checker then cannot know what the file lists, and takes any name of a kind
    /// read from it. The checker does no I/O, so the host decides what a path reaches.
    fn data_file(&self, _path: &str) -> Option<&[u8]> {
        None
    }
    /// The paths of the data files a glob (`<dir>/*.<ext>`, resolved like a `use` path) matches,
    /// each readable through `data_file`. `None` when the host cannot list them, as for a single
    /// file it does not hold; `Some` of an empty list is a folder with no such file.
    fn data_glob(&self, _pattern: &str) -> Option<Vec<String>> {
        None
    }
}

/// A provider over text held in memory.
#[derive(Clone, Debug, Default)]
pub struct MemorySources {
    files: Vec<(String, String)>,
    packages: Vec<(String, String)>,
    manifests: Vec<(String, Vec<(String, String)>)>,
    data: Vec<(String, Vec<u8>)>,
}

impl MemorySources {
    pub fn new() -> MemorySources {
        MemorySources::default()
    }
    pub fn with_file(mut self, path: &str, text: &str) -> MemorySources {
        self.files.push((path.to_string(), text.to_string()));
        self
    }
    pub fn with_package(mut self, name: &str, text: &str) -> MemorySources {
        self.packages.push((name.to_string(), text.to_string()));
        self
    }

    /// A data file a `file` declaration reads, by its resolved path (`[settle.data-checked]`).
    pub fn with_data_file(mut self, path: &str, bytes: &[u8]) -> MemorySources {
        self.data.push((path.to_string(), bytes.to_vec()));
        self
    }

    /// A package of several files, as its manifest lists them: `use "<name>"` loads all of them.
    pub fn with_package_files(mut self, name: &str, files: &[(&str, &str)]) -> MemorySources {
        let files = files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect();
        self.manifests.push((name.to_string(), files));
        self
    }
}

impl SourceProvider for MemorySources {
    fn package_paths(&self, name: &str) -> Option<Vec<String>> {
        let (_, files) = self.manifests.iter().find(|(n, _)| n == name)?;
        Some(files.iter().map(|(p, _)| p.clone()).collect())
    }
    fn package_file(&self, name: &str, path: &str) -> Option<String> {
        let (_, files) = self.manifests.iter().find(|(n, _)| n == name)?;
        files.iter().find(|(p, _)| p == path).map(|(_, t)| t.clone())
    }
    fn data_file(&self, path: &str) -> Option<&[u8]> {
        self.data.iter().find(|(p, _)| p == path).map(|(_, b)| b.as_slice())
    }
    /// Known once the host holds any data file at all (a test that gives none has not said).
    fn data_glob(&self, pattern: &str) -> Option<Vec<String>> {
        if self.data.is_empty() {
            return None;
        }
        Some(
            self.data
                .iter()
                .filter(|(p, _)| glob_stem(pattern, p).is_some())
                .map(|(p, _)| p.clone())
                .collect(),
        )
    }
    fn file(&self, path: &str) -> Option<String> {
        self.files.iter().find(|(p, _)| p == path).map(|(_, t)| t.clone())
    }
    fn package(&self, name: &str) -> Option<String> {
        self.packages.iter().find(|(p, _)| p == name).map(|(_, t)| t.clone())
    }
}

/// A package's files map (`wb_package::Files`: path to bytes) as a provider: a `.bench` path is a
/// file, every path is data. It names no package, so `use "<name>"` finds nothing here; a host that
/// resolves a manifest's modules wraps it.
impl SourceProvider for OrderedMap<String, Vec<u8>> {
    fn file(&self, path: &str) -> Option<String> {
        String::from_utf8(self.get(path)?.clone()).ok()
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
    }
    fn data_file(&self, path: &str) -> Option<&[u8]> {
        self.get(path).map(Vec::as_slice)
    }
    fn data_glob(&self, pattern: &str) -> Option<Vec<String>> {
        Some(
            self.iter()
                .map(|(p, _)| p)
                .filter(|p| glob_stem(pattern, p).is_some())
                .cloned()
                .collect(),
        )
    }
}

/// One loaded file.
pub(crate) struct SourceFile {
    pub path: String,
    /// Loaded as a package (`use "<name>"`), not as a file the user edits.
    pub package: bool,
    /// The package this file belongs to: a file a package lists, and every file those `use` by
    /// path. `None` for the entry file and the files only it reaches (`[pkg.export]`).
    pub pkg: Option<String>,
    /// The source text, for an edit that needs the line around a node.
    pub text: String,
    pub parsed: Parsed,
    /// Parallel to `parsed.file.uses`: the file each `use` loaded, `None` when it did not.
    pub uses: Vec<Option<FileId>>,
}

pub(crate) struct Sources {
    pub files: Vec<SourceFile>,
    /// Filled after loading: each file's own names, imports and qualifiers.
    pub scopes: Vec<crate::scope::FileScope>,
    /// The bytes of each data file a `file` declaration names, by resolved path (`[settle.data-checked]`).
    pub data: OrderedMap<String, Vec<u8>>,
    /// The files each glob matched, by resolved pattern, in the order of their stems; a glob the host could not
    /// list has no entry.
    pub globs: OrderedMap<String, Vec<String>>,
}

impl Sources {
    /// A file that did not parse cleanly is not checked; its names still exist, so uses of them
    /// elsewhere stay silent.
    pub fn is_broken(&self, file: FileId) -> bool {
        !self.files[file.0 as usize].parsed.diagnostics.is_empty()
    }
}

const MAX_IMPORT_DEPTH: usize = 64;

/// Loads the entry file and everything it uses. Files are numbered in the order found, the
/// entry first. Findings about a `use` (missing, cycle) go to `diags`.
pub(crate) fn load(
    entry_path: &str,
    entry_text: &str,
    provider: &dyn SourceProvider,
    diags: &mut Vec<FileDiagnostic>,
) -> Sources {
    let mut ld = Loader {
        provider,
        files: Vec::new(),
        keys: OrderedMap::new(),
        stack: Vec::new(),
        diags,
        data: OrderedMap::new(),
        globs: OrderedMap::new(),
    };
    ld.add(format!("file:{entry_path}"), entry_path.to_string(), entry_text, None);
    Sources {
        files: ld.files,
        scopes: Vec::new(),
        data: ld.data,
        globs: ld.globs,
    }
}

struct Loader<'a> {
    provider: &'a dyn SourceProvider,
    files: Vec<SourceFile>,
    keys: OrderedMap<String, FileId>,
    /// Keys of the files being loaded, to find a cycle.
    stack: Vec<String>,
    diags: &'a mut Vec<FileDiagnostic>,
    data: OrderedMap<String, Vec<u8>>,
    globs: OrderedMap<String, Vec<String>>,
}

impl Loader<'_> {
    fn add(&mut self, key: String, path: String, text: &str, pkg: Option<String>) -> FileId {
        let id = FileId(self.files.len() as u32);
        self.keys.insert(key.clone(), id);
        let parsed = parse(text);
        let uses_src: Vec<Use> = parsed.file.uses.clone();
        for d in &parsed.file.decls {
            let bench_syntax::ast::Decl::File { path: p, .. } = d else {
                continue;
            };
            // A path the check refuses (A061: outside the package, absolute, a bad glob) is never
            // handed to the host, so its bytes can't leak into a diagnostic.
            if crate::modfile::path_problem(p, p.contains('*')).is_some() {
                continue;
            }
            let full = join_path(&path, p);
            if p.contains('*') {
                if !self.globs.contains_key(&full)
                    && let Some(mut found) = self.provider.data_glob(&full)
                {
                    found.retain(|f| glob_stem(&full, f).is_some());
                    // `[settle.file-paths]`: code-point order of the stem, not of the path (`d/a-b` before `d/a.json`).
                    found.sort_by_cached_key(|f| glob_stem(&full, f));
                    for f in &found {
                        if let Some(b) = self.provider.data_file(f) {
                            self.data.insert(f.clone(), b.to_vec());
                        }
                    }
                    self.globs.insert(full, found);
                }
            } else if !self.data.contains_key(&full)
                && let Some(b) = self.provider.data_file(&full)
            {
                self.data.insert(full, b.to_vec());
            }
        }
        self.files.push(SourceFile {
            path: path.clone(),
            package: key.starts_with("pkg:"),
            pkg: pkg.clone(),
            text: text.to_string(),
            parsed,
            uses: Vec::new(),
        });
        self.stack.push(key);
        let mut resolved = Vec::new();
        for u in &uses_src {
            resolved.push(self.load_use(id, &path, pkg.as_deref(), u));
        }
        self.stack.pop();
        self.files[id.0 as usize].uses = resolved;
        id
    }

    fn load_use(&mut self, from: FileId, from_path: &str, from_pkg: Option<&str>, u: &Use) -> Option<FileId> {
        let mut pkg: Option<String> = from_pkg.map(str::to_string);
        let (key, path, text) = if u.is_file {
            let path = join_path(from_path, &u.path);
            let key = match from_pkg {
                Some(p) => format!("pkg:{p}/{path}"),
                None => format!("file:{path}"),
            };
            if self.stack.contains(&key) {
                self.err(
                    from,
                    codes::USE_CYCLE,
                    u.span,
                    format!("`{}` imports itself, directly or through other files.", u.path),
                    "Move what both files need into a third file.",
                );
                return None;
            }
            if let Some(&id) = self.keys.get(&key) {
                return Some(id);
            }
            let text = match from_pkg {
                Some(p) => self.provider.package_file(p, &path),
                None => self.provider.file(&path),
            };
            (key, path, text)
        } else {
            pkg = Some(u.path.clone());
            if let Some(paths) = self.provider.package_paths(&u.path) {
                return self.load_manifest(from, u, &paths);
            }
            let key = format!("pkg:{}", u.path);
            if self.stack.contains(&key) {
                self.err(
                    from,
                    codes::USE_CYCLE,
                    u.span,
                    format!("Package `{}` imports itself, directly or through other files.", u.path),
                    "Move what both need into a third file.",
                );
                return None;
            }
            if let Some(&id) = self.keys.get(&key) {
                return Some(id);
            }
            (key, u.path.clone(), self.provider.package(&u.path))
        };
        if self.stack.len() >= MAX_IMPORT_DEPTH {
            self.err(
                from,
                codes::USE_UNRESOLVED,
                u.span,
                format!("`{}` is imported through more than {MAX_IMPORT_DEPTH} files.", u.path),
                "Flatten the chain of imports.",
            );
            return None;
        }
        match text {
            Some(text) => Some(self.add(key, path, &text, pkg)),
            None => {
                let what = if u.is_file { "file" } else { "package" };
                self.err(
                    from,
                    codes::USE_UNRESOLVED,
                    u.span,
                    format!("No {what} named `{}`.", u.path),
                    "Check the name; a file is found relative to the importing file's folder.",
                );
                None
            }
        }
    }

    /// Loads every file a manifest package lists; the first stands for the package in `uses`.
    fn load_manifest(&mut self, from: FileId, u: &Use, paths: &[String]) -> Option<FileId> {
        let name = u.path.clone();
        let Some(first_path) = paths.first() else {
            self.err(
                from,
                codes::USE_UNRESOLVED,
                u.span,
                format!("Package `{name}` lists no file."),
                "A package is the `.bench` files its manifest lists: list at least one.",
            );
            return None;
        };
        let first_key = format!("pkg:{name}/{first_path}");
        if self.stack.contains(&first_key) {
            self.err(
                from,
                codes::USE_CYCLE,
                u.span,
                format!("Package `{name}` imports itself, directly or through other files."),
                "Move what both need into a third file.",
            );
            return None;
        }
        let mut first = None;
        for path in paths {
            let key = format!("pkg:{name}/{path}");
            let id = match self.keys.get(&key) {
                Some(&id) => id,
                None => {
                    let Some(text) = self.provider.package_file(&name, path) else {
                        self.err(
                            from,
                            codes::USE_UNRESOLVED,
                            u.span,
                            format!("Package `{name}` lists `{path}`, which could not be read."),
                            "Check the manifest's file list against the files the package holds.",
                        );
                        continue;
                    };
                    self.add(key, path.clone(), &text, Some(name.clone()))
                }
            };
            first.get_or_insert(id);
        }
        first
    }

    fn err(&mut self, file: FileId, code: &str, span: Span, message: String, tip: &str) {
        self.diags.push(FileDiagnostic {
            file,
            diagnostic: crate::sema::diagnostic(code, message, tip, span),
        });
    }
}

/// `import` resolved against the folder of `from`: `a/b.bench` and `../c.bench` give `c.bench`
/// under `a`'s parent. `.` segments are dropped; a `..` past the root is dropped too.
pub(crate) fn join_path(from: &str, import: &str) -> String {
    let mut parts: Vec<&str> = match from.rfind('/') {
        Some(i) => from[..i].split('/').collect(),
        None => Vec::new(),
    };
    for seg in import.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// The file name without its extension when `path` is one of the files `pattern` (`<dir>/*.<ext>`)
/// matches: directly in `<dir>`, with a name and that extension.
pub fn glob_stem(pattern: &str, path: &str) -> Option<String> {
    let (dir, last) = match pattern.rfind('/') {
        Some(i) => (&pattern[..=i], &pattern[i + 1..]),
        None => ("", pattern),
    };
    let ext = last.strip_prefix('*')?;
    let name = path.strip_prefix(dir)?;
    let stem = name.strip_suffix(ext)?;
    (!stem.is_empty() && !stem.contains('/')).then(|| stem.to_string())
}

/// The qualifier a `use` gives: the last path segment without `.bench`.
pub(crate) fn qualifier_of(u: &Use) -> String {
    let last = u.path.rsplit('/').next().unwrap_or("");
    last.strip_suffix(".bench").unwrap_or(last).to_string()
}
