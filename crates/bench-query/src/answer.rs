//! The answer for an offset: find the node, then say what it is, what it names and what its place takes.

use crate::find::{Node, node_at};
use crate::fits::{fields_not_given, name_declared, of_type, steps_open};
use crate::names::{decl_answer, field_answer, member_answer, unchecked_param};
use crate::parents::Index;
use crate::show::{
    SlotIn, const_unit, decl_doc, decl_name, decl_site, field_slot, param_facts, range_of, show, site, syntax,
};
use crate::slot::{args_of, enclosing_step, of_value, step_slot};
use crate::{Answer, Doc, Miss, NodeKind, Site};
use bench_check::{CallTarget, Checked, DeclInfo, DeclRef, FileId, LocalId, MakeKind, Res, TyId, TyKind};
use bench_syntax::ast::{Decl, ExprId, ExprKind};
use wb_base::Span;

pub(crate) fn blank(file: FileId, span: Span, kind: NodeKind) -> Answer {
    Answer {
        file,
        span,
        kind,
        ty: None,
        slot: None,
        range: None,
        unit: None,
        doc: None,
        declared: None,
        step: None,
        rules: Vec::new(),
        fits: Vec::new(),
        findings: Vec::new(),
        degraded: None,
    }
}

pub(crate) fn at_offset(c: &Checked, file: FileId, byte: usize) -> Result<Answer, Miss> {
    if file.0 as usize >= c.files.len() || file == c.core_file {
        return Err(Miss::Nothing);
    }
    let index = Index::new(c, file);
    let (span, node) = node_at(c, file, &index, byte).ok_or(Miss::Nothing)?;
    let decl = |index: usize| DeclRef {
        file,
        index: index as u32,
    };
    let mut a = match node {
        Node::Expr(e) => expr_answer(c, file, &index, e, byte),
        Node::Local { decl, local } => local_answer(c, file, decl, local, span),
        Node::Decl(d) => decl_answer(c, decl(d)),
        Node::Field { decl: d, case, field } => field_answer(c, decl(d), case, field),
        Node::EnumMember { decl: d, member } => member_answer(c, decl(d), member),
        Node::Param { decl: d, param } => unchecked_param(c, decl(d), param),
    };
    finish(c, &mut a);
    Ok(a)
}

/// The findings whose range meets the node, and the rule ids they cite.
pub(crate) fn finish(c: &Checked, a: &mut Answer) {
    let meets = |r: Span| {
        let s = a.span;
        (r.start < s.end && s.start < r.end) || (r.is_empty() && s.start <= r.start && r.start <= s.end)
    };
    a.findings = c
        .diagnostics
        .iter()
        .enumerate()
        .filter(|(_, d)| d.file == a.file && meets(d.diagnostic.range))
        .map(|(i, _)| i)
        .collect();
    for &i in &a.findings {
        let d = &c.diagnostics[i].diagnostic;
        for id in rule_ids(&d.message).chain(rule_ids(&d.tip)) {
            if !a.rules.contains(&id) {
                a.rules.push(id);
            }
        }
    }
}

/// The `[<word>.<word>]` rule ids a text cites.
fn rule_ids(text: &str) -> impl Iterator<Item = String> + '_ {
    text.match_indices('[').filter_map(move |(i, _)| {
        let rest = &text[i + 1..];
        let end = rest.find(']')?;
        let id = &rest[..end];
        let ok = id.contains('.')
            && id.starts_with(|ch: char| ch.is_ascii_lowercase())
            && id
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '.' || ch == '-');
        ok.then(|| format!("[{id}]"))
    })
}

fn local_answer(c: &Checked, file: FileId, decl: usize, local: LocalId, span: Span) -> Answer {
    let mut a = blank(file, span, NodeKind::Local);
    if let Some(l) = c
        .file(file)
        .bodies
        .get(decl)
        .and_then(|b| b.locals.get(local.0 as usize))
    {
        a.ty = show(c, l.ty);
        a.range = range_of(c, l.ty);
        a.declared = Some(site(c, file, &l.name, l.span));
    }
    a
}

/// What an expression names: where it is declared, its docs, the declared type behind it, its unit.
#[derive(Default)]
struct Named {
    site: Option<Site>,
    doc: Option<String>,
    owner_doc: Option<(String, String)>,
    ty: Option<TyId>,
    range: Option<(f64, f64)>,
    unit: Option<String>,
}

impl Named {
    fn from_slot(s: SlotIn) -> Named {
        let owner_doc = s.owner_doc.map(|d| (s.slot.owner.clone(), d));
        Named {
            site: Some(s.slot.site),
            doc: s.doc,
            owner_doc,
            ty: s.ty,
            range: None,
            unit: s.unit,
        }
    }
    fn decl(c: &Checked, d: DeclRef) -> Named {
        Named {
            site: Some(decl_site(c, d)),
            doc: decl_doc(c, d),
            ..Named::default()
        }
    }
}

fn kind_of(c: &Checked, file: FileId, index: &Index, e: ExprId) -> NodeKind {
    let f = c.file(file);
    let res = f.expr(e).map(|i| &i.res);
    match &f.parsed.ast[e].kind {
        ExprKind::Int { .. }
        | ExprKind::Float { .. }
        | ExprKind::String(_)
        | ExprKind::Char(_)
        | ExprKind::Bool(_)
        | ExprKind::None => NodeKind::Literal,
        ExprKind::Ident(_) => NodeKind::Name,
        ExprKind::Dot { .. } => NodeKind::Case,
        ExprKind::Call { .. } => match res {
            Some(Res::Step(_)) => NodeKind::Step,
            Some(Res::Chain(_)) => NodeKind::Chain,
            _ => NodeKind::Call,
        },
        ExprKind::Member { .. } => {
            let step_callee = index.parent(e).is_some_and(|p| {
                matches!(f.expr(p).map(|i| &i.res), Some(Res::Step(_))) && callee(c, file, p) == Some(e)
            });
            if step_callee { NodeKind::Step } else { NodeKind::Member }
        }
        _ => NodeKind::Expression,
    }
}

fn callee(c: &Checked, file: FileId, call: ExprId) -> Option<ExprId> {
    match &c.file(file).parsed.ast[call].kind {
        ExprKind::Call { callee, .. } => Some(*callee),
        _ => None,
    }
}

fn named(c: &Checked, file: FileId, index: &Index, e: ExprId) -> Named {
    let f = c.file(file);
    let Some(info) = f.expr(e) else {
        return Named::default();
    };
    match &info.res {
        Res::Local(l) => {
            let local = index
                .decl_of(e)
                .and_then(|d| f.bodies.get(d))
                .and_then(|b| b.locals.get(l.0 as usize));
            match local {
                Some(l) => Named {
                    site: Some(site(c, file, &l.name, l.span)),
                    ty: Some(l.ty),
                    ..Named::default()
                },
                None => Named::default(),
            }
        }
        Res::Const(d) => {
            let (range, _) = param_facts(c, *d);
            let ty = match c.decl(*d) {
                Some(DeclInfo::Const { ty }) => Some(*ty),
                _ => None,
            };
            Named {
                range,
                unit: const_unit(c, *d),
                ty,
                ..Named::decl(c, *d)
            }
        }
        Res::Func(d) | Res::CoreFn(d) | Res::Chain(d) => Named::decl(c, *d),
        Res::Call(ci) => match &ci.target {
            CallTarget::Fn(d) | CallTarget::Core(d) => Named::decl(c, *d),
            _ => Named::default(),
        },
        Res::EnumMember { decl, index: m } => {
            let span = match syntax(c, *decl) {
                Decl::Enum { members, .. } => members.get(*m as usize).map(|x| (x.name.clone(), x.span)),
                _ => None,
            };
            Named {
                site: span.map(|(n, s)| site(c, decl.file, &n, s)),
                owner_doc: decl_doc(c, *decl).map(|d| (decl_name(c, *decl), d)),
                ..Named::default()
            }
        }
        Res::Field(i) => {
            let ExprKind::Member { object, .. } = &f.parsed.ast[e].kind else {
                return Named::default();
            };
            let record = f.ty(*object).and_then(|t| match c.types.kind(t) {
                TyKind::Record(r) => Some(*r),
                TyKind::Optional(x) => match c.types.kind(*x) {
                    TyKind::Record(r) => Some(*r),
                    _ => None,
                },
                _ => None,
            });
            record
                .and_then(|r| field_slot(c, r, None, *i as usize))
                .map_or_else(Named::default, Named::from_slot)
        }
        Res::Make(m) => match m.kind {
            MakeKind::Record(r) => Named::decl(c, r),
            MakeKind::Case(u, ci) => {
                let case = match syntax(c, u) {
                    Decl::Union { cases, .. } => cases.get(ci as usize).map(|cs| (cs.name.clone(), cs.span)),
                    _ => None,
                };
                Named {
                    site: case.map(|(n, s)| site(c, u.file, &n, s)),
                    owner_doc: decl_doc(c, u).map(|d| (decl_name(c, u), d)),
                    ..Named::default()
                }
            }
        },
        Res::Step(_) => match crate::slot::step_of(c, file, e).and_then(|(b, sr)| step_slot(c, b, sr.field)) {
            Some(s) => Named::from_slot(s),
            None => Named::default(),
        },
        Res::Name if name_kind(c, info.ty).is_some_and(|k| crate::fits::from_data(c, k)) => {
            // the kind is the name's type: its doc is the owner's, after the place's own
            name_kind(c, info.ty).map_or_else(Named::default, |k| Named {
                site: Some(decl_site(c, k)),
                owner_doc: decl_doc(c, k).map(|d| (decl_name(c, k), d)),
                ..Named::default()
            })
        }
        Res::Name => {
            let at = index
                .decl_of(e)
                .and_then(|d| name_declared(c, file, index, d, e))
                .map(|x| (expr_name(c, file, x), f.parsed.ast[x].span));
            Named {
                site: at.map(|(n, s)| site(c, file, &n, s)),
                ..Named::default()
            }
        }
        // a callee names what its call does
        _ => match index.parent(e) {
            Some(p) if callee(c, file, p) == Some(e) => named(c, file, index, p),
            _ => Named::default(),
        },
    }
}

/// The kind a name's type is.
fn name_kind(c: &Checked, t: TyId) -> Option<DeclRef> {
    match c.types.kind(t) {
        TyKind::NameKind(d) | TyKind::TypedName(d, _) => Some(*d),
        _ => None,
    }
}

/// The part of an expression a reader means: `.<name>` of a member, `.<name>(...)` of a call on one, whose own spans
/// start at the front of the whole chain before them.
fn focus(c: &Checked, file: FileId, e: ExprId) -> Span {
    let f = c.file(file);
    let span = f.parsed.ast[e].span;
    match &f.parsed.ast[e].kind {
        ExprKind::Member { name, .. } => {
            let text = f.text.get(span.start..span.end).unwrap_or("");
            match text.rfind(name.as_str()) {
                Some(i) => {
                    let dot = text[..i]
                        .rfind('.')
                        .filter(|&d| text[d + 1..i].trim().is_empty())
                        .unwrap_or(i);
                    Span::new(span.start + dot, span.end)
                }
                None => span,
            }
        }
        ExprKind::Call { callee, .. } if matches!(f.parsed.ast[*callee].kind, ExprKind::Member { .. }) => {
            Span::new(focus(c, file, *callee).start, span.end)
        }
        _ => span,
    }
}

fn expr_name(c: &Checked, file: FileId, e: ExprId) -> String {
    match &c.file(file).parsed.ast[e].kind {
        ExprKind::Ident(n) => n.clone(),
        _ => String::new(),
    }
}

fn expr_answer(c: &Checked, file: FileId, index: &Index, e: ExprId, byte: usize) -> Answer {
    let f = c.file(file);
    // on a label: the value it labels
    let e = args_of(c, file, e)
        .iter()
        .find(|a| a.span.start <= byte && byte < f.parsed.ast[a.value].span.start)
        .map_or(e, |a| a.value);
    let mut a = blank(file, focus(c, file, e), kind_of(c, file, index, e));
    let info = f.expr(e);
    a.ty = info.and_then(|i| show(c, i.ty));
    let own = named(c, file, index, e);
    let slot = of_value(c, file, index, e);
    let decl = index.decl_of(e);
    // what fits: by the place's type, then the record a call makes, then the chain's steps
    let place_ty = slot.as_ref().and_then(|s| s.ty).or(info.map(|i| i.ty));
    if let Some(fits) = place_ty.and_then(|t| of_type(c, file, index, decl, t)) {
        a.fits.push(fits);
    }
    let maker = match index.parent(e) {
        Some(p) if args_of(c, file, p).iter().any(|x| x.value == e) || callee(c, file, p) == Some(e) => Some(p),
        _ => None,
    };
    if let Some(fits) = fields_not_given(c, file, e).or_else(|| maker.and_then(|p| fields_not_given(c, file, p))) {
        a.fits.push(fits);
    }
    if let Some(fits) = steps_open(c, file, index, e) {
        a.fits.push(fits);
    }
    a.step = enclosing_step(c, file, index, e)
        .and_then(|(_, b, sr)| step_slot(c, b, sr.field))
        .map(|s| s.slot);
    a.range = own
        .range
        .or_else(|| own.ty.and_then(|t| range_of(c, t)))
        .or_else(|| slot.as_ref().and_then(|s| s.ty).and_then(|t| range_of(c, t)));
    a.unit = own.unit.clone().or_else(|| slot.as_ref().and_then(|s| s.unit.clone()));
    a.doc = own
        .doc
        .clone()
        .map(|text| Doc { text, of: None })
        .or_else(|| {
            slot.as_ref()
                .and_then(|s| s.doc.clone())
                .map(|text| Doc { text, of: None })
        })
        .or_else(|| own.owner_doc.clone().map(|(of, text)| Doc { text, of: Some(of) }))
        .or_else(|| {
            let s = slot.as_ref()?;
            let text = s.owner_doc.clone()?;
            Some(Doc {
                text,
                of: Some(s.slot.owner.clone()),
            })
        });
    a.declared = own.site.or_else(|| slot.as_ref().map(|s| s.slot.site.clone()));
    a.slot = slot.map(|s| s.slot);
    a
}
