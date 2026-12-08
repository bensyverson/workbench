//! Declarations as the answer names them: their sites, docs, types as source writes them, ranges and units.

use crate::find::name_span;
use crate::{Site, Slot, origin};
use bench_check::{Checked, DeclInfo, DeclRef, FileId, FnSig, TyId, TyKind};
use bench_syntax::ast::{Decl, ExprId, ExprKind, Field, TypeId, UnaryOp};
use wb_base::Span;

/// A field, parameter or step as the query holds it before it is answered: its declared type id, for the range and
/// what fits.
pub(crate) struct SlotIn {
    pub(crate) slot: Slot,
    pub(crate) ty: Option<TyId>,
    pub(crate) doc: Option<String>,
    pub(crate) owner_doc: Option<String>,
    pub(crate) unit: Option<String>,
}

pub(crate) fn syntax(c: &Checked, d: DeclRef) -> &Decl {
    &c.file(d.file).parsed.file.decls[d.index as usize]
}

pub(crate) fn decl_name(c: &Checked, d: DeclRef) -> String {
    syntax(c, d).head().name.clone()
}

pub(crate) fn site(c: &Checked, file: FileId, name: &str, span: Span) -> Site {
    let origin = origin(c, file);
    let at = (file != c.core_file).then_some((file, span));
    Site {
        name: name.to_owned(),
        origin,
        at,
    }
}

pub(crate) fn decl_site(c: &Checked, d: DeclRef) -> Site {
    let name = decl_name(c, d);
    site(c, d.file, &name, name_span(c, d.file, d.index as usize))
}

pub(crate) fn decl_doc(c: &Checked, d: DeclRef) -> Option<String> {
    syntax(c, d).head().doc.clone()
}

/// The source text of a span of a file.
pub(crate) fn text(c: &Checked, file: FileId, span: Span) -> String {
    c.file(file).text.get(span.start..span.end).unwrap_or("").to_owned()
}

/// The span of the first `word` inside `span`, or `span` when it is not there.
pub(crate) fn word_span(c: &Checked, file: FileId, span: Span, word: &str) -> Span {
    match text(c, file, span).find(word) {
        Some(i) if !word.is_empty() => Span::new(span.start + i, span.start + i + word.len()),
        _ => span,
    }
}

pub(crate) fn expr_text(c: &Checked, file: FileId, e: ExprId) -> String {
    text(c, file, c.file(file).parsed.ast[e].span)
}

fn type_text(c: &Checked, file: FileId, t: TypeId) -> String {
    text(c, file, c.file(file).parsed.ast[t].span)
}

/// A type as source writes it, `None` for one that already has a finding.
pub(crate) fn show(c: &Checked, t: TyId) -> Option<String> {
    (!matches!(c.types.kind(t), TyKind::Error)).then(|| c.types.show(t))
}

/// The bounds of a ranged type, through an optional.
pub(crate) fn range_of(c: &Checked, t: TyId) -> Option<(f64, f64)> {
    match c.types.kind(t) {
        TyKind::Range { lo, hi, .. } => Some((f64::from_bits(*lo), f64::from_bits(*hi))),
        TyKind::Optional(inner) => range_of(c, *inner),
        _ => None,
    }
}

/// A function's signature: `fn <name>(<p>: <T>, ...) -> <R>`.
pub(crate) fn signature(c: &Checked, name: &str, sig: &FnSig) -> String {
    let params: Vec<String> = sig
        .params
        .iter()
        .map(|p| {
            let ty = c.types.show(p.ty);
            let inout = if p.inout { "inout " } else { "" };
            let default = if p.has_default { " = ..." } else { "" };
            format!("{}: {inout}{ty}{default}", p.name)
        })
        .collect();
    let ret = match c.types.kind(sig.ret) {
        TyKind::Unit => String::new(),
        _ => format!(" -> {}", c.types.show(sig.ret)),
    };
    format!("fn {name}({}){ret}", params.join(", "))
}

/// The unit or frame a declared type is tagged with (`<T> @ <F>`).
fn tag_unit(c: &Checked, file: FileId, t: TypeId) -> Option<String> {
    let tag = c.file(file).tag(t)?;
    let name = decl_name(c, tag.frame);
    Some(if tag.rate { format!("{name}/s") } else { name })
}

/// A number literal's value, its sign folded in.
fn number(c: &Checked, file: FileId, e: ExprId) -> Option<f64> {
    match &c.file(file).parsed.ast[e].kind {
        ExprKind::Int { value, .. } | ExprKind::Float { value, .. } => Some(*value),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } => number(c, file, *operand).map(|v| -v),
        ExprKind::Paren(x) => number(c, file, *x),
        _ => None,
    }
}

/// `param(<v>, in: <lo>...<hi>, unit: "<text>")` as a constant's value: its bounds and unit.
pub(crate) fn param_facts(c: &Checked, d: DeclRef) -> (Option<(f64, f64)>, Option<String>) {
    let Decl::Const { value, .. } = syntax(c, d) else {
        return (None, None);
    };
    let ast = &c.file(d.file).parsed.ast;
    let ExprKind::Call { callee, args } = &ast[*value].kind else {
        return (None, None);
    };
    if !matches!(&ast[*callee].kind, ExprKind::Ident(n) if n == "param") {
        return (None, None);
    }
    let mut range = None;
    let mut unit = None;
    for a in args {
        match (a.label.as_deref(), &ast[a.value].kind) {
            (Some("in"), ExprKind::Bounds { lo, hi }) => {
                range = number(c, d.file, *lo).zip(number(c, d.file, *hi));
            }
            (Some("unit"), ExprKind::String(_)) => {
                let t = expr_text(c, d.file, a.value);
                unit = Some(t.trim_matches('"').to_owned());
            }
            _ => {}
        }
    }
    (range, unit)
}

/// A constant's declared unit: its `param(…, unit:)`, else the tag on its written type.
pub(crate) fn const_unit(c: &Checked, d: DeclRef) -> Option<String> {
    if let Some(u) = param_facts(c, d).1 {
        return Some(u);
    }
    match syntax(c, d) {
        Decl::Const { decl_type: Some(t), .. } => tag_unit(c, d.file, *t),
        _ => None,
    }
}

/// The `field`th field of a record or builder (`case` `None`) or of a union's case.
pub(crate) fn field_slot(c: &Checked, d: DeclRef, case: Option<usize>, field: usize) -> Option<SlotIn> {
    let decl = syntax(c, d);
    let (owner, fields): (String, &[Field]) = match (decl, case) {
        (Decl::Record { head, fields, .. } | Decl::Builder { head, fields }, None) => (head.name.clone(), fields),
        (Decl::Union { cases, .. }, Some(ci)) => {
            let cs = cases.get(ci)?;
            (cs.name.clone(), &cs.fields)
        }
        _ => return None,
    };
    let f = fields.get(field)?;
    let ty = match (c.decl(d), case) {
        (Some(DeclInfo::Record { fields }), None) => fields.get(field).map(|s| s.ty),
        (Some(DeclInfo::Union { cases }), Some(ci)) => cases.get(ci).and_then(|cs| cs.fields.get(field)).map(|s| s.ty),
        _ => None,
    };
    let written = type_text(c, d.file, f.field_type);
    let ty_text = match decl {
        // a builder's field reads as written: `[<Name>: <T> max <n>]` says how the step is called
        Decl::Builder { .. } => written,
        _ => ty.and_then(|t| show(c, t)).unwrap_or(written),
    };
    let name_span = word_span(c, d.file, f.span, &f.name);
    let owner_doc = decl.head().doc.clone();
    Some(SlotIn {
        slot: Slot {
            owner,
            name: f.name.clone(),
            ty: ty_text,
            default: f.default.map(|e| expr_text(c, d.file, e)),
            site: site(c, d.file, &f.name, name_span),
        },
        ty,
        doc: f.doc.clone(),
        owner_doc,
        unit: tag_unit(c, d.file, f.field_type),
    })
}

/// The `index`th parameter of a function (or of a core signature, which has no file to point at).
pub(crate) fn param_slot(c: &Checked, d: DeclRef, index: usize) -> Option<SlotIn> {
    let Some(DeclInfo::Fn(sig)) = c.decl(d) else {
        return None;
    };
    let p = sig.params.get(index)?;
    let Decl::Fn(f) = syntax(c, d) else {
        return None;
    };
    let written = f.params.get(index)?;
    let span = word_span(c, d.file, written.span, &written.name);
    Some(SlotIn {
        slot: Slot {
            owner: f.head.name.clone(),
            name: p.name.clone(),
            ty: c.types.show(p.ty),
            default: written.default.map(|e| expr_text(c, d.file, e)),
            site: site(c, d.file, &p.name, span),
        },
        ty: Some(p.ty),
        doc: written.doc.clone(),
        owner_doc: f.head.doc.clone(),
        unit: tag_unit(c, d.file, written.param_type),
    })
}
