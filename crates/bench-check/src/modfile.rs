//! `file` declarations (MODULES.md "Files"): which types a file decodes into, and what a path may
//! say. The files themselves are read at build time (`bench-eval`) and when a package is checked
//! (`[settle.data-checked]`, not built yet).

use crate::checked::*;
use crate::codes;
use crate::sema::Sema;
use crate::ty::*;
use wb_base::Span;

/// Checks one `file <constant>: <T> = "<path>"`. `type_span` is where the type is written.
pub(crate) fn check_file_decl(sema: &mut Sema, file: FileId, head: Span, type_span: Span, ty: TyId, path: &str) {
    let glob = path.contains('*');
    let json = path.ends_with(".json");
    if let Some(why) = path_problem(path, glob) {
        sema.err(
            file,
            codes::FILE_PATH,
            head,
            format!("The path \"{path}\" {why}."),
            "A file path is relative to the declaring file's folder and stays inside the package; a glob is `<dir>/*.<ext>`.",
        );
    }
    if ty == ERROR {
        return;
    }
    if glob {
        let ok = match sema.types.kind(ty).clone() {
            TyKind::Map(k, v) => k == STRING && (json || v == STRING),
            _ => false,
        };
        if !ok {
            let shown = sema.types.show(ty);
            sema.err(
                file,
                codes::FILE_TYPE,
                type_span,
                format!("A glob gives every matching file keyed by its name, but this is `{shown}`."),
                "Write `[String: <T>]`, with `String` as `<T>` for text files.",
            );
            return;
        }
    } else if !json && ty != STRING {
        let shown = sema.types.show(ty);
        sema.err(
            file,
            codes::FILE_TYPE,
            type_span,
            format!("A text file is a `String`, but this is `{shown}`."),
            "Name a `.json` file to decode into a type, or make the type `String`.",
        );
        return;
    }
    if json && let Some(what) = undecodable(sema, ty, 0) {
        sema.err(
            file,
            codes::FILE_TYPE,
            type_span,
            format!("A file cannot decode into {what}."),
            "A file's type is built from records, lists, `[String: <T>]` maps, optionals, `String`, `bool`, numbers and enums.",
        );
    }
}

/// What is wrong with a path, if anything (`[settle.file-paths]`).
fn path_problem(path: &str, glob: bool) -> Option<&'static str> {
    if path.is_empty() || path.starts_with('/') {
        return Some("is not a path inside the package");
    }
    let mut depth = 0i32;
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                depth -= 1;
                if depth < 0 {
                    return Some("leaves the package");
                }
            }
            _ => depth += 1,
        }
    }
    if glob {
        let stars = path.matches('*').count();
        let last = path.rsplit('/').next().unwrap_or("");
        let shaped = stars == 1 && last.starts_with("*.") && last.len() > 2 && !last[2..].contains('*');
        if !shaped {
            return Some("is not a glob of the form `<dir>/*.<ext>`");
        }
    }
    None
}

/// The first part of `ty` a file cannot decode into, named for the message.
fn undecodable(sema: &Sema, ty: TyId, depth: u32) -> Option<String> {
    if depth > 8 {
        return None;
    }
    let t = &sema.types;
    match t.kind(ty).clone() {
        TyKind::Union(_) => Some(format!("the union `{}`", t.show(ty))),
        TyKind::Tuple(_) => Some("a tuple".to_string()),
        TyKind::Vec(_) | TyKind::VecF(_) => Some("a vector".to_string()),
        TyKind::Set(_) => Some("a set".to_string()),
        TyKind::Bytes => Some("`Bytes`".to_string()),
        TyKind::Func { .. } => Some("a function".to_string()),
        TyKind::Optional(i) | TyKind::List { elem: i, .. } => undecodable(sema, i, depth + 1),
        TyKind::Map(k, v) => {
            if k != STRING {
                Some(format!(
                    "a map keyed by `{}` (a file's maps are keyed by `String`)",
                    t.show(k)
                ))
            } else {
                undecodable(sema, v, depth + 1)
            }
        }
        TyKind::Record(d) => match sema.info(d) {
            Some(DeclInfo::Record { fields }) => fields.iter().find_map(|f| undecodable(sema, f.ty, depth + 1)),
            _ => None,
        },
        _ => None,
    }
}
