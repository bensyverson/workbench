//! Declarations: resolving signatures and fields, refusing records that contain themselves,
//! checking each body, and ordering the constants (`[lines.decl-order]`, `[settle.aliases]`,
//! `[settle.constant-order]`, `[decide.defaults]`).

use crate::checked::*;
use crate::codes;
use crate::cx::{Ctx, Cx};
use crate::sema::{Sema, Slot, decl_of};
use crate::source::Sources;
use crate::ty::*;
use crate::typeres::{resolve_alias, resolve_type};
use bench_syntax::ast::*;
use wb_base::OrderedMap;

/// The type of the Program `<package>.<program>` names, when `value` is that and the package
/// exports a `let` of a language's root builder.
fn qualified_program(src: &Sources, sema: &mut Sema, file: FileId, value: ExprId) -> Option<TyId> {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let ExprKind::Member {
        object,
        name,
        optional: false,
    } = &ast[value].kind
    else {
        return None;
    };
    let ExprKind::Ident(q) = &ast[*object].kind else {
        return None;
    };
    let scope = &src.scopes[file.0 as usize];
    if !matches!(scope.lookup(q), crate::scope::Lookup::None) {
        return None;
    }
    let [f] = scope.qualifiers.get(q)?.as_slice() else {
        return None;
    };
    let d = crate::scope::exported(&src.files, &src.scopes, file, *f, name)?;
    if !matches!(decl_of(src, d), Decl::Const { .. }) {
        return None;
    }
    resolve_decl(src, sema, d);
    match sema.info(d) {
        Some(DeclInfo::Const { ty }) if matches!(sema.types.kind(*ty), TyKind::Record(b) if sema.roots.contains(b) || is_root(src, *b)) => {
            Some(*ty)
        }
        _ => None,
    }
}

fn is_root(src: &Sources, b: DeclRef) -> bool {
    src.files.iter().enumerate().any(|(i, f)| {
        f.parsed
            .file
            .decls
            .iter()
            .any(|d| matches!(d, Decl::Language { head, .. } if src.scopes[i].own.get(&head.name).copied() == Some(b)))
    })
}

pub(crate) fn resolve_decl(src: &Sources, sema: &mut Sema, d: DeclRef) {
    if !matches!(sema.slot(d), Some(Slot::Pending)) {
        return;
    }
    let file = d.file;
    let info = match decl_of(src, d) {
        Decl::Fn(f) => DeclInfo::Fn(resolve_fn_sig(src, sema, file, f)),
        Decl::Record {
            head,
            type_params,
            fields,
        } => {
            sema.types.name_nominal(d, &head.name);
            // `[gen.functions-only]`: one generic record, the kit `view` package's `Value<T>`.
            let in_view = src.files[file.0 as usize].pkg.as_deref() == Some("view");
            if !type_params.is_empty() && !(in_view && type_params.len() == 1) {
                sema.err(
                    file,
                    codes::GENERIC_RECORD,
                    head.span,
                    format!("`{}` declares a type parameter: only functions are generic.", head.name),
                    "Write the record for the type it holds, or a generic function that takes and returns it.",
                );
                sema.set_slot(d, Slot::Done(DeclInfo::Invalid));
                return;
            }
            let tparams: Vec<(String, TyId)> = type_params
                .iter()
                .map(|n| (n.clone(), sema.types.fresh_param(n)))
                .collect();
            let mut sigs = field_sigs(src, sema, file, &tparams, fields);
            resolve_out_paths(src, sema, d, fields, &mut sigs);
            DeclInfo::Record { fields: sigs }
        }
        Decl::Enum { head, members } => {
            sema.types.name_nominal(d, &head.name);
            let mut names: Vec<String> = Vec::new();
            for m in members {
                if names.contains(&m.name) {
                    sema.err(
                        file,
                        codes::DUPLICATE_DECL,
                        m.span,
                        format!("The member `{}` is declared twice.", m.name),
                        "",
                    );
                } else {
                    names.push(m.name.clone());
                }
            }
            DeclInfo::Enum { members: names }
        }
        Decl::Union { head, cases } => {
            sema.types.name_nominal(d, &head.name);
            let mut out: Vec<CaseSig> = Vec::new();
            for c in cases {
                if out.iter().any(|o| o.name == c.name) {
                    sema.err(
                        file,
                        codes::DUPLICATE_DECL,
                        c.span,
                        format!("The case `{}` is declared twice.", c.name),
                        "",
                    );
                    continue;
                }
                out.push(CaseSig {
                    name: c.name.clone(),
                    fields: case_field_sigs(src, sema, file, &c.fields),
                });
            }
            DeclInfo::Union { cases: out }
        }
        Decl::Alias { .. } => {
            resolve_alias(src, sema, d);
            return;
        }
        Decl::Const { head, decl_type, value } => {
            let ty = match decl_type {
                Some(t) => {
                    let ty = resolve_type(src, sema, file, &[], *t);
                    if crate::typeres::holds_function(src, sema, ty) {
                        let span = src.files[file.0 as usize].parsed.ast[*t].span;
                        crate::typeres::func_stored(sema, file, span)
                    } else {
                        ty
                    }
                }
                None if param_call_type(src, file, *value).is_some() => {
                    param_call_type(src, file, *value).map_or(ERROR, |int| crate::typeres::param_record(src, sema, int))
                }
                None => match chain_builder(src, file, *value) {
                    // A Program's type is its chain's (`[program.let]`).
                    Some(b) => {
                        sema.types.name_nominal(b, &decl_of(src, b).head().name);
                        sema.types.intern(TyKind::Record(b))
                    }
                    // A chain that starts at a name no one defines is refused where it is checked.
                    None if unresolved_chain_root(src, sema, file, *value) => ERROR,
                    // `let <part> = <package>.<program>`: the package's exported Program (`[wb.part-let]`).
                    None if qualified_program(src, sema, file, *value).is_some() => {
                        qualified_program(src, sema, file, *value).unwrap_or(ERROR)
                    }
                    None => {
                        let message = format!("The constant `{}` needs a type.", head.name);
                        let tip = "A top-level constant writes its type, `let NAME: <T> = <value>` (`[lines.constants]`); only a local `let` takes its value's.";
                        match const_type_edit(src, file, head, *value) {
                            Some(edit) => sema.err_edits(
                                file,
                                codes::NEEDS_TYPE,
                                head.span,
                                message,
                                tip,
                                vec![edit],
                                wb_base::Applicability::Safe,
                            ),
                            None => sema.err(file, codes::NEEDS_TYPE, head.span, message, tip),
                        }
                        ERROR
                    }
                },
            };
            DeclInfo::Const { ty }
        }
        Decl::Builder { head, fields } => {
            sema.types.name_nominal(d, &head.name);
            crate::modbuilder::resolve_builder(src, sema, d, fields)
        }
        Decl::File { head, decl_type, path } => {
            let ty = resolve_type(src, sema, file, &[], *decl_type);
            let span = src.files[file.0 as usize].parsed.ast[*decl_type].span;
            crate::modfile::check_file_decl(src, sema, d, head.span, span, ty, path);
            DeclInfo::Const { ty }
        }
        Decl::Name { head, kind } => {
            crate::modname::check_name_decl(src, sema, d, head, kind);
            DeclInfo::Invalid
        }
        Decl::Language { .. } | Decl::Ui { .. } => DeclInfo::Invalid,
        Decl::Frame { head, kind } => crate::frames::resolve_frame_decl(src, sema, d, head, kind),
    };
    sema.set_slot(d, Slot::Done(info));
}

/// The signature of a function written in `file`: its type parameters, parameters, return and failure.
pub(crate) fn resolve_fn_sig(src: &Sources, sema: &mut Sema, file: FileId, f: &FnDecl) -> FnSig {
    let mut tps: Vec<(String, TyId)> = Vec::new();
    for name in &f.type_params {
        if crate::scope::BUILTIN_TYPE_NAMES.contains(&name.as_str()) || name == "core" {
            sema.err(
                file,
                codes::RESERVED_NAME,
                f.head.span,
                format!("`{name}` is a built-in type name; a type parameter cannot take it."),
                "Name the type parameter `T`, or after what it holds.",
            );
        }
        if tps.iter().any(|(n, _)| n == name) {
            sema.err(
                file,
                codes::DUPLICATE_DECL,
                f.head.span,
                format!("The type parameter `{name}` is declared twice."),
                "",
            );
            continue;
        }
        let t = sema.types.fresh_param(name);
        tps.push((name.clone(), t));
    }
    for p in &f.params {
        if let (true, Some(d)) = (p.inout, p.default) {
            let ast = &src.files[file.0 as usize].parsed.ast;
            let edit = wb_base::Edit {
                range: wb_base::Span::new(ast[p.param_type].span.end, ast[d].span.end),
                text: String::new(),
            };
            sema.err_edits(
                file,
                codes::INOUT_DEFAULT,
                p.span,
                format!("`{}` is `inout`, so it cannot have a default.", p.name),
                "An `inout` parameter is a place the caller names: remove the default.",
                vec![edit],
                wb_base::Applicability::Suggested,
            );
        }
    }
    let params: Vec<ParamSig> = f
        .params
        .iter()
        .map(|p| {
            let ast = &src.files[file.0 as usize].parsed.ast;
            let (declares, ty) = match &ast[p.param_type].kind {
                TypeKind::New(inner) => {
                    let t = resolve_type(src, sema, file, &tps, *inner);
                    if !matches!(sema.types.kind(t), TyKind::NameKind(_) | TyKind::Error) {
                        let shown = sema.types.show(t);
                        sema.err(
                            file,
                            codes::NAME_KIND,
                            ast[*inner].span,
                            format!("`new {shown}` declares a name, and `{shown}` is not a kind of name."),
                            "Declare the kind with `name <Name>` and write `new <Name>`.",
                        );
                    }
                    (true, t)
                }
                _ => (false, resolve_type(src, sema, file, &tps, p.param_type)),
            };
            ParamSig {
                name: p.name.clone(),
                ty,
                inout: p.inout,
                default: p.default,
                has_default: p.default.is_some(),
                declares,
            }
        })
        .collect();
    let ret = match f.ret {
        Some(t) => {
            let r = resolve_type(src, sema, file, &tps, t);
            // A builder is no holder, so a step function may return its builder.
            if crate::typeres::holds_function(src, sema, r) {
                let span = src.files[file.0 as usize].parsed.ast[t].span;
                crate::typeres::func_stored(sema, file, span)
            } else {
                r
            }
        }
        None => UNIT,
    };
    let fails = match &f.fails {
        None => Fails::No,
        Some(None) => Fails::Message,
        Some(Some(t)) => {
            let e = resolve_type(src, sema, file, &tps, *t);
            if !matches!(
                sema.types.kind(e),
                TyKind::Enum(_) | TyKind::Union(_) | TyKind::Record(_) | TyKind::Error
            ) {
                let shown = sema.types.show(e);
                let span = src.files[file.0 as usize].parsed.ast[*t].span;
                sema.err(
                    file,
                    codes::FAILURE_TYPE,
                    span,
                    format!("A function fails with an enum, union or record, found `{shown}`."),
                    "Declare the failure type, or use a plain `fails` (a `String` message).",
                );
                Fails::Of(ERROR)
            } else {
                Fails::Of(e)
            }
        }
    };
    FnSig {
        type_params: tps.iter().map(|(_, t)| *t).collect(),
        params,
        ret,
        fails,
    }
}

fn field_sigs(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    tparams: crate::typeres::TParams,
    fields: &[Field],
) -> Vec<FieldSig> {
    let mut out: Vec<FieldSig> = Vec::new();
    for f in fields {
        if out.iter().any(|o| o.name == f.name) {
            sema.err(
                file,
                codes::DUPLICATE_DECL,
                f.span,
                format!("The field `{}` is declared twice.", f.name),
                "",
            );
            continue;
        }
        // An `out <port> = <path>` field has the type of its path, found once every field is known.
        if matches!(
            src.files[file.0 as usize].parsed.ast[f.field_type].kind,
            TypeKind::Path(_)
        ) {
            out.push(FieldSig {
                name: f.name.clone(),
                ty: ERROR,
                default: None,
                declares: false,
                derived: Some(Vec::new()),
            });
            continue;
        }
        let mut ty = resolve_type(src, sema, file, tparams, f.field_type);
        if crate::typeres::holds_function(src, sema, ty) {
            let span = src.files[file.0 as usize].parsed.ast[f.field_type].span;
            ty = crate::typeres::func_stored(sema, file, span);
        }
        out.push(FieldSig {
            name: f.name.clone(),
            ty,
            default: f.default,
            declares: false,
            derived: None,
        });
    }
    out
}

/// `out <port> = <path>` (`[port.out-path]`): the path goes through the state's record fields, no
/// optional or list among them (`[settle.out-path]`), and the field has the type it ends at.
fn resolve_out_paths(src: &Sources, sema: &mut Sema, d: DeclRef, fields: &[Field], sigs: &mut [FieldSig]) {
    let file = d.file;
    let ast = &src.files[file.0 as usize].parsed.ast;
    for f in fields {
        let TypeKind::Path(parts) = &ast[f.field_type].kind else {
            continue;
        };
        let bad = |sema: &mut Sema, msg: String| {
            sema.err(
                file,
                codes::PORT,
                f.span,
                msg,
                "A path goes through record fields of the state only: no list, no optional, no other output (`[settle.out-path]`).",
            );
        };
        let mut here: Vec<FieldSig> = sigs.to_vec();
        let mut ty = ERROR;
        let mut indices: Vec<u32> = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let at = here.iter().position(|s| &s.name == part);
            indices.extend(at.map(|x| x as u32));
            let Some(sig) = at.map(|x| here[x].clone()) else {
                bad(sema, format!("`{part}` is no field here, in the path of `{}`.", f.name));
                ty = ERROR;
                break;
            };
            if sig.derived.is_some() {
                bad(
                    sema,
                    format!("`{part}` is itself an `out ... =` path; a path starts at a stored field."),
                );
                ty = ERROR;
                break;
            }
            ty = sig.ty;
            if i + 1 == parts.len() || ty == ERROR {
                continue;
            }
            match sema.types.kind(ty).clone() {
                TyKind::Record(r) if r != d && r.file != sema.core_file => {
                    resolve_decl(src, sema, r);
                    here = match sema.info(r) {
                        Some(DeclInfo::Record { fields }) => fields.clone(),
                        _ => Vec::new(),
                    };
                }
                _ => {
                    let shown = sema.types.show(ty);
                    bad(sema, format!("`{part}` is `{shown}`, which a path cannot go through."));
                    ty = ERROR;
                    break;
                }
            }
        }
        if let Some(s) = sigs.iter_mut().find(|s| s.name == f.name) {
            s.ty = ty;
            s.derived = Some(indices);
        }
    }
}

/// A union case's fields: like a record's, but a field may be a function, may declare names
/// (`new <Name>`, `[new <Name>]`, `[<Name>: <T>]`) and the case may write `<T>` for the type its
/// typed names fix together.
fn case_field_sigs(src: &Sources, sema: &mut Sema, file: FileId, fields: &[Field]) -> Vec<FieldSig> {
    let binders = crate::typeres::case_binders(src, sema, file, fields);
    let ast = &src.files[file.0 as usize].parsed.ast;
    let mut out: Vec<FieldSig> = Vec::new();
    for f in fields {
        if out.iter().any(|o| o.name == f.name) {
            sema.err(
                file,
                codes::DUPLICATE_DECL,
                f.span,
                format!("The field `{}` is declared twice.", f.name),
                "",
            );
            continue;
        }
        let list_of_new = match &ast[f.field_type].kind {
            TypeKind::List { elem, .. } => match &ast[*elem].kind {
                TypeKind::New(inner) => Some(*inner),
                _ => None,
            },
            _ => None,
        };
        let (declares, ty) = match &ast[f.field_type].kind {
            TypeKind::New(inner) => (true, crate::typeres::resolve_type(src, sema, file, &binders, *inner)),
            _ if list_of_new.is_some() => {
                let e = crate::typeres::resolve_type(src, sema, file, &binders, list_of_new.expect("some"));
                (true, if e == ERROR { ERROR } else { sema.types.list(e) })
            }
            // `[case.type-var]`: a Control kind of the kit `view` package holds its `to:` key path and a
            // choice's `label:` function, or none; elsewhere a function is never optional.
            TypeKind::Optional(inner)
                if src.files[file.0 as usize].pkg.as_deref() == Some("view")
                    && matches!(ast[*inner].kind, TypeKind::Func { .. }) =>
            {
                let t = crate::typeres::resolve_type(src, sema, file, &binders, *inner);
                (
                    false,
                    if t == ERROR {
                        ERROR
                    } else {
                        sema.types.optional(t).unwrap_or(ERROR)
                    },
                )
            }
            _ => {
                let t = crate::typeres::resolve_type(src, sema, file, &binders, f.field_type);
                let by_name = matches!(ast[f.field_type].kind, TypeKind::Map { .. })
                    && matches!(sema.types.kind(t), TyKind::Map(k, _, _) if matches!(sema.types.kind(*k), TyKind::NameKind(_) | TyKind::TypedName(..)));
                (by_name, t)
            }
        };
        out.push(FieldSig {
            name: f.name.clone(),
            ty,
            default: f.default,
            declares,
            derived: None,
        });
    }
    out
}

/// A record that contains itself by value (directly or through tuples and other records) can
/// never be made. A cycle that passes through a list, map, set, optional or union is fine.
pub(crate) fn check_record_cycles(src: &Sources, sema: &mut Sema) {
    let mut records: Vec<DeclRef> = Vec::new();
    for (fi, f) in src.files.iter().enumerate() {
        for (di, d) in f.parsed.file.decls.iter().enumerate() {
            if matches!(d, Decl::Record { .. }) {
                records.push(DeclRef {
                    file: FileId(fi as u32),
                    index: di as u32,
                });
            }
        }
    }
    for &r in &records {
        let mut stack = vec![r];
        let mut seen: Vec<DeclRef> = Vec::new();
        let mut cyclic = false;
        while let Some(cur) = stack.pop() {
            let Some(DeclInfo::Record { fields }) = sema.info(cur).cloned() else {
                continue;
            };
            for f in fields {
                let mut direct = Vec::new();
                direct_records(sema, f.ty, &mut direct);
                for n in direct {
                    if n == r {
                        cyclic = true;
                    } else if !seen.contains(&n) {
                        seen.push(n);
                        stack.push(n);
                    }
                }
            }
        }
        if cyclic {
            let head = decl_of(src, r).head();
            sema.err(r.file, codes::TYPE_CYCLE, head.span, format!("The record `{}` contains itself, so it could never be made.", head.name), "Hold it in a list, a map or an optional (`[<R>]`, `<R>?`), or keep ids instead (`[values.share-by-id]`).");
        }
    }
}

fn direct_records(sema: &Sema, t: TyId, out: &mut Vec<DeclRef>) {
    match sema.types.kind(t) {
        TyKind::Record(d) => out.push(*d),
        TyKind::Tuple(items) => {
            for i in items.clone() {
                direct_records(sema, i, out);
            }
        }
        _ => {}
    }
}

/// Checks the code of a declaration: a function's defaults and body, a record's field defaults,
/// a constant's value.
pub(crate) fn check_decl(src: &Sources, sema: &mut Sema, d: DeclRef) {
    let fi = d.file.0 as usize;
    if sema.files[fi].checked[d.index as usize] {
        return;
    }
    sema.files[fi].checked[d.index as usize] = true;
    match decl_of(src, d) {
        Decl::Fn(f) => {
            let Some(DeclInfo::Fn(sig)) = sema.info(d).cloned() else {
                return;
            };
            check_fn_body(src, sema, d, f, &sig);
        }
        Decl::Record { fields, .. } => {
            let Some(DeclInfo::Record { fields: sigs }) = sema.info(d).cloned() else {
                return;
            };
            check_field_defaults(src, sema, d, fields, &sigs);
            for f in fields {
                refuse_min(src, sema, d.file, f.field_type, codes::CAPACITY);
            }
            if fields.iter().any(|f| f.out) && !is_state_record(src, head_name(decl_of(src, d))) {
                refuse_out(sema, d.file, fields, "a record that is not the state `init` makes");
            }
        }
        Decl::Union { cases, .. } => {
            let Some(DeclInfo::Union { cases: sigs }) = sema.info(d).cloned() else {
                return;
            };
            for c in cases {
                if let Some(s) = sigs.iter().find(|s| s.name == c.name) {
                    check_field_defaults(src, sema, d, &c.fields, &s.fields);
                }
            }
        }
        Decl::Const { value, .. } => {
            let Some(DeclInfo::Const { ty }) = sema.info(d).cloned() else {
                return;
            };
            with_cx(src, sema, d, Ctx::Const, |cx| {
                cx.param_allowed.push(*value);
                cx.expr_as(*value, ty);
            });
        }
        Decl::Enum { .. } | Decl::Alias { .. } => {}
        Decl::Builder { head, fields } => {
            let Some(DeclInfo::Record { fields: sigs }) = sema.info(d).cloned() else {
                return;
            };
            check_field_defaults(src, sema, d, fields, &sigs);
            if fields.iter().any(|f| f.out) {
                refuse_out(sema, d.file, fields, "a builder field");
            }
            crate::modbuilder::check_builder_names(src, sema, d, head);
        }
        Decl::Language { head, hooks } => crate::modlang::check_language(src, sema, d, head, hooks),
        Decl::Ui { head, entries } => crate::modui::check_ui(src, sema, d, head, entries),
        Decl::Name { .. } | Decl::File { .. } | Decl::Frame { .. } => {}
    }
}

/// Checks a function's parameter defaults and body against its signature.
pub(crate) fn check_fn_body(src: &Sources, sema: &mut Sema, d: DeclRef, f: &FnDecl, sig: &FnSig) {
    let code = if sema.current_hook == Some("step") {
        codes::PORT
    } else {
        codes::CAPACITY
    };
    for p in &f.params {
        refuse_min(src, sema, d.file, p.param_type, code);
    }
    for (p, ps) in f.params.iter().zip(&sig.params) {
        if let Some(def) = p.default {
            with_cx(src, sema, d, Ctx::Const, |cx| {
                cx.tparams = names_of(f, sig);
                cx.expr_as(def, ps.ty);
            });
        }
    }
    with_cx(src, sema, d, Ctx::Fn, |cx| {
        cx.tparams = names_of(f, sig);
        cx.fns[0].ret = Some(sig.ret);
        cx.fns[0].fails = sig.fails;
        for (p, ps) in f.params.iter().zip(&sig.params) {
            let kind = if p.inout {
                LocalKind::InoutParam
            } else {
                LocalKind::Param
            };
            cx.declare(&p.name, ps.ty, kind, p.inout, p.span);
        }
        cx.stmts_in_scope(f.body);
    });
}

fn names_of(f: &FnDecl, sig: &FnSig) -> Vec<(String, TyId)> {
    f.type_params
        .iter()
        .cloned()
        .zip(sig.type_params.iter().copied())
        .collect()
}

fn check_field_defaults(src: &Sources, sema: &mut Sema, d: DeclRef, fields: &[Field], sigs: &[FieldSig]) {
    for f in fields {
        if let Some(def) = f.default
            && let Some(sig) = sigs.iter().find(|s| s.name == f.name)
        {
            with_cx(src, sema, d, Ctx::Const, |cx| {
                cx.expr_as(def, sig.ty);
            });
        }
    }
}

/// Runs `f` in a context that continues the declaration's numbering of locals, then stores them.
pub(crate) fn with_cx(src: &Sources, sema: &mut Sema, d: DeclRef, ctx: Ctx, f: impl FnOnce(&mut Cx)) {
    let fi = d.file.0 as usize;
    let existing = std::mem::take(&mut sema.files[fi].bodies[d.index as usize].locals);
    let mut cx = Cx::new(src, sema, d, ctx);
    cx.owners = vec![0; existing.len()];
    cx.locals = existing;
    f(&mut cx);
    let locals = std::mem::take(&mut cx.locals);
    sema.files[fi].bodies[d.index as usize].locals = locals;
}

/// The records and unions a type holds, each once: their field defaults run when a file of the type is read.
fn held_decls(sema: &Sema, ty: TyId, out: &mut Vec<DeclRef>) {
    match sema.types.kind(ty).clone() {
        TyKind::List { elem, .. } | TyKind::Set(elem) | TyKind::Optional(elem) => held_decls(sema, elem, out),
        TyKind::Range { base, .. } => held_decls(sema, base, out),
        TyKind::Map(k, v, _) => {
            held_decls(sema, k, out);
            held_decls(sema, v, out);
        }
        TyKind::Tuple(items) => items.into_iter().for_each(|t| held_decls(sema, t, out)),
        TyKind::Record(d) | TyKind::Union(d) => {
            if out.contains(&d) {
                return;
            }
            out.push(d);
            let fields: Vec<TyId> = match sema.info(d) {
                Some(DeclInfo::Record { fields }) => fields.iter().map(|f| f.ty).collect(),
                Some(DeclInfo::Union { cases }) => cases.iter().flat_map(|c| c.fields.iter().map(|f| f.ty)).collect(),
                _ => Vec::new(),
            };
            fields.into_iter().for_each(|t| held_decls(sema, t, out));
        }
        _ => {}
    }
}

/// Orders the constants and the `file` declarations so each comes after the ones it needs, through
/// the functions it calls (and, for a file, the field defaults of its type). A cycle is refused.
pub(crate) fn const_order(src: &Sources, sema: &mut Sema) -> (Vec<DeclRef>, OrderedMap<DeclRef, Vec<DeclRef>>) {
    let mut consts: Vec<DeclRef> = Vec::new();
    for (fi, f) in src.files.iter().enumerate() {
        if FileId(fi as u32) == sema.core_file {
            continue;
        }
        for (di, d) in f.parsed.file.decls.iter().enumerate() {
            if matches!(d, Decl::Const { .. } | Decl::File { .. }) {
                consts.push(DeclRef {
                    file: FileId(fi as u32),
                    index: di as u32,
                });
            }
        }
    }
    let mut needs: OrderedMap<DeclRef, Vec<DeclRef>> = OrderedMap::new();
    for &c in &consts {
        let mut found: Vec<DeclRef> = Vec::new();
        let mut visited: Vec<DeclRef> = vec![c];
        let mut stack: Vec<DeclRef> = sema.deps.get(&c).cloned().unwrap_or_default();
        if let Some(DeclInfo::Const { ty }) = sema.info(c) {
            held_decls(sema, *ty, &mut stack);
        }
        while let Some(x) = stack.pop() {
            if sema.is_core(x) {
                continue;
            }
            if matches!(decl_of(src, x), Decl::Const { .. } | Decl::File { .. }) {
                if !found.contains(&x) {
                    found.push(x);
                }
                continue;
            }
            if visited.contains(&x) {
                continue;
            }
            visited.push(x);
            stack.extend(sema.deps.get(&x).cloned().unwrap_or_default());
        }
        needs.insert(c, found);
    }
    let mut order: Vec<DeclRef> = Vec::new();
    let mut state: OrderedMap<DeclRef, u8> = OrderedMap::new();
    let mut cyclic = false;
    for &c in &consts {
        if state.get(&c).is_some() {
            continue;
        }
        // An explicit stack: a chain of thousands of constants must not recurse that deep.
        let mut stack: Vec<(DeclRef, usize)> = vec![(c, 0)];
        state.insert(c, 1);
        while let Some(&(n, i)) = stack.last() {
            let next = needs.get(&n).and_then(|v| v.get(i)).copied();
            match next {
                Some(m) => {
                    if let Some(top) = stack.last_mut() {
                        top.1 += 1;
                    }
                    match state.get(&m).copied() {
                        None => {
                            state.insert(m, 1);
                            stack.push((m, 0));
                        }
                        Some(1) => {
                            cyclic = true;
                            let head = decl_of(src, m).head();
                            sema.err(
                                m.file,
                                codes::CONST_RULE,
                                head.span,
                                format!(
                                    "The constant `{}` depends on itself, so it could never be computed.",
                                    head.name
                                ),
                                "Constants are computed once in dependency order; break the cycle.",
                            );
                            state.insert(m, 2);
                        }
                        _ => {}
                    }
                }
                None => {
                    state.insert(n, 2);
                    order.push(n);
                    stack.pop();
                }
            }
        }
    }
    if cyclic {
        return (Vec::new(), needs);
    }
    (order, needs)
}

/// The builder a chain `<B>().<step>(...)...` starts with, found by its syntax alone.
/// `param(<value>, in: ...)` written as a constant's value: whether it makes a `Param<int>`
/// (an integer literal) or a `Param<f64>` (`[param.make]`).
fn param_call_type(src: &Sources, file: FileId, e: ExprId) -> Option<bool> {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let ExprKind::Call { callee, args } = &ast[e].kind else {
        return None;
    };
    if !matches!(&ast[*callee].kind, ExprKind::Ident(n) if n == "param") {
        return None;
    }
    if matches!(
        src.scopes[file.0 as usize].lookup("param"),
        crate::scope::Lookup::One(_)
    ) {
        return None;
    }
    Some(param_is_int(ast, args))
}

/// The edit that writes a literal constant's type after its name: `let <x> = "<s>"` gives
/// `let <x>: String = "<s>"`. `None` for a value that is no plain literal.
fn const_type_edit(
    src: &Sources,
    file: FileId,
    head: &bench_syntax::ast::Head,
    value: ExprId,
) -> Option<wb_base::Edit> {
    fn literal(ast: &Ast, e: ExprId) -> Option<&'static str> {
        match &ast[e].kind {
            ExprKind::Int { .. } => Some("int"),
            ExprKind::Float { .. } => Some("f64"),
            ExprKind::String(_) => Some("String"),
            ExprKind::Bool(_) => Some("bool"),
            ExprKind::Unary { operand, .. } => literal(ast, *operand).filter(|t| *t != "String" && *t != "bool"),
            ExprKind::Paren(inner) => literal(ast, *inner),
            _ => None,
        }
    }
    let f = &src.files[file.0 as usize];
    let ty = literal(&f.parsed.ast, value)?;
    // The name follows `let` and white space.
    let rest = f.text.get(head.span.start..head.span.end)?;
    let after_let = rest.find("let")? + "let".len();
    let gap = rest[after_let..].len() - rest[after_let..].trim_start().len();
    let name_at = after_let + gap;
    if !rest[name_at..].starts_with(head.name.as_str()) {
        return None;
    }
    let at = head.span.start + name_at + head.name.len();
    Some(wb_base::Edit {
        range: wb_base::Span::new(at, at),
        text: format!(": {ty}"),
    })
}

/// `param(50, in: 0...500)` is a `Param<int>`; a float literal among the value and the bounds
/// makes it a `Param<f64>` (`[settle.param-call]`).
pub(crate) fn param_is_int(ast: &Ast, args: &[Arg]) -> bool {
    fn whole(ast: &Ast, e: ExprId) -> bool {
        match &ast[e].kind {
            ExprKind::Int { .. } => true,
            ExprKind::Unary { operand, .. } => whole(ast, *operand),
            ExprKind::Paren(inner) => whole(ast, *inner),
            _ => false,
        }
    }
    let Some(first) = args.first() else { return false };
    let bounds = args.get(1).map(|a| &ast[a.value].kind);
    whole(ast, first.value)
        && match bounds {
            Some(ExprKind::Bounds { lo, hi }) => whole(ast, *lo) && whole(ast, *hi),
            _ => true,
        }
}

fn chain_builder(src: &Sources, file: FileId, e: ExprId) -> Option<DeclRef> {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let mut cur = e;
    loop {
        let ExprKind::Call { callee, .. } = &ast[cur].kind else {
            return None;
        };
        match &ast[*callee].kind {
            // `<package>.<Builder>()`: the qualifier of a `use` (`[pkg.clash]`).
            ExprKind::Member {
                object,
                name,
                optional: false,
            } if matches!(&ast[*object].kind, ExprKind::Ident(_)) => {
                let ExprKind::Ident(q) = &ast[*object].kind else {
                    return None;
                };
                let scope = &src.scopes[file.0 as usize];
                let [f] = scope.qualifiers.get(q)?.as_slice() else {
                    return None;
                };
                let d = crate::scope::exported(&src.files, &src.scopes, file, *f, name)?;
                return matches!(decl_of(src, d), Decl::Builder { .. }).then_some(d);
            }
            ExprKind::Member {
                object,
                optional: false,
                ..
            } => cur = *object,
            ExprKind::Ident(name) => {
                let crate::scope::Lookup::One(d) = src.scopes[file.0 as usize].lookup(name) else {
                    return None;
                };
                return matches!(decl_of(src, d), Decl::Builder { .. }).then_some(d);
            }
            _ => return None,
        }
    }
}

/// A `<Name>()...` chain whose `<Name>` is in no scope and no core function: its own refusal (`A001`)
/// is the only finding, so the constant it makes is not also called untyped.
fn unresolved_chain_root(src: &Sources, sema: &Sema, file: FileId, e: ExprId) -> bool {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let mut cur = e;
    loop {
        let ExprKind::Call { callee, .. } = &ast[cur].kind else {
            return false;
        };
        match &ast[*callee].kind {
            ExprKind::Member {
                object,
                optional: false,
                ..
            } => cur = *object,
            ExprKind::Ident(name) => {
                return matches!(src.scopes[file.0 as usize].lookup(name), crate::scope::Lookup::None)
                    && name.starts_with(char::is_uppercase)
                    && !sema.core.fns.contains_key(name.as_str());
            }
            _ => return false,
        }
    }
}

fn head_name(d: &Decl) -> &str {
    &d.head().name
}

/// Whether a `language` in the sources has an `init` that gives the record `name` (`[port.out]`:
/// `out` marks a field of the state only).
fn is_state_record(src: &Sources, name: &str) -> bool {
    src.files.iter().any(|f| {
        f.parsed.file.decls.iter().any(|d| {
            let Decl::Language { hooks, .. } = d else {
                return false;
            };
            hooks.iter().any(|h| {
                h.head.name == "init"
                    && h.ret.is_some_and(
                        |t| matches!(&f.parsed.ast[t].kind, TypeKind::Named { name: n, qualifier: None } if n == name),
                    )
            })
        })
    })
}

fn refuse_out(sema: &mut Sema, file: FileId, fields: &[Field], what: &str) {
    for f in fields.iter().filter(|f| f.out) {
        sema.err(
            file,
            codes::PORT,
            f.span,
            format!("`out` marks a field of the state only, not {what}."),
            "Remove `out`; a value output is an `out` field of the record `init` gives (`[port.out]`).",
        );
    }
}

/// `[settle.optional-list]`: `min` belongs to builder fields only; a list or map type written
/// anywhere else takes `max` (and a port's `last`).
fn refuse_min(src: &Sources, sema: &mut Sema, file: FileId, t: TypeId, code: &'static str) {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let mut stack = vec![t];
    while let Some(t) = stack.pop() {
        match &ast[t].kind {
            TypeKind::List { elem, min, .. } => {
                if min.is_some() {
                    sema.err(
                        file,
                        code,
                        ast[t].span,
                        "`min` is for a builder field only.".to_string(),
                        "Here a list type takes `max` (`[<T> max <n>]`).",
                    );
                }
                stack.push(*elem);
            }
            TypeKind::Map { key, value, min, .. } => {
                if min.is_some() {
                    sema.err(
                        file,
                        code,
                        ast[t].span,
                        "`min` is for a builder field only.".to_string(),
                        "Here a map type takes `max` (`[<K>: <V> max <n>]`).",
                    );
                }
                stack.push(*key);
                stack.push(*value);
            }
            TypeKind::Optional(i) | TypeKind::Set(i) | TypeKind::New(i) => stack.push(*i),
            TypeKind::Tuple(ts) => stack.extend(ts),
            _ => {}
        }
    }
}
