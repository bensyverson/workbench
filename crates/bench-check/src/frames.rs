//! Frames, units and tags (MODULES.md "Frames: units and spaces on ports"): `frame <F>: <dims> [in <unit>]`,
//! `frame <F>: unit [in <G>(scale: <n>)]` and `<T> @ <F>`. A tag is erased in module code
//! (`[frame.erased]`): the type is the plain one, and the tag is kept beside it for ports
//! (`CheckedFile::tags`), where the composition compares it (`[frame.ports]`).

use crate::checked::*;
use crate::codes;
use crate::scope::Lookup;
use crate::sema::{Sema, Slot, decl_of};
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::{Edit, Span};

/// The package the kit's shared units live in (`[wb.units]`).
pub(crate) const UNITS_PACKAGE: &str = "units";

/// Reads one `frame` declaration: its axes or its unit, and what it is measured in.
pub(crate) fn resolve_frame_decl(
    src: &Sources,
    sema: &mut Sema,
    d: DeclRef,
    head: &Head,
    kind: &FrameDecl,
) -> DeclInfo {
    let file = d.file;
    let bad = |sema: &mut Sema, span: Span, msg: String, tip: &str| {
        sema.err(file, codes::FRAME, span, msg, tip);
        DeclInfo::Invalid
    };
    // `[frame.decl]`: a frame may not take the name of a unit its module imports from `units`.
    let scope = &src.scopes[file.0 as usize];
    // A unit imported by name, or qualified (`use units`): the handle `<part>.frame.<frame>` names both
    // by the bare spelling.
    let qualified = scope.qualifiers.values().flatten().any(|q| {
        src.files[q.0 as usize].pkg.as_deref() == Some(UNITS_PACKAGE)
            && src.scopes[q.0 as usize]
                .own
                .get(&head.name)
                .is_some_and(|i| matches!(decl_of(src, *i), Decl::Frame { .. }))
    });
    if qualified
        || scope.imports.get(&head.name).is_some_and(|ds| {
            ds.iter().any(|i| {
                matches!(decl_of(src, *i), Decl::Frame { .. })
                    && src.files[i.file.0 as usize].pkg.as_deref() == Some(UNITS_PACKAGE)
            })
        })
    {
        return bad(
            sema,
            head.span,
            format!(
                "`{}` is a unit this package imports from `units`: a frame may not take its name.",
                head.name
            ),
            "Name the frame for what it is (`<part>.frame.<frame>` has no qualifier, so one spelling names one frame), or drop the `use`.",
        );
    }
    match kind {
        FrameDecl::Space { dims, dims_span, unit } => {
            if !(*dims == 1.0 || *dims == 2.0 || *dims == 3.0) {
                return bad(
                    sema,
                    *dims_span,
                    format!("A frame has 1, 2 or 3 axes, not {dims}."),
                    "Write `frame <F>: 1`, `2` or `3`; a scale with no axes is `frame <F>: unit`.",
                );
            }
            let unit = match unit {
                None => None,
                Some(u) => match resolve_axes_unit(src, sema, file, u) {
                    Ok(d) => Some(d),
                    Err((span, msg, tip)) => return bad(sema, span, msg, &tip),
                },
            };
            DeclInfo::Frame(FrameInfo {
                dims: Some(*dims as u8),
                base: None,
                unit,
            })
        }
        FrameDecl::Unit { of: None } => DeclInfo::Frame(FrameInfo {
            dims: None,
            base: None,
            unit: None,
        }),
        FrameDecl::Unit { of: Some(u) } => {
            sema.set_slot(d, Slot::InProgress);
            let scale = const_f64(src, file, u.scale, 0).filter(|n| *n > 0.0 && n.is_finite());
            let Some(scale) = scale else {
                let span = src.files[file.0 as usize].parsed.ast[u.scale].span;
                return bad(
                    sema,
                    span,
                    "A unit's `scale` is a positive number literal or constant.".to_string(),
                    "Write `frame <u>: unit in <G>(scale: 0.001)`.",
                );
            };
            let Some(base) = src.scopes[file.0 as usize].own.get(&u.base).copied() else {
                return bad(
                    sema,
                    u.base_span,
                    format!("`{}` is no unit of this module.", u.base),
                    "A unit is measured in another unit of its own module: declare it first with `frame <G>: unit`.",
                );
            };
            if !matches!(
                decl_of(src, base),
                Decl::Frame {
                    kind: FrameDecl::Unit { .. },
                    ..
                }
            ) {
                return bad(
                    sema,
                    u.base_span,
                    format!("`{}` is not a unit.", u.base),
                    "Only a unit takes `in`: a frame's relation to another is the workbench's `.edge`.",
                );
            }
            if base == d || matches!(sema.slot(base), Some(Slot::InProgress)) {
                return bad(
                    sema,
                    u.base_span,
                    format!("`{}` is measured in itself.", head.name),
                    "Units reach one base unit through `in`, never a loop.",
                );
            }
            crate::decls::resolve_decl(src, sema, base);
            DeclInfo::Frame(FrameInfo {
                dims: None,
                base: Some((base, scale)),
                unit: None,
            })
        }
    }
}

/// The unit `frame <F>: <dims> in <unit>` names: a unit of this module, one it imports, or `<q>.<unit>`.
/// A refusal is the span, the message and the tip.
fn resolve_axes_unit(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    u: &FrameUnit,
) -> Result<DeclRef, (Span, String, String)> {
    let shown = u
        .qualifier
        .as_ref()
        .map_or(u.name.clone(), |q| format!("{q}.{}", u.name));
    let is_unit = |d: DeclRef| {
        matches!(
            decl_of(src, d),
            Decl::Frame {
                kind: FrameDecl::Unit { .. },
                ..
            }
        )
    };
    let scope = &src.scopes[file.0 as usize];
    let Some(d) = find_frame(src, file, &u.name, u.qualifier.as_deref()) else {
        let mut names: Vec<String> = Vec::new();
        match &u.qualifier {
            None => {
                names.extend(scope.own.iter().filter(|(_, d)| is_unit(**d)).map(|(n, _)| n.clone()));
                names.extend(
                    scope
                        .imports
                        .iter()
                        .filter(|(_, ds)| ds.iter().any(|d| is_unit(*d)))
                        .map(|(n, _)| n.clone()),
                );
            }
            Some(q) => {
                for f in scope.qualifiers.get(q).into_iter().flatten() {
                    names.extend(
                        src.scopes[f.0 as usize]
                            .own
                            .iter()
                            .filter(|(_, d)| is_unit(**d))
                            .map(|(n, _)| n.clone()),
                    );
                }
            }
        }
        names.sort();
        names.dedup();
        return Err((
            u.span,
            format!("`{shown}` is no unit in scope."),
            format!(
                "`in <unit>` takes a unit this module declares (`frame <U>: unit`) or imports (`use units {{ <unit> }}`). {}",
                crate::chain::nearest_tip(&u.name, &names)
            ),
        ));
    };
    if !is_unit(d) {
        return Err((
            u.span,
            format!("`{shown}` is not a unit."),
            "Only a unit goes after `in`: a frame whose axes differ in kind has none (`frame <F>: <dims>`)."
                .to_string(),
        ));
    }
    crate::decls::resolve_decl(src, sema, d);
    Ok(d)
}

/// A positive number written as a literal or as a constant whose value is one.
fn const_f64(src: &Sources, file: FileId, e: ExprId, depth: u32) -> Option<f64> {
    if depth > 8 {
        return None;
    }
    let ast = &src.files[file.0 as usize].parsed.ast;
    match &ast[e].kind {
        ExprKind::Int { value, .. } | ExprKind::Float { value, .. } => Some(*value),
        ExprKind::Paren(inner) => const_f64(src, file, *inner, depth + 1),
        ExprKind::Ident(name) => {
            let Lookup::One(d) = src.scopes[file.0 as usize].lookup(name) else {
                return None;
            };
            match decl_of(src, d) {
                Decl::Const { value, .. } => const_f64(src, d.file, *value, depth + 1),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The frame `<qualifier>.<name>` names in `file`, when it is one.
pub(crate) fn find_frame(src: &Sources, file: FileId, name: &str, qualifier: Option<&str>) -> Option<DeclRef> {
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
    matches!(decl_of(src, d), Decl::Frame { .. }).then_some(d)
}

/// The type a tagged type erases to, and the tag it keeps (`[frame.tag]`, `[frame.erased]`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_tagged(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    tparams: &[(String, TyId)],
    t: TypeId,
    base: TypeId,
    frame: &str,
    qualifier: Option<&str>,
    frame_span: Span,
    per_second: bool,
) -> TyId {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let span = ast[t].span;
    let bad = |sema: &mut Sema, span: Span, msg: String, tip: &str| {
        sema.err(file, codes::FRAME, span, msg, tip);
        ERROR
    };
    // The base: a quantity `f64`, a point `point<n>` (a vector inside module code), a vector
    // `vec2` or `vec3`.
    let (erased, kind) = match &ast[base].kind {
        TypeKind::Named { name, qualifier: None } if matches!(name.as_str(), "point1" | "point2" | "point3") => {
            let n = name.as_bytes()[5] - b'0';
            (
                match n {
                    1 => F64,
                    2 => VEC2,
                    _ => VEC3,
                },
                TagKind::Point(n),
            )
        }
        _ => {
            let b = crate::typeres::resolve_type(src, sema, file, tparams, base);
            if b == ERROR {
                return ERROR;
            }
            let kind = if b == F64 {
                TagKind::Quantity
            } else if b == VEC2 {
                TagKind::Vector(2)
            } else if b == VEC3 {
                TagKind::Vector(3)
            } else {
                let shown = sema.types.show(b);
                return bad(
                    sema,
                    ast[base].span,
                    format!(
                        "`{shown} @ ...` is not a tagged type: a tag goes on `f64`, `vec2`, `vec3` or `point1` to `point3`."
                    ),
                    "Tag the number that carries the unit.",
                );
            };
            (b, kind)
        }
    };
    if qualifier.is_none() && matches!(src.scopes[file.0 as usize].lookup(frame), Lookup::Clash) {
        sema.err(
            file,
            codes::CLASH,
            frame_span,
            format!("`{frame}` comes from more than one source."),
            "Write `<package>.<name>`, or rename one with `as`.",
        );
        return ERROR;
    }
    let Some(fd) = find_frame(src, file, frame, qualifier) else {
        let q = qualifier.map_or(String::new(), |q| format!("{q}."));
        return bad(
            sema,
            frame_span,
            format!("`{q}{frame}` is no frame or unit."),
            "Declare it with `frame <F>: <dims>` or `frame <F>: unit`, or import it with `use`.",
        );
    };
    crate::decls::resolve_decl(src, sema, fd);
    let Some(DeclInfo::Frame(fi)) = sema.info(fd).cloned() else {
        return ERROR;
    };
    let unit = fi.dims.is_none();
    if per_second && matches!(kind, TagKind::Point(_)) {
        return bad(
            sema,
            span,
            "A rate is never a point: `/s` goes on `f64`, `vec2` or `vec3`.".to_string(),
            "A position per second is a displacement per second, `vec2 @ <F>/s`.",
        );
    }
    if unit && matches!(kind, TagKind::Point(_)) {
        return bad(
            sema,
            span,
            format!("A unit tags a quantity, a vector or a rate, never a point: `{frame}` is a unit."),
            "A position needs an origin: declare a frame, `frame <F>: <dims>`, and write `point<n> @ <F>`.",
        );
    }
    if let (TagKind::Point(n) | TagKind::Vector(n), Some(d)) = (kind, fi.dims)
        && n != d
    {
        return bad(
            sema,
            span,
            format!("`{frame}` has {d} axes: a {n}-axis value does not fit it."),
            "A point's or vector's size is its frame's.",
        );
    }
    let tag = FrameTag {
        kind,
        rate: per_second,
        frame: fd,
    };
    let tags = &mut sema.files[file.0 as usize].tags;
    if !tags.iter().any(|(n, _)| *n == t) {
        tags.push((t, tag));
    }
    erased
}

/// The types written inside one type node.
fn children(kind: &TypeKind) -> Vec<TypeId> {
    match kind {
        TypeKind::Named { .. } | TypeKind::Path(_) => Vec::new(),
        TypeKind::Optional(t) | TypeKind::New(t) | TypeKind::Set(t) => vec![*t],
        TypeKind::List { elem, .. } => vec![*elem],
        TypeKind::Ranged { base, .. } | TypeKind::Tagged { base, .. } => vec![*base],
        TypeKind::Generic { args, .. } => args.clone(),
        TypeKind::Map { key, value, .. } => vec![*key, *value],
        TypeKind::Tuple(items) => items.clone(),
        TypeKind::Func { params, ret, .. } => params.iter().copied().chain(*ret).collect(),
    }
}

/// `[frame.tag-where]`: a tag stands only on a port's type, directly, nested or through a record a
/// port carries, and in an alias. Anywhere else it is refused, with an edit that deletes it.
pub(crate) fn check_tag_places(src: &Sources, sema: &mut Sema) {
    let mut allowed: Vec<(FileId, TypeId)> = Vec::new();
    let mut seen: Vec<DeclRef> = Vec::new();
    let languages = sema.languages.clone();
    for l in &languages {
        let file = l.decl.file;
        let Some(Decl::Language { hooks, .. }) =
            src.files[file.0 as usize].parsed.file.decls.get(l.decl.index as usize)
        else {
            continue;
        };
        for h in &l.hooks {
            let Some(f) = hooks.get(h.index as usize) else { continue };
            if h.name == "step" {
                for (p, ps) in f.params.iter().zip(&h.sig.params).skip(2) {
                    allow(src, file, p.param_type, &mut allowed);
                    carry(src, sema, ps.ty, &mut seen, &mut allowed);
                }
            }
            if h.name == "init" {
                carry_state(src, sema, h.sig.ret, &mut seen, &mut allowed);
            }
        }
    }
    for (fi, f) in src.files.iter().enumerate() {
        let file = FileId(fi as u32);
        if file == sema.core_file {
            continue;
        }
        for d in &f.parsed.file.decls {
            if let Decl::Alias { alias_of, .. } = d {
                allow(src, file, *alias_of, &mut allowed);
            }
        }
    }
    for (fi, f) in src.files.iter().enumerate() {
        let file = FileId(fi as u32);
        if file == sema.core_file || src.is_broken(file) {
            continue;
        }
        for (ti, node) in f.parsed.ast.types.iter().enumerate() {
            let TypeKind::Tagged { base, .. } = &node.kind else {
                continue;
            };
            let id = TypeId::from_index(ti);
            if allowed.contains(&(file, id)) {
                continue;
            }
            // Only a tag the checker resolved is a written one (an abandoned node has none).
            if !sema.files[fi].tags.iter().any(|(n, _)| *n == id) {
                continue;
            }
            let from = f.parsed.ast[*base].span.end;
            sema.err_edits(
                file,
                codes::FRAME,
                node.span,
                "A tag is written only on a port's type: a `step` parameter, a state's `out` field, a field of a record a port carries, or an alias.".to_string(),
                "Inside module code a tag is erased (`[frame.erased]`): delete it, or move the type to a port.",
                vec![Edit {
                    range: Span::new(from, node.span.end),
                    text: String::new(),
                }],
                wb_base::Applicability::Safe,
            );
        }
    }
}

/// Marks every tag written inside a type node.
fn allow(src: &Sources, file: FileId, t: TypeId, allowed: &mut Vec<(FileId, TypeId)>) {
    let ast = &src.files[file.0 as usize].parsed.ast;
    let mut stack = vec![t];
    while let Some(n) = stack.pop() {
        if matches!(ast[n].kind, TypeKind::Tagged { .. }) {
            allowed.push((file, n));
        }
        stack.extend(children(&ast[n].kind));
    }
}

/// Every record and union a port's type reaches carries its fields' tags.
fn carry(src: &Sources, sema: &Sema, ty: TyId, seen: &mut Vec<DeclRef>, allowed: &mut Vec<(FileId, TypeId)>) {
    let mut stack = vec![ty];
    while let Some(t) = stack.pop() {
        match sema.types.kind(t).clone() {
            TyKind::Record(d) | TyKind::Union(d) => {
                if seen.contains(&d) {
                    continue;
                }
                seen.push(d);
                match decl_of(src, d) {
                    Decl::Record { fields, .. } => {
                        fields.iter().for_each(|f| allow(src, d.file, f.field_type, allowed));
                    }
                    Decl::Union { cases, .. } => {
                        for c in cases {
                            c.fields.iter().for_each(|f| allow(src, d.file, f.field_type, allowed));
                        }
                    }
                    _ => {}
                }
                match sema.info(d) {
                    Some(DeclInfo::Record { fields }) => stack.extend(fields.iter().map(|f| f.ty)),
                    Some(DeclInfo::Union { cases }) => {
                        stack.extend(cases.iter().flat_map(|c| c.fields.iter().map(|f| f.ty)));
                    }
                    _ => {}
                }
            }
            TyKind::List { elem, .. } | TyKind::Set(elem) | TyKind::Optional(elem) => stack.push(elem),
            TyKind::Map(k, v, _) => stack.extend([k, v]),
            TyKind::Tuple(items) => stack.extend(items),
            TyKind::Range { base, .. } => stack.push(base),
            _ => {}
        }
    }
}

/// The state's `out` fields are ports; its other fields are not.
fn carry_state(src: &Sources, sema: &Sema, state: TyId, seen: &mut Vec<DeclRef>, allowed: &mut Vec<(FileId, TypeId)>) {
    let TyKind::Record(r) = sema.types.kind(state).clone() else {
        return;
    };
    let Decl::Record { fields, .. } = decl_of(src, r) else {
        return;
    };
    let Some(DeclInfo::Record { fields: sigs }) = sema.info(r) else {
        return;
    };
    let ast = &src.files[r.file.0 as usize].parsed.ast;
    // An `out <port> = <path>` reads deeper into the state, so its other fields carry the tags.
    let by_path = fields
        .iter()
        .any(|f| f.out && matches!(ast[f.field_type].kind, TypeKind::Path(_)));
    for f in fields.iter().filter(|f| f.out || by_path) {
        allow(src, r.file, f.field_type, allowed);
        if let Some(s) = sigs.iter().find(|s| s.name == f.name) {
            carry(src, sema, s.ty, seen, allowed);
        }
    }
}
