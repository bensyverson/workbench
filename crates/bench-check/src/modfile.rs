//! `file` declarations (MODULES.md "Files"): which types a file decodes into, and what a path may
//! say. The files are read when a package is checked (`[settle.data-checked]`); `bench-eval` turns
//! what was read into the constants' values at build time.

use crate::checked::*;
use crate::codes;
use crate::sema::Sema;
use crate::source::Sources;
use crate::ty::*;
use wb_base::Span;

/// Checks one `file <constant>: <T> = "<path>"`. `type_span` is where the type is written.
pub(crate) fn check_file_decl(
    src: &Sources,
    sema: &mut Sema,
    d: DeclRef,
    head: Span,
    type_span: Span,
    ty: TyId,
    path: &str,
) {
    let file = d.file;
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
    // `[file.bytes]`: a `Bytes` file is the file's raw bytes, whatever its extension.
    if ty == BYTES && !glob {
        let full = crate::source::join_path(&src.files[d.file.0 as usize].path, path);
        let key = (src.files[d.file.0 as usize].pkg.clone(), full);
        if let Some(bytes) = src.data.get(&key) {
            sema.data_bytes.insert(d, bytes.clone());
        }
        return;
    }
    if glob {
        let ok = match sema.types.kind(ty).clone() {
            TyKind::Map(k, v, _) => k == STRING && (json || v == STRING),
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
        return;
    }
    if !glob {
        read_data(src, sema, d, head, ty, path);
    } else {
        read_glob(src, sema, d, head, ty, path);
    }
}

/// The files a glob matched, when the host could list them: a JSON glob's files each decode into the
/// map's value type (`[file.glob]`, `[file.missing]`).
fn read_glob(src: &Sources, sema: &mut Sema, d: DeclRef, head: Span, ty: TyId, path: &str) {
    let full = crate::source::join_path(&src.files[d.file.0 as usize].path, path);
    let pkg = src.files[d.file.0 as usize].pkg.clone();
    let Some(found) = src.globs.get(&(pkg.clone(), full.clone())) else {
        return;
    };
    let json = path.ends_with(".json");
    let TyKind::Map(_, v, max) = sema.types.kind(ty).clone() else {
        return;
    };
    let mut values = wb_base::OrderedMap::new();
    let mut served = true;
    for f in found {
        let Some(bytes) = src.data.get(&(pkg.clone(), f.clone())) else {
            served = false;
            continue;
        };
        let read = if json {
            decode_json(src, sema, v, bytes)
        } else {
            text_of(bytes)
        };
        match read {
            Ok(value) => {
                if let Some(stem) = crate::source::glob_stem(&full, f) {
                    values.insert(stem, value);
                }
            }
            Err(problem) => {
                sema.err(
                    d.file,
                    codes::FILE_DATA,
                    head,
                    format!("The file `{f}` {problem}"),
                    DATA_TIP,
                );
                return;
            }
        }
    }
    sema.data_globs.insert(d, found.clone());
    if let Some(m) = max
        && found.len() as u64 > m
    {
        let shown = sema.types.show(ty);
        sema.err(
            d.file,
            codes::FILE_DATA,
            head,
            format!(
                "`{path}` matches {} files, but {shown} holds at most {m} entries.",
                found.len()
            ),
            "Raise the `max`, or match fewer files.",
        );
    }
    if served {
        sema.data_glob_files.insert(d, values);
    }
}

/// A text file's text, as a value.
fn text_of(bytes: &[u8]) -> Result<wb_base::Value, String> {
    std::str::from_utf8(bytes)
        .map(|t| wb_base::Value::String(t.to_string()))
        .map_err(|_| "is not UTF-8 text.".to_string())
}

const DATA_TIP: &str = "A file's JSON is the declared type: every field present unless it is optional or has a default, and no field the type lacks.";

fn decode_json(src: &Sources, sema: &mut Sema, ty: TyId, bytes: &[u8]) -> Result<wb_base::Value, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "is not UTF-8 text.".to_string())?;
    let json = wb_base::json::parse(text).map_err(|e| format!("is not JSON: {} (at byte {}).", e.message, e.offset))?;
    match crate::moddata::decode_problem(src, sema, ty, &json) {
        Some(problem) => Err(format!("does not decode: {problem}.")),
        None => Ok(json),
    }
}

/// The data file the host held for this declaration, decoded against its type
/// (`[settle.data-checked]`, `[file.missing]`). A file the host does not hold is not read: what it
/// lists is then the build's to say.
fn read_data(src: &Sources, sema: &mut Sema, d: DeclRef, head: Span, ty: TyId, path: &str) {
    let full = crate::source::join_path(&src.files[d.file.0 as usize].path, path);
    let key = (src.files[d.file.0 as usize].pkg.clone(), full.clone());
    let Some(bytes) = src.data.get(&key) else { return };
    let read = if path.ends_with(".json") {
        decode_json(src, sema, ty, bytes)
    } else {
        text_of(bytes)
    };
    match read {
        Ok(json) => {
            sema.data_files.insert(d, json);
        }
        Err(what) => sema.err(
            d.file,
            codes::FILE_DATA,
            head,
            format!("The file `{full}` {what}"),
            DATA_TIP,
        ),
    }
}

/// What is wrong with a path, if anything (`[settle.file-paths]`).
pub(crate) fn path_problem(path: &str, glob: bool) -> Option<&'static str> {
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
        TyKind::Map(k, v, _) => {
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
