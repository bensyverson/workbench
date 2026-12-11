//! `name` declarations (MODULES.md "Names that carry a type", "Names a data file declares"): the
//! listed types of a typed kind and the data source of a data kind. The rules that need a
//! Program's chain (where a name is declared and read) belong to the builder checks.

use crate::checked::*;
use crate::codes;
use crate::scope::Lookup;
use crate::sema::{Sema, decl_of};
use crate::source::Sources;
use crate::ty::*;
use crate::typeres::resolve_type;
use bench_syntax::ast::*;

pub(crate) fn check_name_decl(src: &Sources, sema: &mut Sema, d: DeclRef, head: &Head, kind: &NameDecl) {
    let file = d.file;
    let ast = &src.files[file.0 as usize].parsed.ast;
    let mut seen: Vec<TyId> = Vec::new();
    for &t in &kind.listed {
        let ty = resolve_type(src, sema, file, &[], t);
        if ty == ERROR {
            continue;
        }
        let span = ast[t].span;
        if !listable(sema, ty) {
            let shown = sema.types.show(ty);
            // `i64` and `u64` name a base the engines refuse in a typed kind's value:
            // `<Name>.Value` has cases for `int`, `f64`, `String`, `bool` and `Char` only
            // (bench-ir's `check_name_forms`), and a `u64` past `2^63` orders as signed on the tree.
            let (msg, tip) = if wide(sema, ty) {
                (
                    format!("`{}` cannot be the type of a `{}`'s names.", shown, head.name),
                    "`<Name>.Value` gives cases to `int`, `f64`, `String`, `bool` and `Char` only: use `int` or `f64`.",
                )
            } else {
                (
                    format!("`{}` cannot be the type of a `{}`'s names.", shown, head.name),
                    "A kind lists number types, `String`, `Char`, `bool` and enums: the types a value can print, order and key a map with.",
                )
            };
            sema.err(file, codes::NAME_KIND, span, msg, tip);
        } else if seen.contains(&ty) {
            let shown = sema.types.show(ty);
            sema.err(
                file,
                codes::NAME_KIND,
                span,
                format!("`{shown}` is listed twice."),
                "List each type once.",
            );
        } else {
            seen.push(ty);
        }
    }
    if let Some(from) = &kind.from {
        check_data_source(src, sema, d, head, from);
    }
}

/// A number type, `String`, `Char`, `bool` or an enum (`[settle.typed-list]`); not `i64` or `u64`,
/// which no engine's `<Name>.Value` holds.
fn listable(sema: &Sema, ty: TyId) -> bool {
    !wide(sema, ty)
        && matches!(
            sema.types.kind(ty),
            TyKind::Int(_) | TyKind::Float(_) | TyKind::String | TyKind::Char | TyKind::Bool | TyKind::Enum(_)
        )
}

/// Whether `ty` is `i64` or `u64`, the two bases a typed kind refuses (leaf `N8DEz9`).
fn wide(sema: &Sema, ty: TyId) -> bool {
    matches!(sema.types.kind(ty), TyKind::Int(IntTy::I64) | TyKind::Int(IntTy::U64))
}

/// `name <Name> from <file>[.<path>]`: a `file` constant, and a path through its records and
/// lists to strings (`[dataname.kind]`, `[settle.data-entry]`); a glob has no path.
fn check_data_source(src: &Sources, sema: &mut Sema, d: DeclRef, head: &Head, from: &DataSource) {
    let file = d.file;
    let bad = |sema: &mut Sema, msg: String, tip: &str| {
        sema.err(file, codes::NAME_KIND, from.span, msg, tip);
    };
    let Lookup::One(c) = src.scopes[file.0 as usize].lookup(&from.constant) else {
        sema.err(
            file,
            codes::UNKNOWN_NAME,
            from.span,
            format!("`{}` is not a file constant this file knows.", from.constant),
            "Declare it: `file CATALOG: [Item] = \"catalog.json\"`.",
        );
        return;
    };
    let Decl::File { path, .. } = decl_of(src, c) else {
        bad(
            sema,
            format!("`{}` is not a `file` constant.", from.constant),
            "A data name kind reads its names from a file: `name <Name> from <file>.<path>`.",
        );
        return;
    };
    crate::decls::resolve_decl(src, sema, c);
    let Some(DeclInfo::Const { ty }) = sema.info(c).cloned() else {
        return;
    };
    sema.data_sources.insert(d, c);
    if path.contains('*') {
        // A glob's names are file names; `.entry` is that file's value.
        if let TyKind::Map(_, v, _) = sema.types.kind(ty).clone() {
            sema.data_entry.insert(d, v);
        }
        if let Some(found) = sema.data_globs.get(&c).cloned() {
            let full = crate::source::join_path(&src.files[c.file.0 as usize].path, path);
            let strings: Vec<(String, String)> = found
                .iter()
                .filter_map(|f| crate::source::glob_stem(&full, f).map(|s| (s, f.clone())))
                .collect();
            settle_names(sema, d, head, from, &full, strings);
        }
        if !from.path.is_empty() {
            bad(
                sema,
                format!(
                    "`{}` is a glob: its names are the file names, so no path follows.",
                    from.constant
                ),
                "Write `name <Name> from <glob>`.",
            );
        }
        return;
    }
    let mut cur = ty;
    // The value holding the name: the record whose field the path ends at, or the string itself.
    let mut holder = ty;
    for step in &from.path {
        holder = cur;
        cur = match (step, sema.types.kind(cur).clone()) {
            (PathStep::Each, TyKind::List { elem, .. }) => elem,
            (PathStep::Field(f), TyKind::Record(r)) => {
                crate::decls::resolve_decl(src, sema, r);
                match sema.info(r).and_then(|i| match i {
                    DeclInfo::Record { fields } => fields.iter().find(|x| &x.name == f).map(|x| x.ty),
                    _ => None,
                }) {
                    Some(t) => sema.types.decay(t),
                    None => {
                        bad(
                            sema,
                            format!("`{}` has no field `{f}` to read names from.", sema.types.show(cur)),
                            "A path goes down through record fields and into lists with `[]`.",
                        );
                        return;
                    }
                }
            }
            (PathStep::Field(_), TyKind::Map(..)) | (PathStep::Each, TyKind::Map(..)) => {
                bad(
                    sema,
                    "A name path goes through records and lists, not maps.".to_string(),
                    "Read the names from a list of records instead.",
                );
                return;
            }
            _ => {
                bad(
                    sema,
                    format!("This path does not fit `{}`.", sema.types.show(cur)),
                    "A path goes down through record fields and into lists with `[]`.",
                );
                return;
            }
        };
    }
    if cur == STRING {
        let entry = if matches!(from.path.last(), Some(PathStep::Field(_))) {
            holder
        } else {
            cur
        };
        sema.data_entry.insert(d, entry);
    }
    if cur != STRING {
        let shown = sema.types.show(cur);
        bad(
            sema,
            format!("`{}` reads names from `{shown}`, and names are strings.", head.name),
            "End the path at a `String` field, or at `[]` over a list of strings.",
        );
        return;
    }
    read_names(src, sema, d, c, head, from, path);
}

/// The names the file lists, when the host held it (`[settle.data-checked]`): each must be an
/// identifier and not a reserved word, and none may repeat (`[settle.data-strings]`).
fn read_names(src: &Sources, sema: &mut Sema, d: DeclRef, c: DeclRef, head: &Head, from: &DataSource, path: &str) {
    let Some(json) = sema.data_files.get(&c).cloned() else {
        return;
    };
    let full = crate::source::join_path(&src.files[c.file.0 as usize].path, path);
    let strings = crate::moddata::reached(&json, &from.path);
    settle_names(sema, d, head, from, &full, strings);
}

/// Checks the strings a kind reads, each with where it was found, and keeps the good ones as its names.
fn settle_names(
    sema: &mut Sema,
    d: DeclRef,
    head: &Head,
    from: &DataSource,
    full: &str,
    strings: Vec<(String, String)>,
) {
    let mut names: Vec<String> = Vec::new();
    for (s, at) in strings {
        let problem = if names.contains(&s) {
            Some("appears twice")
        } else {
            crate::moddata::name_problem(&s)
        };
        match problem {
            Some(why) => sema.err(
                d.file,
                codes::DATA_NAME,
                from.span,
                format!("`{}` reads \"{s}\" from `{full}` at {at}, which {why}.", head.name),
                "Every string a `name ... from` path reaches is an identifier, not a reserved word, listed once.",
            ),
            None => names.push(s),
        }
    }
    sema.data_names.insert(d, names);
}
