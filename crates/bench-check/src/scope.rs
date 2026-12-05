//! Names at the top of a file: its own declarations, what it imports, and the qualifiers its
//! `use`s give. The core is a prelude behind all of these (`[lines.core-prelude]`).

use crate::checked::{DeclRef, FileDiagnostic, FileId};
use crate::codes;
use crate::sema::diagnostic;
use crate::source::{SourceFile, qualifier_of};
use bench_syntax::ast::Decl;
use wb_base::OrderedMap;

/// Names the language reserves for its own types: a declaration may not take one.
pub(crate) const BUILTIN_TYPE_NAMES: &[&str] = &[
    "int", "u8", "u16", "i16", "u32", "f64", "f32", "bool", "String", "Char", "Bytes", "Set", "vec2", "vec3", "vec4",
    "vec2f", "vec3f", "vec4f",
];

#[derive(Default)]
pub(crate) struct FileScope {
    /// Declarations of this file, by name. A duplicate keeps the first.
    pub own: OrderedMap<String, DeclRef>,
    /// What `use { ... }` brought in, by the name it is known as here.
    pub imports: OrderedMap<String, Vec<DeclRef>>,
    /// `<qualifier>.<name>`: each `use` gives its qualifier the files it names (two `use`s with
    /// one stem make the qualifier ambiguous).
    pub qualifiers: OrderedMap<String, Vec<FileId>>,
}

/// What a bare name means in a file.
pub(crate) enum Lookup {
    None,
    One(DeclRef),
    /// Two different sources give the name; the use must say which.
    Clash,
}

impl FileScope {
    pub fn lookup(&self, name: &str) -> Lookup {
        let mut found: Vec<DeclRef> = Vec::new();
        if let Some(d) = self.own.get(name) {
            found.push(*d);
        }
        if let Some(ds) = self.imports.get(name) {
            for d in ds {
                if !found.contains(d) {
                    found.push(*d);
                }
            }
        }
        match found.len() {
            0 => Lookup::None,
            1 => Lookup::One(found[0]),
            _ => Lookup::Clash,
        }
    }
}

/// The `pub` declaration `name` of a file, if it has one.
pub(crate) fn exported(files: &[SourceFile], scopes: &[FileScope], file: FileId, name: &str) -> Option<DeclRef> {
    let d = *scopes[file.0 as usize].own.get(name)?;
    let decl = &files[file.0 as usize].parsed.file.decls[d.index as usize];
    decl.head().public.then_some(d)
}

/// Collects each file's own names. Reports duplicates and reserved names.
pub(crate) fn collect_own(files: &[SourceFile], core: FileId, diags: &mut Vec<FileDiagnostic>) -> Vec<FileScope> {
    let mut out = Vec::new();
    for (fi, f) in files.iter().enumerate() {
        let mut scope = FileScope::default();
        let file = FileId(fi as u32);
        for (di, d) in f.parsed.file.decls.iter().enumerate() {
            let head = d.head();
            let r = DeclRef { file, index: di as u32 };
            if file == core {
                // The core is overloaded: a name may have several declarations.
                if !scope.own.contains_key(&head.name) {
                    scope.own.insert(head.name.clone(), r);
                }
                continue;
            }
            if BUILTIN_TYPE_NAMES.contains(&head.name.as_str()) || head.name == "core" {
                diags.push(FileDiagnostic {
                    file,
                    diagnostic: diagnostic(
                        codes::RESERVED_NAME,
                        format!("`{}` is a built-in name and cannot be declared.", head.name),
                        "Pick another name.",
                        head.span,
                    ),
                });
                continue;
            }
            if scope.own.contains_key(&head.name) {
                diags.push(FileDiagnostic {
                    file,
                    diagnostic: diagnostic(
                        codes::DUPLICATE_DECL,
                        format!(
                            "`{}` is declared twice in this file: types, functions and constants share one namespace.",
                            head.name
                        ),
                        "Rename one of them.",
                        head.span,
                    ),
                });
                continue;
            }
            scope.own.insert(head.name.clone(), r);
        }
        out.push(scope);
    }
    out
}

/// Fills each file's imports and qualifiers from its `use`s.
pub(crate) fn resolve_uses(files: &[SourceFile], scopes: &mut [FileScope], diags: &mut Vec<FileDiagnostic>) {
    for fi in 0..files.len() {
        let file = FileId(fi as u32);
        let f = &files[fi];
        for (ui, u) in f.parsed.file.uses.iter().enumerate() {
            let Some(target) = f.uses.get(ui).copied().flatten() else {
                continue;
            };
            let q = qualifier_of(u);
            let list = scopes[fi].qualifiers.get(&q).cloned();
            match list {
                Some(mut l) => {
                    if !l.contains(&target) {
                        l.push(target);
                    }
                    scopes[fi].qualifiers.insert(q, l);
                }
                None => {
                    scopes[fi].qualifiers.insert(q, vec![target]);
                }
            }
            let Some(names) = &u.names else {
                continue;
            };
            for n in names {
                match exported(files, scopes, target, &n.name) {
                    Some(d) => {
                        let local = n.alias.clone().unwrap_or_else(|| n.name.clone());
                        let mut v = scopes[fi].imports.get(&local).cloned().unwrap_or_default();
                        if !v.contains(&d) {
                            v.push(d);
                        }
                        scopes[fi].imports.insert(local, v);
                    }
                    None => {
                        let private = scopes[target.0 as usize].own.get(&n.name).is_some();
                        let (msg, tip) = if private {
                            (
                                format!("`{}` is private to `{}`.", n.name, u.path),
                                "Mark it `pub` in that file to export it.",
                            )
                        } else {
                            (
                                format!("`{}` has no `{}`.", u.path, n.name),
                                "Check the spelling; a file exports only what it marks `pub`.",
                            )
                        };
                        diags.push(FileDiagnostic {
                            file,
                            diagnostic: diagnostic(codes::USE_UNRESOLVED, msg, tip, n.span),
                        });
                    }
                }
            }
        }
    }
}

/// Whether a declaration is a type (record, enum, union or alias).
pub(crate) fn is_type_decl(d: &Decl) -> bool {
    matches!(
        d,
        Decl::Record { .. } | Decl::Enum { .. } | Decl::Union { .. } | Decl::Alias { .. }
    )
}
