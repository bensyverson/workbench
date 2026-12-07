//! Names at the top of a file: its own declarations, what it imports, and the qualifiers its
//! `use`s give. The core is a prelude behind all of these (`[lines.core-prelude]`).

use crate::checked::{DeclRef, FileDiagnostic, FileId};
use crate::codes;
use crate::sema::diagnostic;
use crate::source::{SourceFile, qualifier_of};
use bench_syntax::ast::Decl;
use bench_syntax::ast::UiEntry;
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
    /// The kit's types behind everything else: a declaration or import of the same name shadows
    /// them (`[decide.kit-prelude]`).
    pub prelude: OrderedMap<String, DeclRef>,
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
        if found.is_empty()
            && let Some(d) = self.prelude.get(name)
        {
            return Lookup::One(*d);
        }
        match found.len() {
            0 => Lookup::None,
            1 => Lookup::One(found[0]),
            _ => Lookup::Clash,
        }
    }
}

/// The declaration `name` that `importer` may use from `target` (`[pkg.export]`). Inside one
/// package a `pub` or `export` declaration of the target file is visible; from outside a package,
/// the `export` declarations of every file the package lists are (`use "<package>"` stands for
/// all of them); between files that are in no package, `pub` is enough.
pub(crate) fn exported(
    files: &[SourceFile],
    scopes: &[FileScope],
    importer: FileId,
    target: FileId,
    name: &str,
) -> Option<DeclRef> {
    let tpkg = files[target.0 as usize].pkg.as_deref();
    let inside = tpkg.is_some() && tpkg == files[importer.0 as usize].pkg.as_deref();
    let find = |file: usize, need_export: bool| -> Option<DeclRef> {
        let d = *scopes[file].own.get(name)?;
        let head = files[file].parsed.file.decls[d.index as usize].head();
        (if need_export { head.export } else { head.public }).then_some(d)
    };
    match tpkg {
        Some(p) if !inside => (0..files.len())
            .filter(|&f| files[f].pkg.as_deref() == Some(p))
            .find_map(|f| find(f, true)),
        _ => find(target.0 as usize, false),
    }
}

/// Whether `name` is a declaration of the package `target` is in that is not exported, for a
/// tip that says so.
fn private_in(files: &[SourceFile], scopes: &[FileScope], target: FileId, name: &str) -> bool {
    let tpkg = files[target.0 as usize].pkg.as_deref();
    (0..files.len())
        .filter(|&f| f == target.0 as usize || (tpkg.is_some() && files[f].pkg.as_deref() == tpkg))
        .any(|f| scopes[f].own.contains_key(name))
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
            // A `language` block names its root builder; it declares no name of its own.
            if matches!(d, Decl::Language { .. }) {
                continue;
            }
            // A `ui` block declares no name of its own, but each Control is a name of the
            // package, as a top-level `let`'s is (`[ui.names]`).
            if let Decl::Ui { entries, .. } = d {
                for e in entries {
                    let UiEntry::Control { head, .. } = e else { continue };
                    if scope.own.contains_key(&head.name) {
                        diags.push(FileDiagnostic {
                            file,
                            diagnostic: diagnostic(
                                codes::DUPLICATE_DECL,
                                format!("`{}` is declared twice in this file: types, functions and constants share one namespace.", head.name),
                                "Rename one of them.",
                                head.span,
                            ),
                        });
                    } else {
                        scope.own.insert(head.name.clone(), r);
                    }
                }
                continue;
            }
            if file == core {
                // The core is overloaded: a name may have several declarations.
                if !scope.own.contains_key(&head.name) {
                    scope.own.insert(head.name.clone(), r);
                }
                continue;
            }
            if head.export && f.pkg.is_none() {
                let mut d = diagnostic(
                    codes::EXPORT_OUTSIDE_PACKAGE,
                    format!(
                        "`export` shares `{}` beyond its package, and this file is not part of one.",
                        head.name
                    ),
                    "Write `pub`: a `pub` declaration is shared with the other files of the Program.",
                    head.span,
                );
                d.edits = vec![wb_base::Edit {
                    range: wb_base::Span::new(head.span.start, head.span.start + "export".len()),
                    text: "pub".to_string(),
                }];
                diags.push(FileDiagnostic { file, diagnostic: d });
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
    // The kit's types are in the prelude of every file but the core's own.
    let kit: Vec<(String, DeclRef)> = files
        .get(core.0 as usize)
        .map(|f| {
            f.parsed
                .file
                .decls
                .iter()
                .enumerate()
                .filter(|(_, d)| is_type_decl(d) && d.head().public)
                .map(|(i, d)| {
                    (
                        d.head().name.clone(),
                        DeclRef {
                            file: core,
                            index: i as u32,
                        },
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    for (fi, scope) in out.iter_mut().enumerate() {
        if fi != core.0 as usize {
            for (n, d) in &kit {
                scope.prelude.insert(n.clone(), *d);
            }
        }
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
                match exported(files, scopes, file, target, &n.name) {
                    Some(d) => {
                        let local = n.alias.clone().unwrap_or_else(|| n.name.clone());
                        let mut v = scopes[fi].imports.get(&local).cloned().unwrap_or_default();
                        if !v.contains(&d) {
                            v.push(d);
                        }
                        scopes[fi].imports.insert(local, v);
                    }
                    None => {
                        let private = private_in(files, scopes, target, &n.name);
                        let in_package = files[target.0 as usize].pkg.is_some();
                        let same_package = in_package && files[fi].pkg == files[target.0 as usize].pkg;
                        let (msg, tip) = match (private, in_package) {
                            (true, true) if same_package => (
                                format!("`{}` is not shared by `{}`.", n.name, u.path),
                                "Mark it `pub` in that file to share it with the package's other files.",
                            ),
                            (true, true) => (
                                format!("`{}` is private to the package `{}`.", n.name, u.path),
                                "Mark it `export` in the package to share it beyond the package (`pub` shares it only within).",
                            ),
                            (true, false) => (
                                format!("`{}` is private to `{}`.", n.name, u.path),
                                "Mark it `pub` in that file to export it.",
                            ),
                            (false, true) if u.path == "view" && DRAFTED_VIEW_NAMES.contains(&n.name.as_str()) => (
                                format!("`{}` has no `{}`.", u.path, n.name),
                                "`Gives`, `Step`, `Edit` and `edit` are drafted in VIEWS.md (\"Actions (draft)\") and not built; delete the import.",
                            ),
                            (false, true) => (
                                format!("`{}` has no `{}`.", u.path, n.name),
                                "Check the spelling; a package shares only what it marks `export`.",
                            ),
                            (false, false) => (
                                format!("`{}` has no `{}`.", u.path, n.name),
                                "Check the spelling; a file exports only what it marks `pub`.",
                            ),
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

/// Names VIEWS.md drafts for the `view` package's actions and the package does not export yet.
const DRAFTED_VIEW_NAMES: [&str; 4] = ["Gives", "Step", "Edit", "edit"];

/// Whether a declaration is a type (record, enum, union or alias).
pub(crate) fn is_type_decl(d: &Decl) -> bool {
    matches!(
        d,
        Decl::Record { .. }
            | Decl::Enum { .. }
            | Decl::Union { .. }
            | Decl::Alias { .. }
            | Decl::Builder { .. }
            | Decl::Name { .. }
    )
}

/// Two files of one package that export one name are refused when the package is checked
/// (`[decide.package-exports]`).
pub(crate) fn check_package_exports(files: &[SourceFile], scopes: &[FileScope], diags: &mut Vec<FileDiagnostic>) {
    let mut seen: Vec<(String, String, FileId)> = Vec::new();
    for (fi, f) in files.iter().enumerate() {
        let Some(pkg) = &f.pkg else { continue };
        for d in &f.parsed.file.decls {
            let head = d.head();
            if !head.export || scopes[fi].own.get(&head.name).is_none() {
                continue;
            }
            if let Some((_, _, first)) = seen.iter().find(|(p, n, _)| p == pkg && *n == head.name) {
                let other = files[first.0 as usize].path.clone();
                diags.push(FileDiagnostic {
                    file: FileId(fi as u32),
                    diagnostic: diagnostic(
                        codes::DUPLICATE_DECL,
                        format!(
                            "`{}` is exported by `{other}` and by this file: a package exports each name once.",
                            head.name
                        ),
                        "Rename one, or make one `pub` so it stays inside the package.",
                        head.span,
                    ),
                });
            } else {
                seen.push((pkg.clone(), head.name.clone(), FileId(fi as u32)));
            }
        }
    }
}
