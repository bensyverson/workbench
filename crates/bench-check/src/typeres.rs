//! Syntax types to interned types, and aliases on demand.

use crate::checked::*;
use crate::codes;
use crate::scope::Lookup;
use crate::sema::{Sema, Slot, decl_of};
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;

/// The type parameters in scope: a generic function's, by name.
pub(crate) type TParams<'a> = &'a [(String, TyId)];

fn builtin(name: &str) -> Option<TyId> {
    Some(match name {
        "int" => INT,
        "u8" => U8,
        "u16" => U16,
        "i16" => I16,
        "u32" => U32,
        "f64" => F64,
        "f32" => F32,
        "bool" => BOOL,
        "String" => STRING,
        "Char" => CHAR,
        "Bytes" => BYTES,
        "vec2" => VEC2,
        "vec3" => VEC3,
        "vec4" => VEC4,
        "vec2f" => VEC2F,
        "vec3f" => VEC3F,
        "vec4f" => VEC4F,
        _ => return None,
    })
}

/// Resolves a type written in `file`. Problems become diagnostics and the type `Error`.
pub(crate) fn resolve_type(src: &Sources, sema: &mut Sema, file: FileId, tparams: TParams, t: TypeId) -> TyId {
    resolve_type_in(src, sema, file, tparams, t, false)
}

/// `unit_ok`: a `()` is allowed here (a function type's return).
fn resolve_type_in(src: &Sources, sema: &mut Sema, file: FileId, tparams: TParams, t: TypeId, unit_ok: bool) -> TyId {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let node = &ast[t];
    let span = node.span;
    match &node.kind {
        TypeKind::Named { name, qualifier } => {
            resolve_named(src, sema, file, tparams, name, qualifier.as_deref(), span)
        }
        TypeKind::Ranged { base, lo, hi } => {
            let b = resolve_type(src, sema, file, tparams, *base);
            crate::ranges::resolve_ranged(src, sema, file, b, *lo, *hi, span)
        }
        TypeKind::New(inner) => {
            sema.err(
                file,
                codes::NEW_PLACE,
                span,
                "`new` only starts the type of a builder field, a case's field or a parameter.".to_string(),
                "Remove `new`, or move the declaration into a builder field.",
            );
            resolve_type(src, sema, file, tparams, *inner);
            ERROR
        }
        TypeKind::Generic { name, .. } => {
            sema.err(
                file,
                codes::MODULE_SYNTAX_PENDING,
                span,
                format!("`{name}<...>` (a name kind carrying a type, or `Param`) is not checked yet."),
                "Typed names and params are a stage 2 section that is not built.",
            );
            ERROR
        }
        TypeKind::Optional(inner) => {
            let i = resolve_type(src, sema, file, tparams, *inner);
            if i == ERROR {
                return ERROR;
            }
            if matches!(sema.types.kind(i), TyKind::Func { .. }) {
                return func_stored(sema, file, span);
            }
            match sema.types.optional(i) {
                Some(o) => o,
                None => {
                    sema.err(
                        file,
                        codes::NESTED_OPTIONAL,
                        span,
                        format!("`{}?` would be an optional of an optional.", sema.types.show(i)),
                        "An optional never nests; use one `?`, or a record with an optional field.",
                    );
                    ERROR
                }
            }
        }
        TypeKind::List { elem, max, .. } => {
            let e = resolve_type(src, sema, file, tparams, *elem);
            let m = match max {
                None => None,
                Some(m) => match const_int(src, file, *m, 0) {
                    Some(n) => Some(n),
                    None => {
                        let sp = ast[*m].span;
                        sema.err(
                            file,
                            codes::CAPACITY,
                            sp,
                            "A list's `max` is a literal or a constant whole number.".to_string(),
                            "Write a number, or a constant: `let CAP: int = 8`.",
                        );
                        None
                    }
                },
            };
            if e == ERROR {
                return ERROR;
            }
            if matches!(sema.types.kind(e), TyKind::Func { .. }) {
                return func_stored(sema, file, span);
            }
            sema.types.intern(TyKind::List { elem: e, max: m })
        }
        TypeKind::Map { key, value, .. } => {
            let k = resolve_type(src, sema, file, tparams, *key);
            let v = resolve_type(src, sema, file, tparams, *value);
            if k == ERROR || v == ERROR {
                return ERROR;
            }
            if matches!(sema.types.kind(k), TyKind::Func { .. }) || matches!(sema.types.kind(v), TyKind::Func { .. }) {
                return func_stored(sema, file, span);
            }
            sema.types.map(k, v)
        }
        TypeKind::Set(inner) => {
            let i = resolve_type(src, sema, file, tparams, *inner);
            if i == ERROR {
                return ERROR;
            }
            if matches!(sema.types.kind(i), TyKind::Func { .. }) {
                return func_stored(sema, file, span);
            }
            sema.types.set(i)
        }
        TypeKind::Tuple(items) => {
            if items.is_empty() {
                if unit_ok {
                    return UNIT;
                }
                sema.err(
                    file,
                    codes::UNKNOWN_TYPE,
                    span,
                    "`()` is only the return type of a function type.".to_string(),
                    "Write `(<T>) -> ()` for a function that returns nothing.",
                );
                return ERROR;
            }
            let ts: Vec<TyId> = items
                .iter()
                .map(|i| resolve_type(src, sema, file, tparams, *i))
                .collect();
            if ts.contains(&ERROR) {
                return ERROR;
            }
            if ts.iter().any(|t| matches!(sema.types.kind(*t), TyKind::Func { .. })) {
                return func_stored(sema, file, span);
            }
            sema.types.tuple(ts)
        }
        TypeKind::Func {
            params,
            ret,
            fails,
            fail_type,
        } => {
            let ps: Vec<TyId> = params
                .iter()
                .map(|p| resolve_type(src, sema, file, tparams, *p))
                .collect();
            let r = match ret {
                Some(r) => resolve_type_in(src, sema, file, tparams, *r, true),
                None => UNIT,
            };
            let f = match (fails, fail_type) {
                (false, _) => Fails::No,
                (true, None) => Fails::Message,
                (true, Some(ft)) => {
                    let e = resolve_type(src, sema, file, tparams, *ft);
                    Fails::Of(e)
                }
            };
            if ps.contains(&ERROR) || r == ERROR || f == Fails::Of(ERROR) {
                return ERROR;
            }
            if matches!(sema.types.kind(r), TyKind::Func { .. }) {
                return func_stored(sema, file, span);
            }
            sema.types.func(ps, r, f)
        }
    }
}

/// A function can be passed and kept in a local `let`, but not stored in a record, list, map,
/// set, tuple or optional, or returned (`[fn.lambda]`).
pub(crate) fn func_stored(sema: &mut Sema, file: FileId, span: wb_base::Span) -> TyId {
    sema.err(
        file,
        codes::FN_VALUE,
        span,
        "A function cannot be stored in a record, list, map, set or optional, or returned.".to_string(),
        "Keep an id or an enum case instead, and write a function that does the matching.",
    );
    ERROR
}

fn resolve_named(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    tparams: TParams,
    name: &str,
    qualifier: Option<&str>,
    span: wb_base::Span,
) -> TyId {
    if let Some(q) = qualifier {
        let scope = &src.scopes[file.0 as usize];
        let core_files = [sema.core_file];
        let files: Option<&[FileId]> = if q == "core" {
            Some(&core_files)
        } else {
            scope.qualifiers.get(q).map(Vec::as_slice)
        };
        let Some(files) = files else {
            sema.err(
                file,
                codes::UNKNOWN_TYPE,
                span,
                format!("`{q}` is not a file or package this file uses."),
                "Add `use \"<package>\"` first.",
            );
            return ERROR;
        };
        if files.len() > 1 {
            sema.err(
                file,
                codes::CLASH,
                span,
                format!("`{q}` names more than one imported file."),
                "Rename one with `as`.",
            );
            return ERROR;
        }
        return match crate::scope::exported(&src.files, &src.scopes, file, files[0], name) {
            Some(d) => decl_type(src, sema, d, file, name, span),
            None => {
                sema.err(
                    file,
                    codes::UNKNOWN_TYPE,
                    span,
                    format!("`{q}` has no exported type `{name}`."),
                    "Check the name, and that it is `export`ed (`pub` shares only within a package).",
                );
                ERROR
            }
        };
    }
    if let Some(t) = builtin(name) {
        return t;
    }
    if let Some((_, t)) = tparams.iter().rev().find(|(n, _)| n == name) {
        return *t;
    }
    match src.scopes[file.0 as usize].lookup(name) {
        Lookup::One(d) => decl_type(src, sema, d, file, name, span),
        Lookup::Clash => {
            sema.err(
                file,
                codes::CLASH,
                span,
                format!("`{name}` comes from more than one source."),
                "Write `<package>.<name>`, or rename one with `as`.",
            );
            ERROR
        }
        Lookup::None => {
            sema.err(
                file,
                codes::UNKNOWN_TYPE,
                span,
                format!("There is no type `{name}`."),
                "Declare it with `record`, `enum`, `union` or `type`, or import it.",
            );
            ERROR
        }
    }
}

/// The type a declaration names, when it is a type.
pub(crate) fn decl_type(
    src: &Sources,
    sema: &mut Sema,
    d: DeclRef,
    use_file: FileId,
    name: &str,
    span: wb_base::Span,
) -> TyId {
    let decl = decl_of(src, d);
    match decl {
        Decl::Record { head, .. } => {
            sema.types.name_nominal(d, &head.name);
            sema.types.intern(TyKind::Record(d))
        }
        Decl::Enum { head, .. } => {
            sema.types.name_nominal(d, &head.name);
            sema.types.intern(TyKind::Enum(d))
        }
        Decl::Union { head, .. } => {
            sema.types.name_nominal(d, &head.name);
            sema.types.intern(TyKind::Union(d))
        }
        Decl::Alias { .. } => resolve_alias(src, sema, d),
        Decl::Builder { head, .. } => {
            sema.types.name_nominal(d, &head.name);
            sema.types.intern(TyKind::Record(d))
        }
        Decl::Name { head, .. } => {
            sema.types.name_nominal(d, &head.name);
            sema.types.intern(TyKind::NameKind(d))
        }
        _ => {
            sema.err(
                use_file,
                codes::UNKNOWN_TYPE,
                span,
                format!("`{name}` is not a type."),
                "A type is declared with `record`, `enum`, `union` or `type`.",
            );
            ERROR
        }
    }
}

/// The type an alias stands for; an alias that contains itself is refused.
pub(crate) fn resolve_alias(src: &Sources, sema: &mut Sema, d: DeclRef) -> TyId {
    match sema.slot(d) {
        Some(Slot::Done(DeclInfo::Alias { ty })) => return *ty,
        Some(Slot::Done(_)) | None => return ERROR,
        Some(Slot::InProgress) => {
            let head = decl_of(src, d).head();
            sema.err(
                d.file,
                codes::TYPE_CYCLE,
                head.span,
                format!("The alias `{}` contains itself.", head.name),
                "An alias names the same type, so it cannot be built from itself; use a `record` or `union`.",
            );
            return ERROR;
        }
        Some(Slot::Pending) => {}
    }
    let Decl::Alias { alias_of, .. } = decl_of(src, d) else {
        return ERROR;
    };
    if sema.alias_depth >= 150 {
        let head = decl_of(src, d).head();
        sema.err(
            d.file,
            codes::TOO_DEEP,
            head.span,
            format!(
                "The alias `{}` is part of a chain of aliases more than 150 deep.",
                head.name
            ),
            "Name the type once.",
        );
        sema.set_slot(d, Slot::Done(DeclInfo::Alias { ty: ERROR }));
        return ERROR;
    }
    sema.set_slot(d, Slot::InProgress);
    sema.alias_depth += 1;
    let ty = resolve_type(src, sema, d.file, &[], *alias_of);
    sema.alias_depth -= 1;
    sema.set_slot(d, Slot::Done(DeclInfo::Alias { ty }));
    ty
}

/// A whole number written as a literal or as a constant whose value is one (`[<T> max <n>]`).
pub(crate) fn const_int(src: &Sources, file: FileId, e: ExprId, depth: u32) -> Option<u64> {
    if depth > 8 {
        return None;
    }
    let ast = &src.files[file.0 as usize].parsed.ast;
    match &ast[e].kind {
        ExprKind::Int { value, .. } if *value >= 0.0 && value.fract() == 0.0 && *value < 9.0e15 => Some(*value as u64),
        ExprKind::Paren(inner) => const_int(src, file, *inner, depth + 1),
        ExprKind::Ident(name) => {
            let Lookup::One(d) = src.scopes[file.0 as usize].lookup(name) else {
                return None;
            };
            match decl_of(src, d) {
                Decl::Const { value, .. } => const_int(src, d.file, *value, depth + 1),
                _ => None,
            }
        }
        _ => None,
    }
}
