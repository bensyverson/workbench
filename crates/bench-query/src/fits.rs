//! What fits at a place: an enum's members, a union's cases, the names of a kind, a record's fields not given, a
//! chain's steps still open.

use crate::parents::Index;
use crate::show::{decl_name, field_slot, syntax};
use crate::slot::{args_of, step_of, step_sig, step_slot};
use crate::{Fit, Fits, FitsKind};
use bench_check::{Checked, DeclRef, FileId, MakeKind, Res, StepForm, TyId, TyKind};
use bench_syntax::ast::{Decl, ExprId, ExprKind};

/// The members, cases or names a value of type `t` may be.
pub(crate) fn of_type(c: &Checked, file: FileId, index: &Index, decl: Option<usize>, t: TyId) -> Option<Fits> {
    match c.types.kind(t) {
        TyKind::Optional(inner) => of_type(c, file, index, decl, *inner),
        TyKind::Enum(d) => Some(members(c, *d)),
        TyKind::Union(d) => Some(cases(c, *d)),
        TyKind::NameKind(d) | TyKind::TypedName(d, _) => Some(names(c, file, index, decl?, *d)),
        _ => None,
    }
}

pub(crate) fn members(c: &Checked, d: DeclRef) -> Fits {
    let items = match syntax(c, d) {
        Decl::Enum { members, .. } => members
            .iter()
            .map(|m| Fit {
                name: m.name.clone(),
                detail: String::new(),
            })
            .collect(),
        _ => Vec::new(),
    };
    Fits {
        kind: FitsKind::Members,
        of: decl_name(c, d),
        items,
    }
}

pub(crate) fn cases(c: &Checked, d: DeclRef) -> Fits {
    let items = match syntax(c, d) {
        Decl::Union { cases, .. } => cases
            .iter()
            .enumerate()
            .map(|(ci, case)| {
                let fields: Vec<String> = (0..case.fields.len())
                    .filter_map(|fi| field_slot(c, d, Some(ci), fi))
                    .map(|s| format!("{}: {}", s.slot.name, s.slot.ty))
                    .collect();
                Fit {
                    name: case.name.clone(),
                    detail: if fields.is_empty() {
                        String::new()
                    } else {
                        format!("({})", fields.join(", "))
                    },
                }
            })
            .collect(),
        _ => Vec::new(),
    };
    Fits {
        kind: FitsKind::Cases,
        of: decl_name(c, d),
        items,
    }
}

/// Whether `t` is a name of the kind `kind`.
fn is_kind(c: &Checked, t: TyId, kind: DeclRef) -> bool {
    matches!(c.types.kind(t), TyKind::NameKind(d) | TyKind::TypedName(d, _) if *d == kind)
}

/// Whether a name kind reads its names from a data file (`name <Name> from <file>.<path>`).
pub(crate) fn from_data(c: &Checked, kind: DeclRef) -> bool {
    matches!(syntax(c, kind), Decl::Name { kind, .. } if kind.from.is_some())
}

/// The names of a kind: a data kind's from its file (when the host served it), else those written in one declaration,
/// in order, once each.
pub(crate) fn names(c: &Checked, file: FileId, index: &Index, decl: usize, kind: DeclRef) -> Fits {
    let f = c.file(file);
    let mut items: Vec<Fit> = Vec::new();
    if from_data(c, kind) {
        let listed = c.data_names.get(&kind).cloned().unwrap_or_default();
        return Fits {
            kind: FitsKind::Names,
            of: decl_name(c, kind),
            items: listed
                .into_iter()
                .map(|name| Fit {
                    name,
                    detail: String::new(),
                })
                .collect(),
        };
    }
    for &e in &index.exprs {
        let (Some(info), ExprKind::Ident(n)) = (f.expr(e), &f.parsed.ast[e].kind) else {
            continue;
        };
        if index.decl_of(e) == Some(decl)
            && matches!(info.res, Res::Name)
            && is_kind(c, info.ty, kind)
            && !items.iter().any(|i| &i.name == n)
        {
            items.push(Fit {
                name: n.clone(),
                detail: String::new(),
            });
        }
    }
    Fits {
        kind: FitsKind::Names,
        of: decl_name(c, kind),
        items,
    }
}

/// The first place in `decl` a name of `kind` is written: where the Program declares it.
pub(crate) fn name_declared(c: &Checked, file: FileId, index: &Index, decl: usize, e: ExprId) -> Option<ExprId> {
    let f = c.file(file);
    let ExprKind::Ident(name) = &f.parsed.ast[e].kind else {
        return None;
    };
    let ty = f.ty(e)?;
    index.exprs.iter().copied().find(|&x| {
        index.decl_of(x) == Some(decl)
            && matches!(&f.parsed.ast[x].kind, ExprKind::Ident(n) if n == name)
            && f.expr(x).is_some_and(|i| matches!(i.res, Res::Name) && i.ty == ty)
    })
}

fn field_fits(c: &Checked, d: DeclRef, case: Option<usize>, given: &[usize], of: String) -> Fits {
    let count = match (syntax(c, d), case) {
        (Decl::Record { fields, .. }, None) => fields.len(),
        (Decl::Union { cases, .. }, Some(ci)) => cases.get(ci).map_or(0, |cs| cs.fields.len()),
        _ => 0,
    };
    let items = (0..count)
        .filter(|i| !given.contains(i))
        .filter_map(|i| field_slot(c, d, case, i))
        .map(|s| Fit {
            detail: match &s.slot.default {
                Some(v) => format!("{} = {v}", s.slot.ty),
                None => s.slot.ty.clone(),
            },
            name: s.slot.name,
        })
        .collect();
    Fits {
        kind: FitsKind::Fields,
        of,
        items,
    }
}

fn labels_given(c: &Checked, d: DeclRef, case: Option<usize>, labels: &[&str]) -> Vec<usize> {
    let names: Vec<&str> = match (syntax(c, d), case) {
        (Decl::Record { fields, .. }, None) => fields.iter().map(|f| f.name.as_str()).collect(),
        (Decl::Union { cases, .. }, Some(ci)) => cases
            .get(ci)
            .map(|cs| cs.fields.iter().map(|f| f.name.as_str()).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    labels
        .iter()
        .filter_map(|l| names.iter().position(|n| n == l))
        .collect()
}

/// The fields of the record a call makes that it does not give.
pub(crate) fn fields_not_given(c: &Checked, file: FileId, call: ExprId) -> Option<Fits> {
    let info = c.file(file).expr(call)?;
    match &info.res {
        Res::Make(m) => {
            let given: Vec<usize> = m.fields.iter().map(|(i, _)| *i as usize).collect();
            Some(match m.kind {
                MakeKind::Record(r) => field_fits(c, r, None, &given, decl_name(c, r)),
                MakeKind::Case(u, ci) => {
                    let name = match syntax(c, u) {
                        Decl::Union { cases, .. } => cases.get(ci as usize).map_or(String::new(), |cs| cs.name.clone()),
                        _ => String::new(),
                    };
                    field_fits(c, u, Some(ci as usize), &given, name)
                }
            })
        }
        Res::Step(_) => {
            let (b, sr) = step_of(c, file, call)?;
            let sig = step_sig(c, b, sr.field)?;
            let labels: Vec<&str> = args_of(c, file, call)
                .iter()
                .filter_map(|a| a.label.as_deref())
                .collect();
            match (sr.case, c.types.kind(sig.item?)) {
                (Some(ci), TyKind::Union(u)) => {
                    let given = labels_given(c, *u, Some(ci as usize), &labels);
                    Some(field_fits(c, *u, Some(ci as usize), &given, String::new()))
                }
                (None, TyKind::Record(r))
                    if r.file != c.core_file
                        && matches!(syntax(c, *r), Decl::Record { fields, .. } if fields.len() > 1) =>
                {
                    let given = labels_given(c, *r, None, &labels);
                    Some(field_fits(c, *r, None, &given, decl_name(c, *r)))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// The outermost call of the chain `e` belongs to, when `e` is builder-valued.
fn chain_top(c: &Checked, file: FileId, index: &Index, e: ExprId) -> Option<(ExprId, DeclRef)> {
    let builder = |x: ExprId| match c.types.kind(c.file(file).ty(x)?) {
        TyKind::Record(b) if c.builders.contains_key(b) => Some(*b),
        _ => None,
    };
    let b = builder(e)?;
    let top = index.ancestors(e).take_while(|&x| builder(x) == Some(b)).last()?;
    Some((top, b))
}

/// The steps of the chain `e` is part of that can still be called.
pub(crate) fn steps_open(c: &Checked, file: FileId, index: &Index, e: ExprId) -> Option<Fits> {
    let (top, b) = chain_top(c, file, index, e)?;
    let sigs = c.builders.get(&b)?;
    let mut counts = vec![0u64; sigs.len()];
    let ast = &c.file(file).parsed.ast;
    let mut cur = top;
    loop {
        if let Some((_, sr)) = step_of(c, file, cur) {
            counts[sr.field as usize] += 1;
        }
        let ExprKind::Call { callee, .. } = &ast[cur].kind else {
            break;
        };
        match &ast[*callee].kind {
            ExprKind::Member { object, .. } => cur = *object,
            _ => break,
        }
    }
    let mut items = Vec::new();
    for (i, (sig, n)) in sigs.iter().zip(&counts).enumerate() {
        let open = match sig.form {
            StepForm::Once | StepForm::Lambda => *n == 0,
            _ => sig.max.is_none_or(|m| *n < m),
        };
        if !open {
            continue;
        }
        let written = step_slot(c, b, i as u32).map_or(String::new(), |s| s.slot.ty);
        let how = match sig.form {
            StepForm::Once | StepForm::Lambda if sig.required => "required".to_owned(),
            StepForm::Once | StepForm::Lambda => "once".to_owned(),
            _ => match sig.max {
                Some(m) => format!("{n} of at most {m}"),
                None => format!("{n} so far"),
            },
        };
        if sig.form == StepForm::UnionList
            && let Some(TyKind::Union(u)) = sig.item.map(|t| c.types.kind(t))
        {
            for case in cases(c, *u).items {
                items.push(Fit {
                    name: case.name,
                    detail: format!("{} {how}", case.detail).trim().to_owned(),
                });
            }
            continue;
        }
        items.push(Fit {
            name: sig.name.clone(),
            detail: format!("{written}, {how}"),
        });
    }
    Some(Fits {
        kind: FitsKind::Steps,
        of: decl_name(c, b),
        items,
    })
}
