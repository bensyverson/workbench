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
        "i64" => I64,
        "u64" => U64,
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

/// The edit that imports `name` from `target` into `file`: into the braces of a `use` of it, else a
/// new `use` line after the first one that reaches it.
pub(crate) fn import_edits(src: &Sources, file: FileId, target: FileId, name: &str) -> Vec<wb_base::Edit> {
    let f = &src.files[file.0 as usize];
    let Some((u, _)) = f
        .parsed
        .file
        .uses
        .iter()
        .zip(&f.uses)
        .find(|(_, t)| **t == Some(target))
    else {
        return Vec::new();
    };
    let insert = |at: usize, text: String| {
        vec![wb_base::Edit {
            range: wb_base::Span::new(at, at),
            text,
        }]
    };
    match u.names.as_deref().and_then(<[_]>::last) {
        Some(last) => insert(last.span.end, format!(", {name}")),
        None if u.names.is_none() => insert(u.span.end, format!("\nuse {} {{ {name} }}", import_name(u))),
        None => Vec::new(),
    }
}

/// How a `use` names what it imports: a package bare, a file by its quoted path (`[lines.imports]`).
fn import_name(u: &bench_syntax::ast::Use) -> String {
    if u.is_file {
        format!("\"{}\"", u.path)
    } else {
        u.path.clone()
    }
}

const BUILTIN_NAMES: [&str; 17] = [
    "int", "u8", "u16", "i16", "u32", "f64", "f32", "bool", "String", "Char", "Bytes", "vec2", "vec3", "vec4", "vec2f",
    "vec3f", "vec4f",
];

/// A tip and fix for a type name nothing declares: the built-in spelled with other capitals, else a
/// type a file this one uses exports without this file importing it.
fn unknown_type_help(
    src: &Sources,
    file: FileId,
    name: &str,
    span: wb_base::Span,
) -> Option<(String, Vec<wb_base::Edit>)> {
    if let Some(best) = BUILTIN_NAMES.iter().find(|b| b.eq_ignore_ascii_case(name)) {
        return Some((
            format!("The built-in type is spelled `{best}`."),
            vec![wb_base::Edit {
                range: span,
                text: (*best).to_string(),
            }],
        ));
    }
    let scope = &src.scopes[file.0 as usize];
    for (q, files) in scope.qualifiers.iter().map(|(q, f)| (q.as_str(), f)) {
        for &f in files {
            let Some(d) = crate::scope::exported(&src.files, &src.scopes, file, f, name) else {
                continue;
            };
            if !crate::scope::is_type_decl(decl_of(src, d)) {
                continue;
            }
            let edits = import_edits(src, file, f, name);
            let uses = &src.files[file.0 as usize];
            let used: Vec<_> = uses
                .parsed
                .file
                .uses
                .iter()
                .zip(&uses.uses)
                .filter(|(_, t)| **t == Some(f))
                .map(|(u, _)| u)
                .collect();
            let braced = used.iter().find(|u| u.names.is_some());
            let tip = match (braced, used.first()) {
                (Some(u), _) => format!(
                    "`{name}` is exported by `{q}`: add it to `use {} {{ ... }}`, or write `{q}.{name}`.",
                    import_name(u)
                ),
                (None, Some(u)) => format!(
                    "`{name}` is exported by `{q}`: write `{q}.{name}`, or import it with `use {} {{ {name} }}`.",
                    import_name(u)
                ),
                (None, None) => format!("`{name}` is exported by `{q}`: write `{q}.{name}`."),
            };
            return Some((tip, edits));
        }
    }
    None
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
        TypeKind::Named { name, qualifier } => resolve_named(src, sema, file, tparams, t, name, qualifier.as_deref()),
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
        TypeKind::Tagged {
            base,
            frame,
            qualifier,
            frame_span,
            per_second,
        } => crate::frames::resolve_tagged(
            src,
            sema,
            file,
            tparams,
            t,
            *base,
            frame,
            qualifier.as_deref(),
            *frame_span,
            *per_second,
        ),
        TypeKind::Generic { name, qualifier, args } => {
            resolve_generic(src, sema, file, tparams, name, qualifier.as_deref(), args, span)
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
            let m = resolve_max(src, sema, file, *max, "list");
            if e == ERROR {
                return ERROR;
            }
            if matches!(sema.types.kind(e), TyKind::Func { .. }) {
                return func_stored(sema, file, span);
            }
            sema.types.intern(TyKind::List { elem: e, max: m })
        }
        TypeKind::Map { key, value, max, .. } => {
            let (k, v) = resolve_map_parts(src, sema, file, tparams, *key, *value);
            let m = resolve_max(src, sema, file, *max, "map");
            if k == ERROR || v == ERROR {
                return ERROR;
            }
            // A map of lambdas keyed by a name is a builder's (`[Name: (<P>) -> <R>]`); any other
            // map holds no function.
            let by_name = matches!(sema.types.kind(k), TyKind::NameKind(_) | TyKind::TypedName(..));
            if matches!(sema.types.kind(k), TyKind::Func { .. })
                || (!by_name && matches!(sema.types.kind(v), TyKind::Func { .. }))
            {
                return func_stored(sema, file, span);
            }
            sema.types.map_max(k, v, m)
        }
        TypeKind::Path(_) => {
            sema.err(
                file,
                codes::PORT,
                span,
                "A path stands only after `out <port> =` in the state.".to_string(),
                "Write `out <port> = <field>.<field>` in the record `init` makes (`[port.out-path]`).",
            );
            ERROR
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
            gpu,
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
            sema.types.func_gpu(ps, r, f, *gpu)
        }
    }
}

/// Whether a value of `t` holds a function: a function type, or a list, set, tuple, optional,
/// name-keyed map or union case that does (`[decide.function-holders]`). A builder is no
/// holder; it is the one record that may hold functions.
pub(crate) fn holds_function(src: &Sources, sema: &mut Sema, t: TyId) -> bool {
    holds_in(src, sema, t, &mut Vec::new(), false)
}

/// [`holds_function`] where the view package's `Node` counts as a holder too: a port, an output and `==` refuse it
/// (`[gpu.surface-value]`), because a Node that holds a surface holds a function, and a function never equals itself.
pub(crate) fn holds_function_strict(src: &Sources, sema: &mut Sema, t: TyId) -> bool {
    holds_in(src, sema, t, &mut Vec::new(), true)
}

fn holds_in(src: &Sources, sema: &mut Sema, t: TyId, seen: &mut Vec<DeclRef>, node_holds: bool) -> bool {
    match sema.types.kind(t).clone() {
        TyKind::Func { .. } => true,
        TyKind::Optional(i) | TyKind::Set(i) => holds_in(src, sema, i, seen, node_holds),
        TyKind::List { elem, .. } => holds_in(src, sema, elem, seen, node_holds),
        TyKind::Map(_, v, _) => holds_in(src, sema, v, seen, node_holds),
        TyKind::Tuple(items) => items.into_iter().any(|i| holds_in(src, sema, i, seen, node_holds)),
        TyKind::Union(u) => {
            // The view package's `Node` is the one union that may hold a function (its `surface` case's `gpu`
            // function), so a view may build, return and pass it as it does any node.
            if seen.contains(&u) || (!node_holds && crate::modui::kit_decl(src, "Node") == Some(u)) {
                return false;
            }
            seen.push(u);
            crate::decls::resolve_decl(src, sema, u);
            let Some(DeclInfo::Union { cases }) = sema.info(u).cloned() else {
                return false;
            };
            cases
                .iter()
                .any(|c| c.fields.iter().any(|f| holds_in(src, sema, f.ty, seen, node_holds)))
        }
        _ => false,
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

/// Records that the type name `node` of `file` stands for the alias `d`, when it is one (`CheckedFile::alias`).
fn note_alias(src: &Sources, sema: &mut Sema, file: FileId, node: TypeId, d: DeclRef) {
    if matches!(decl_of(src, d), Decl::Alias { .. }) {
        let aliases = &mut sema.files[file.0 as usize].aliases;
        if !aliases.iter().any(|(n, _)| *n == node) {
            aliases.push((node, d));
        }
    }
}

fn resolve_named(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    tparams: TParams,
    node: TypeId,
    name: &str,
    qualifier: Option<&str>,
) -> TyId {
    let span = src.files[file.0 as usize].parsed.ast[node].span;
    if let Some(q) = qualifier
        && name == "Value"
        && !src.scopes[file.0 as usize].qualifiers.contains_key(q)
        && let Lookup::One(d) = src.scopes[file.0 as usize].lookup(q)
        && matches!(decl_of(src, d), Decl::Name { .. })
    {
        if !matches!(decl_of(src, d), Decl::Name { kind, .. } if kind.binder.is_some()) {
            sema.err(
                file,
                codes::NAME_KIND,
                span,
                format!("`{q}` carries no type, so it has no `{q}.Value`."),
                "A kind lists types when it is declared: `name <Name><T in f64, String>`.",
            );
            return ERROR;
        }
        sema.types.name_nominal(d, &decl_of(src, d).head().name);
        return sema.types.intern(TyKind::NameValue(d));
    }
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
                "Add `use <package>` first.",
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
            Some(d) => {
                note_alias(src, sema, file, node, d);
                decl_type(src, sema, d, file, name, span)
            }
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
        Lookup::One(d) if sema.is_core(d) && matches!(name, "ParamF64" | "ParamInt") => {
            sema.err(
                file,
                codes::KIT_OPAQUE,
                span,
                format!("`{name}` is not a type to write: a param's type is `Param<T>`."),
                "Write `Param<f64>` or `Param<int>`.",
            );
            ERROR
        }
        Lookup::One(d) => {
            note_alias(src, sema, file, node, d);
            decl_type(src, sema, d, file, name, span)
        }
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
        Lookup::None if name == "Pane" && src.files[file.0 as usize].pkg.as_deref() == Some("view") => {
            handle_type(sema, name).unwrap_or(ERROR)
        }
        Lookup::None if handles_visible(src, file) && handle_type(sema, name).is_some() => {
            handle_type(sema, name).unwrap_or(ERROR)
        }
        Lookup::None => {
            let message = format!("There is no type `{name}`.");
            if matches!(name, "point1" | "point2" | "point3") {
                sema.err(
                    file,
                    codes::UNKNOWN_TYPE,
                    span,
                    message,
                    "A point is written only with its frame: `point2 @ <F>` (`[frame.tag]`).",
                );
            } else if let Some((tip, edits)) = unknown_type_help(src, file, name, span) {
                if edits.is_empty() {
                    sema.err(file, codes::UNKNOWN_TYPE, span, message, &tip);
                } else {
                    sema.err_edits(
                        file,
                        codes::UNKNOWN_TYPE,
                        span,
                        message,
                        &tip,
                        edits,
                        wb_base::Applicability::Suggested,
                    );
                }
            } else {
                sema.err(
                    file,
                    codes::UNKNOWN_TYPE,
                    span,
                    message,
                    "Declare it with `record`, `enum`, `union` or `type`, or import it.",
                );
            }
            ERROR
        }
    }
}

/// Whether `file` may write the kit's handle types: a workbench file, or the `workbench` package.
fn handles_visible(src: &Sources, file: FileId) -> bool {
    crate::handles::uses_workbench(src, file) || src.files[file.0 as usize].pkg.as_deref() == Some("workbench")
}

/// The kit's handle types (`[wb.handles]`), written by name where no declaration of yours takes it.
pub(crate) fn handle_type(sema: &mut Sema, name: &str) -> Option<TyId> {
    let h = match name {
        "Part" => Handle::Part,
        "In" => Handle::In,
        "Out" => Handle::Out,
        "Frame" => Handle::Frame,
        "PartView" => Handle::PartView,
        "Pane" => Handle::Pane,
        "PageOut" => Handle::PageOut,
        "Value" => Handle::Value,
        "Field" => Handle::Field(None),
        _ => return None,
    };
    Some(sema.types.intern(TyKind::Handle(h)))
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
        Decl::Record { type_params, .. } if !type_params.is_empty() => {
            sema.err(
                use_file,
                codes::UNKNOWN_TYPE,
                span,
                format!(
                    "`{name}` takes the type it holds: `{name}<{}>`.",
                    type_params.join(", ")
                ),
                &format!("Write `{name}<f64>`, or the type its value is."),
            );
            ERROR
        }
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

/// The core's record behind `Param<f64>` or `Param<int>` (`[param.type]`).
pub(crate) fn param_record(src: &Sources, sema: &mut Sema, int: bool) -> TyId {
    let name = if int { "ParamInt" } else { "ParamF64" };
    let Lookup::One(d) = src.scopes[sema.core_file.0 as usize].lookup(name) else {
        return ERROR;
    };
    sema.types
        .name_nominal(d, if int { "Param<int>" } else { "Param<f64>" });
    sema.types.intern(TyKind::Record(d))
}

fn resolve_param_type(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    tparams: TParams,
    args: &[TypeId],
    span: wb_base::Span,
) -> TyId {
    let [x] = args else {
        sema.err(
            file,
            codes::UNKNOWN_TYPE,
            span,
            "`Param<...>` takes one type.".to_string(),
            "Write `Param<f64>` or `Param<int>`.",
        );
        return ERROR;
    };
    let t = resolve_type(src, sema, file, tparams, *x);
    if t == ERROR {
        return ERROR;
    }
    if t == F64 {
        return param_record(src, sema, false);
    }
    if t == INT {
        return param_record(src, sema, true);
    }
    let shown = sema.types.show(t);
    sema.err(
        file,
        codes::UNKNOWN_TYPE,
        span,
        format!("`Param<{shown}>` is not a param: a param holds an `f64` or an `int`."),
        "Write `Param<f64>` or `Param<int>`.",
    );
    ERROR
}

/// The declaration of a kind of name that carries a type, written `<Name>` (maybe qualified).
/// The generic record `name` names (`record <Name><T>`, the kit `view` package's `Value<T>`).
fn generic_record(src: &Sources, file: FileId, name: &str, qualifier: Option<&str>) -> Option<DeclRef> {
    let scope = &src.scopes[file.0 as usize];
    let d = match qualifier {
        None => match scope.lookup(name) {
            Lookup::One(d) => d,
            _ => return None,
        },
        Some(q) => {
            let files = scope.qualifiers.get(q)?;
            let [f] = files.as_slice() else { return None };
            crate::scope::exported(&src.files, &src.scopes, file, *f, name)?
        }
    };
    matches!(decl_of(src, d), Decl::Record { type_params, .. } if !type_params.is_empty()).then_some(d)
}

pub(crate) fn typed_kind(src: &Sources, file: FileId, name: &str, qualifier: Option<&str>) -> Option<DeclRef> {
    let scope = &src.scopes[file.0 as usize];
    let d = match qualifier {
        None => match scope.lookup(name) {
            Lookup::One(d) => d,
            _ => return None,
        },
        Some(q) => {
            let files = scope.qualifiers.get(q)?;
            let [f] = files.as_slice() else { return None };
            crate::scope::exported(&src.files, &src.scopes, file, *f, name)?
        }
    };
    matches!(decl_of(src, d), Decl::Name { kind, .. } if kind.binder.is_some()).then_some(d)
}

/// `<Name><X>`: a name of a kind that carries a type (`[typed.kind]`, `[settle.typed-binder]`).
#[allow(clippy::too_many_arguments)]
fn resolve_generic(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    tparams: TParams,
    name: &str,
    qualifier: Option<&str>,
    args: &[TypeId],
    span: wb_base::Span,
) -> TyId {
    if name == "Param" && qualifier.is_none() && !matches!(src.scopes[file.0 as usize].lookup(name), Lookup::One(_)) {
        return resolve_param_type(src, sema, file, tparams, args, span);
    }
    if name == "Path" && qualifier.is_none() && !matches!(src.scopes[file.0 as usize].lookup(name), Lookup::One(_)) {
        let [x] = args else {
            sema.err(
                file,
                codes::UNKNOWN_TYPE,
                span,
                "`Path<...>` takes one type.".to_string(),
                "Write `Path<f64>`: the type the place reads as.",
            );
            return ERROR;
        };
        let t = resolve_type(src, sema, file, tparams, *x);
        if t == ERROR {
            return ERROR;
        }
        return sema.types.intern(TyKind::Path(t));
    }
    if name == "Control" && qualifier.is_none() && !matches!(src.scopes[file.0 as usize].lookup(name), Lookup::One(_)) {
        let [x] = args else {
            sema.err(
                file,
                codes::UNKNOWN_TYPE,
                span,
                "`Control<...>` takes one type.".to_string(),
                "Write `Control<R>`: R is the record the Control's input takes.",
            );
            return ERROR;
        };
        let t = resolve_type(src, sema, file, tparams, *x);
        if t == ERROR {
            return ERROR;
        }
        return sema.types.intern(TyKind::Control(t));
    }
    if name == "Field"
        && qualifier.is_none()
        && handles_visible(src, file)
        && !matches!(src.scopes[file.0 as usize].lookup(name), Lookup::One(_))
    {
        let [x] = args else {
            sema.err(
                file,
                codes::UNKNOWN_TYPE,
                span,
                "`Field<...>` takes one type.".to_string(),
                "Write `Field<f64>`: the field's own type.",
            );
            return ERROR;
        };
        let t = resolve_type(src, sema, file, tparams, *x);
        if t == ERROR {
            return ERROR;
        }
        return sema.types.intern(TyKind::Handle(Handle::Field(Some(t))));
    }
    if let Some(d) = generic_record(src, file, name, qualifier) {
        sema.types.name_nominal(d, &decl_of(src, d).head().name);
        let [x] = args else {
            sema.err(
                file,
                codes::UNKNOWN_TYPE,
                span,
                format!("`{name}<...>` takes one type."),
                &format!("Write `{name}<f64>`: the type its value is."),
            );
            return ERROR;
        };
        let t = resolve_type(src, sema, file, tparams, *x);
        if t == ERROR {
            return ERROR;
        }
        return sema.types.intern(TyKind::RecordOf(d, t));
    }
    let Some(d) = typed_kind(src, file, name, qualifier) else {
        let plain = qualifier.is_none()
            && matches!(src.scopes[file.0 as usize].lookup(name), Lookup::One(d) if matches!(decl_of(src, d), Decl::Name { .. }));
        if plain {
            sema.err(
                file,
                codes::NAME_KIND,
                span,
                format!("`{name}` carries no type, so `{name}<...>` is not a type."),
                "List the types when the kind is declared: `name <Name><T in f64, String>`.",
            );
            return ERROR;
        }
        sema.err(
            file,
            codes::MODULE_SYNTAX_PENDING,
            span,
            format!("`{name}<...>` is not a kind of name that carries a type."),
            "A typed kind is declared `name <Name><T in f64, String>`; `Param<f64>` is the type of a param.",
        );
        return ERROR;
    };
    sema.types.name_nominal(d, &decl_of(src, d).head().name);
    let [x] = args else {
        sema.err(
            file,
            codes::UNKNOWN_TYPE,
            span,
            format!("`{name}<...>` takes one type."),
            "Write `<Name><f64>`.",
        );
        return ERROR;
    };
    let ast = &src.files[file.0 as usize].parsed.ast;
    let (xty, xspan) = (resolve_type(src, sema, file, tparams, *x), ast[*x].span);
    if xty == ERROR {
        return ERROR;
    }
    let is_param = matches!(sema.types.kind(xty), TyKind::Param(_) | TyKind::Entry(_));
    if !is_param {
        let Decl::Name { kind, .. } = decl_of(src, d) else {
            return ERROR;
        };
        let listed: Vec<TyId> = kind
            .listed
            .iter()
            .map(|t| resolve_type(src, sema, d.file, &[], *t))
            .collect();
        if !listed.contains(&xty) {
            let shown = sema.types.show(xty);
            sema.err(
                file,
                codes::NAME_KIND,
                xspan,
                format!("`{shown}` is not one of the types `{name}` lists."),
                "A typed name carries one of the types its kind lists.",
            );
            return ERROR;
        }
    }
    sema.types.intern(TyKind::TypedName(d, xty))
}

/// A list's or map's `max <n>`: a literal or a constant whole number (`[decide.capacity]`).
fn resolve_max(src: &Sources, sema: &mut Sema, file: FileId, max: Option<ExprId>, what: &str) -> Option<u64> {
    let m = max?;
    let n = const_int(src, file, m, 0);
    if n.is_none() {
        let sp = src.files[file.0 as usize].parsed.ast[m].span;
        sema.err(
            file,
            codes::CAPACITY,
            sp,
            format!("A {what}'s `max` is a literal or a constant whole number."),
            "Write a number, or a constant: `let CAP: int = 8`.",
        );
    }
    n
}

/// The key and value types of `[<K>: <V>]`. `[<Name><T>: <V>]` makes `<T>` the per-entry binder of
/// the value (`[typed.per-entry]`): the key is the kind, and `<T>` in the value is `Entry`.
pub(crate) fn resolve_map_parts(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    tparams: TParams,
    key: TypeId,
    value: TypeId,
) -> (TyId, TyId) {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let mut inner: Vec<(String, TyId)> = tparams.to_vec();
    let mut k = None;
    if let TypeKind::Generic { name, qualifier, args } = &ast[key].kind
        && let Some(d) = typed_kind(src, file, name, qualifier.as_deref())
        && let [x] = args.as_slice()
        && let TypeKind::Named {
            name: binder,
            qualifier: None,
        } = &ast[*x].kind
        && builtin(binder).is_none()
        && !matches!(src.scopes[file.0 as usize].lookup(binder), Lookup::One(_))
    {
        // A function's own `<T>` in the key keeps its meaning in the value; any other is the
        // per-entry binder.
        if !tparams.iter().any(|(n, _)| n == binder) {
            let entry = sema.types.intern(TyKind::Entry(d));
            inner.push((binder.clone(), entry));
        }
        sema.types.name_nominal(d, &decl_of(src, d).head().name);
        k = Some(sema.types.intern(TyKind::NameKind(d)));
    }
    let k = k.unwrap_or_else(|| resolve_type(src, sema, file, tparams, key));
    let v = resolve_type(src, sema, file, &inner, value);
    (k, v)
}

/// The per-entry binders a union case's fields write: `<T>` in `new <Name><T>` or `[<Name><T>: ...]`
/// is the type the case's own fields fix together (`[case.type-var]`, `[decide.case-type-var]`).
pub(crate) fn case_binders(src: &Sources, sema: &mut Sema, file: FileId, fields: &[Field]) -> Vec<(String, TyId)> {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let mut out: Vec<(String, TyId)> = Vec::new();
    // A name no declaration and no built-in type takes: a binder the case's own fields introduce.
    let free = |n: &str, out: &[(String, TyId)]| {
        builtin(n).is_none()
            && !matches!(src.scopes[file.0 as usize].lookup(n), Lookup::One(_))
            && !out.iter().any(|(m, _)| m == n)
    };
    // `<f>: ((<B>) -> Path<<T>>)?`: a key path from `<B>` to a place of type `<T>`; the place the case
    // is made in fixes `<B>`, and the path the lambda returns fixes `<T>` (`[case.type-var]`). Only the
    // kit `view` package's Control kinds declare one (`[decide.case-type-var]`).
    let in_view = src.files[file.0 as usize].pkg.as_deref() == Some("view");
    // `shows: ((<S>) -> <T>)?` reads a value off the state: the place fixes `<S>` (the state) and `<T>`.
    for f in fields.iter().filter(|f| in_view && f.name == "shows") {
        let mut node = f.field_type;
        if let TypeKind::Optional(inner) = &ast[node].kind {
            node = *inner;
        }
        if let TypeKind::Func {
            params, ret: Some(r), ..
        } = &ast[node].kind
            && let [b] = params.as_slice()
        {
            for n in [*b, *r] {
                if let TypeKind::Named { name, qualifier: None } = &ast[n].kind
                    && free(name, &out)
                {
                    let p = sema.types.fresh_param(name);
                    out.push((name.clone(), p));
                }
            }
        }
    }
    for f in fields.iter().filter(|_| in_view) {
        let mut node = f.field_type;
        if let TypeKind::Optional(inner) = &ast[node].kind {
            node = *inner;
        }
        if let TypeKind::Func {
            params, ret: Some(r), ..
        } = &ast[node].kind
            && let [b] = params.as_slice()
            && let TypeKind::Generic {
                name,
                qualifier: None,
                args,
            } = &ast[*r].kind
            && name == "Path"
            && let [x] = args.as_slice()
        {
            for n in [*b, *x] {
                if let TypeKind::Named { name, qualifier: None } = &ast[n].kind
                    && free(name, &out)
                {
                    let p = sema.types.fresh_param(name);
                    out.push((name.clone(), p));
                }
            }
        }
    }
    for f in fields {
        let mut node = f.field_type;
        loop {
            match &ast[node].kind {
                TypeKind::New(inner) => node = *inner,
                TypeKind::List { elem, .. } => node = *elem,
                TypeKind::Map { key, .. } => node = *key,
                _ => break,
            }
        }
        if let TypeKind::Generic { name, qualifier, args } = &ast[node].kind
            && let Some(d) = typed_kind(src, file, name, qualifier.as_deref())
            && let [x] = args.as_slice()
            && let TypeKind::Named {
                name: binder,
                qualifier: None,
            } = &ast[*x].kind
            && builtin(binder).is_none()
            && !matches!(src.scopes[file.0 as usize].lookup(binder), Lookup::One(_))
            && !out.iter().any(|(n, _)| n == binder)
        {
            let entry = sema.types.intern(TyKind::Entry(d));
            out.push((binder.clone(), entry));
        }
    }
    out
}
