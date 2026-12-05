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
}

/// A provider over text held in memory.
#[derive(Clone, Debug, Default)]
pub struct MemorySources {
    files: Vec<(String, String)>,
    packages: Vec<(String, String)>,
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
}

impl SourceProvider for MemorySources {
    fn file(&self, path: &str) -> Option<String> {
        self.files.iter().find(|(p, _)| p == path).map(|(_, t)| t.clone())
    }
    fn package(&self, name: &str) -> Option<String> {
        self.packages.iter().find(|(p, _)| p == name).map(|(_, t)| t.clone())
    }
}

/// One loaded file.
pub(crate) struct SourceFile {
    pub path: String,
    /// Loaded as a package (`use "<name>"`), not as a file the user edits.
    pub package: bool,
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
    };
    ld.add(format!("file:{entry_path}"), entry_path.to_string(), entry_text);
    Sources {
        files: ld.files,
        scopes: Vec::new(),
    }
}

struct Loader<'a> {
    provider: &'a dyn SourceProvider,
    files: Vec<SourceFile>,
    keys: OrderedMap<String, FileId>,
    /// Keys of the files being loaded, to find a cycle.
    stack: Vec<String>,
    diags: &'a mut Vec<FileDiagnostic>,
}

impl Loader<'_> {
    fn add(&mut self, key: String, path: String, text: &str) -> FileId {
        let id = FileId(self.files.len() as u32);
        self.keys.insert(key.clone(), id);
        let parsed = parse(text);
        let uses_src: Vec<Use> = parsed.file.uses.clone();
        self.files.push(SourceFile {
            path: path.clone(),
            package: key.starts_with("pkg:"),
            text: text.to_string(),
            parsed,
            uses: Vec::new(),
        });
        self.stack.push(key);
        let mut resolved = Vec::new();
        for u in &uses_src {
            resolved.push(self.load_use(id, &path, u));
        }
        self.stack.pop();
        self.files[id.0 as usize].uses = resolved;
        id
    }

    fn load_use(&mut self, from: FileId, from_path: &str, u: &Use) -> Option<FileId> {
        let (key, path, text) = if u.is_file {
            let path = join_path(from_path, &u.path);
            let key = format!("file:{path}");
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
            (key, path.clone(), self.provider.file(&path))
        } else {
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
            Some(text) => Some(self.add(key, path, &text)),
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

/// The qualifier a `use` gives: the last path segment without `.bench`.
pub(crate) fn qualifier_of(u: &Use) -> String {
    let last = u.path.rsplit('/').next().unwrap_or("");
    last.strip_suffix(".bench").unwrap_or(last).to_string()
}
