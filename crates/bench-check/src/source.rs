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
    /// The text of a package's one file, named as `use <name>` writes it.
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
    /// path (against the declaring file's folder, `a/b.json`). `package` is the package whose file
    /// declares it (the name `use <name>` writes; `None` for the entry program's own files), so
    /// two packages that hold one path are told apart. `None` when the host holds no such file:
    /// the checker then cannot know what the file lists, and takes any name of a kind read from
    /// it. The checker does no I/O, so the host decides what a path reaches.
    fn data_file(&self, _package: Option<&str>, _path: &str) -> Option<&[u8]> {
        None
    }
    /// The paths of the data files a glob (`<dir>/*.<ext>`, resolved like a `use` path) matches in
    /// `package` (as for `data_file`), each readable through `data_file`. `None` when the host
    /// cannot list them, as for a single file it does not hold; `Some` of an empty list is a
    /// folder with no such file.
    fn data_glob(&self, _package: Option<&str>, _pattern: &str) -> Option<Vec<String>> {
        None
    }
    /// Why `use <name>` found no package, when the host knows more than "none by that name":
    /// each note becomes an error at the `use`, in place of the checker's own `A005`. Empty keeps
    /// `A005`.
    fn package_notes(&self, _name: &str) -> Vec<PackageNote> {
        Vec::new()
    }
}

/// One finding a host gives for a package it could not use (where it looked, what is wrong with
/// the folder it found).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageNote {
    pub code: String,
    pub message: String,
    pub tip: String,
    /// An error for a package that could not be used; a warning for one the host loaded and still has a finding on.
    pub severity: wb_base::Severity,
}

impl PackageNote {
    /// A finding that keeps the package from being used.
    pub fn error(code: &str, message: impl Into<String>, tip: impl Into<String>) -> Self {
        Self::at(wb_base::Severity::Error, code, message, tip)
    }
    /// A finding on a package the host did load.
    pub fn warning(code: &str, message: impl Into<String>, tip: impl Into<String>) -> Self {
        Self::at(wb_base::Severity::Warning, code, message, tip)
    }
    fn at(severity: wb_base::Severity, code: &str, message: impl Into<String>, tip: impl Into<String>) -> Self {
        PackageNote {
            code: code.to_string(),
            message: message.into(),
            tip: tip.into(),
            severity,
        }
    }
}

/// A data file or glob as the checker keys it: the package that declared it, and its resolved path.
pub(crate) type DataKey = (Option<String>, String);

/// A provider over text held in memory.
#[derive(Clone, Debug, Default)]
pub struct MemorySources {
    files: Vec<(String, String)>,
    packages: Vec<(String, String)>,
    manifests: Vec<(String, Vec<(String, String)>)>,
    data: Vec<(Option<String>, String, Vec<u8>)>,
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

    /// A data file a `file` declaration of the entry program reads, by its resolved path
    /// (`[settle.data-checked]`).
    pub fn with_data_file(mut self, path: &str, bytes: &[u8]) -> MemorySources {
        self.data.push((None, path.to_string(), bytes.to_vec()));
        self
    }

    /// A data file a `file` declaration of package `package` reads, by its path inside the package.
    pub fn with_package_data_file(mut self, package: &str, path: &str, bytes: &[u8]) -> MemorySources {
        self.data
            .push((Some(package.to_string()), path.to_string(), bytes.to_vec()));
        self
    }

    /// A package of several files, as its manifest lists them: `use <name>` loads all of them.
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
    fn data_file(&self, package: Option<&str>, path: &str) -> Option<&[u8]> {
        self.data
            .iter()
            .find(|(k, p, _)| k.as_deref() == package && p == path)
            .map(|(_, _, b)| b.as_slice())
    }
    /// Known once the host holds any data file at all (a test that gives none has not said).
    fn data_glob(&self, package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
        if self.data.is_empty() {
            return None;
        }
        Some(
            self.data
                .iter()
                .filter(|(k, p, _)| k.as_deref() == package && glob_stem(pattern, p).is_some())
                .map(|(_, p, _)| p.clone())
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
/// file, every path is data. It names no package, so `use <name>` finds nothing here; a host that
/// resolves a manifest's modules wraps it.
impl SourceProvider for OrderedMap<String, Vec<u8>> {
    fn file(&self, path: &str) -> Option<String> {
        String::from_utf8(self.get(path)?.clone()).ok()
    }
    fn package(&self, _name: &str) -> Option<String> {
        None
    }
    fn data_file(&self, _package: Option<&str>, path: &str) -> Option<&[u8]> {
        self.get(path).map(Vec::as_slice)
    }
    fn data_glob(&self, _package: Option<&str>, pattern: &str) -> Option<Vec<String>> {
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
    /// Loaded as a package (`use <name>`), not as a file the user edits.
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
    pub data: OrderedMap<DataKey, Vec<u8>>,
    /// The files each glob matched, by resolved pattern, in the order of their stems; a glob the host could not
    /// list has no entry.
    pub globs: OrderedMap<DataKey, Vec<String>>,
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
    data: OrderedMap<DataKey, Vec<u8>>,
    globs: OrderedMap<DataKey, Vec<String>>,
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
            let key: DataKey = (pkg.clone(), full.clone());
            if p.contains('*') {
                if !self.globs.contains_key(&key)
                    && let Some(mut found) = self.provider.data_glob(pkg.as_deref(), &full)
                {
                    found.retain(|f| glob_stem(&full, f).is_some());
                    // `[settle.file-paths]`: code-point order of the stem, not of the path (`d/a-b` before `d/a.json`).
                    found.sort_by_cached_key(|f| glob_stem(&full, f));
                    for f in &found {
                        if let Some(b) = self.provider.data_file(pkg.as_deref(), f) {
                            self.data.insert((pkg.clone(), f.clone()), b.to_vec());
                        }
                    }
                    self.globs.insert(key, found);
                }
            } else if !self.data.contains_key(&key)
                && let Some(b) = self.provider.data_file(pkg.as_deref(), &full)
            {
                self.data.insert(key, b.to_vec());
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
                // a built-in package's own files find each other whatever the host holds
                Some(p) => crate::builtin::file(p, &path)
                    .map(str::to_owned)
                    .or_else(|| self.provider.package_file(p, &path)),
                None => self.provider.file(&path),
            };
            (key, path, text)
        } else {
            pkg = Some(u.path.clone());
            if !u.bare {
                self.quoted_package(from, u);
            }
            if let Some(builtin) = crate::builtin::files(&u.path) {
                return self.load_builtin(from, u, builtin);
            }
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
                if !u.is_file {
                    let notes = self.provider.package_notes(&u.path);
                    if !notes.is_empty() {
                        // The host's codes are its own (a package's `K` findings), not the registry's.
                        self.push_notes(from, u, notes);
                        return None;
                    }
                }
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

    /// `use workbench`, `use png` and the other kit packages: the kit's own text, before any package a host holds
    /// (`[wb.kit-package]`). A host's package of that name with other text is refused. A package of one file is keyed
    /// by its name; one of several is loaded as a manifest package is, each file under its own path, the first
    /// standing for the package.
    fn load_builtin(&mut self, from: FileId, u: &Use, files: &[crate::builtin::File]) -> Option<FileId> {
        let key = format!("pkg:{}", u.path);
        if let Some(&id) = self.keys.get(&key) {
            return Some(id);
        }
        let single = files.len() == 1;
        // asked first: a host loads the package on the first ask, and only then has findings to report
        let other = self.host_holds_other(&u.path, files);
        // A folder the host holds under the kit's name that is itself wrong (a stale manifest hash) is
        // reported as the host reports any package's findings.
        // (Not "no such package": the kit's own is built in, so a folder need not exist.)
        let notes = self
            .provider
            .package_notes(&u.path)
            .into_iter()
            .filter(|n| n.code != codes::USE_UNRESOLVED)
            .collect();
        self.push_notes(from, u, notes);
        if other {
            self.err(
                from,
                codes::BUILTIN_PACKAGE,
                u.span,
                format!(
                    "`{}` is a package of the kit's, built in: a package of that name is refused.",
                    u.path
                ),
                &format!(
                    "Use the kit's own `{}` (`wb help package {}` prints what it exports), or rename your package: a built-in name is found before any folder.",
                    u.path, u.path
                ),
            );
        }
        if single {
            return Some(self.add(key, u.path.clone(), files[0].1, Some(u.path.clone())));
        }
        let mut first = None;
        for (path, text) in files {
            let key = format!("pkg:{}/{path}", u.path);
            let id = match self.keys.get(&key) {
                Some(&id) => id,
                None => self.add(key, (*path).to_owned(), text, Some(u.path.clone())),
            };
            first.get_or_insert(id);
        }
        if let Some(id) = first {
            self.keys.insert(key, id);
        }
        first
    }

    /// Whether the host holds a package named `name` that is not the kit's `files`: a package of one file is compared with
    /// the host's first file, any other with every file of the host's package, by path and text.
    fn host_holds_other(&self, name: &str, files: &[crate::builtin::File]) -> bool {
        if let [(_, text)] = files {
            let held = self.provider.package(name).or_else(|| {
                let paths = self.provider.package_paths(name)?;
                self.provider.package_file(name, paths.first()?)
            });
            return held.is_some_and(|h| h.trim_end() != text.trim_end());
        }
        let Some(paths) = self.provider.package_paths(name) else {
            return false;
        };
        paths.len() != files.len()
            || files.iter().any(|(path, text)| {
                self.provider
                    .package_file(name, path)
                    .is_none_or(|h| h.trim_end() != text.trim_end())
            })
    }

    /// Loads every file a manifest package lists; the first stands for the package in `uses`.
    /// The host's findings on a package, at the `use`; the codes are the host's own, outside the registry.
    fn push_notes(&mut self, from: FileId, u: &Use, notes: Vec<PackageNote>) {
        for n in notes {
            self.diags.push(FileDiagnostic {
                file: from,
                diagnostic: wb_base::Diagnostic {
                    code: n.code,
                    severity: n.severity,
                    message: n.message,
                    tip: n.tip,
                    range: u.span,
                    edits: Vec::new(),
                    applicability: wb_base::Applicability::Safe,
                },
            });
        }
    }

    fn load_manifest(&mut self, from: FileId, u: &Use, paths: &[String]) -> Option<FileId> {
        let name = u.path.clone();
        if !self
            .keys
            .contains_key(&format!("pkg:{name}/{}", paths.first().map_or("", String::as_str)))
        {
            // A package the host loaded can still carry findings (an author's package with a stale hash).
            let notes = self.provider.package_notes(&name);
            self.push_notes(from, u, notes);
        }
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

    /// `use <package>`: a package is named bare. The fix rewrites the string to the name when the
    /// string is a plain identifier; loading goes on, so the program's other findings still show.
    fn quoted_package(&mut self, from: FileId, u: &Use) {
        let mut diagnostic = crate::sema::diagnostic(
            codes::USE_PACKAGE_QUOTED,
            format!("A package is named bare, not in quotes: `{}`.", u.path),
            "Write the package's name without quotes, as `use <package> { <name> }`; only a file is quoted.",
            u.path_span,
        );
        if is_identifier(&u.path) {
            diagnostic.edits = vec![wb_base::Edit {
                range: u.path_span,
                text: u.path.clone(),
            }];
            diagnostic.applicability = wb_base::Applicability::Safe;
        }
        self.diags.push(FileDiagnostic { file: from, diagnostic });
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

fn is_identifier(s: &str) -> bool {
    // a reserved word does not parse bare, so the fix would write a `use` the parser refuses
    let mut cs = s.chars();
    !bench_syntax::lexer::is_reserved(s)
        && cs.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
