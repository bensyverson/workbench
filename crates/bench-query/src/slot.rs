//! What a value fills: the parameter, record field or builder step its call gives it to.

use crate::parents::Index;
use crate::show::{SlotIn, field_slot, param_slot, syntax};
use bench_check::{CallTarget, Checked, DeclRef, FileId, MakeKind, Res, StepForm, StepRes, StepSig, TyId, TyKind};
use bench_syntax::ast::{Arg, Decl, ExprId, ExprKind};

/// The arguments of a call, a case made with labels or an anonymous record.
pub(crate) fn args_of(c: &Checked, file: FileId, e: ExprId) -> &[Arg] {
    match &c.file(file).parsed.ast[e].kind {
        ExprKind::Call { args, .. } | ExprKind::AnonRecord(args) => args,
        ExprKind::Dot { args: Some(args), .. } => args,
        _ => &[],
    }
}

/// A step call's builder, field and case.
pub(crate) fn step_of(c: &Checked, file: FileId, call: ExprId) -> Option<(DeclRef, StepRes)> {
    let info = c.file(file).expr(call)?;
    let Res::Step(sr) = info.res else {
        return None;
    };
    match c.types.kind(info.ty) {
        TyKind::Record(b) => Some((*b, sr)),
        _ => None,
    }
}

pub(crate) fn step_sig(c: &Checked, builder: DeclRef, field: u32) -> Option<&StepSig> {
    c.builders.get(&builder)?.get(field as usize)
}

/// The builder's field a step fills.
pub(crate) fn step_slot(c: &Checked, builder: DeclRef, field: u32) -> Option<SlotIn> {
    field_slot(c, builder, None, field as usize)
}

/// The nearest step call `e` is inside (or is).
pub(crate) fn enclosing_step(
    c: &Checked,
    file: FileId,
    index: &Index,
    e: ExprId,
) -> Option<(ExprId, DeclRef, StepRes)> {
    index
        .ancestors(e)
        .find_map(|x| step_of(c, file, x).map(|(b, sr)| (x, b, sr)))
}

/// A user record a step's item is (not the core's param records, which are made by `param(...)`).
fn user_record(c: &Checked, t: TyId) -> Option<DeclRef> {
    match c.types.kind(t) {
        TyKind::Record(r) if r.file != c.core_file && matches!(syntax(c, *r), Decl::Record { .. }) => Some(*r),
        _ => None,
    }
}

/// The index of the field a label (or the one unlabeled argument of a one-field record) names.
fn field_index(c: &Checked, d: DeclRef, case: Option<usize>, a: &Arg, alone: bool) -> Option<usize> {
    let names: Vec<&str> = match (syntax(c, d), case) {
        (Decl::Record { fields, .. } | Decl::Builder { fields, .. }, None) => {
            fields.iter().map(|f| f.name.as_str()).collect()
        }
        (Decl::Union { cases, .. }, Some(ci)) => cases.get(ci)?.fields.iter().map(|f| f.name.as_str()).collect(),
        _ => return None,
    };
    match &a.label {
        Some(l) => names.iter().position(|n| n == l),
        None if alone && names.len() == 1 => Some(0),
        None => None,
    }
}

/// What the value `e` fills, when it is an argument of its parent.
pub(crate) fn of_value(c: &Checked, file: FileId, index: &Index, e: ExprId) -> Option<SlotIn> {
    let parent = index.parent(e)?;
    let args = args_of(c, file, parent);
    let ai = args.iter().position(|a| a.value == e)?;
    let arg = &args[ai];
    let info = c.file(file).expr(parent)?;
    match &info.res {
        Res::Step(_) => {
            let (b, sr) = step_of(c, file, parent)?;
            let sig = step_sig(c, b, sr.field)?;
            if let Some(ci) = sr.case {
                let TyKind::Union(u) = c.types.kind(sig.item?) else {
                    return None;
                };
                let fi = field_index(c, *u, Some(ci as usize), arg, args.len() == 1)?;
                return field_slot(c, *u, Some(ci as usize), fi);
            }
            let item_args = match sig.form {
                StepForm::Names | StepForm::New | StepForm::Lambda | StepForm::UnionList => {
                    return step_slot(c, b, sr.field);
                }
                StepForm::Map if ai == 0 => return step_slot(c, b, sr.field),
                StepForm::Map => args.len() - 1,
                StepForm::Once | StepForm::List => args.len(),
            };
            match sig.item.and_then(|t| user_record(c, t)) {
                Some(r) => match field_index(c, r, None, arg, item_args == 1) {
                    Some(fi) => field_slot(c, r, None, fi),
                    None => step_slot(c, b, sr.field),
                },
                None => step_slot(c, b, sr.field),
            }
        }
        Res::Call(ci) => match &ci.target {
            CallTarget::Fn(d) | CallTarget::Core(d) => {
                let i = ci.args.iter().position(|a| a.expr == e)?;
                param_slot(c, *d, i)
            }
            CallTarget::With(fields) => {
                let receiver = ci.args.first()?.expr;
                let r = match c.types.kind(c.file(file).ty(receiver)?) {
                    TyKind::Record(r) => *r,
                    _ => return None,
                };
                let (fi, _) = fields.iter().find(|(_, x)| *x == e)?;
                field_slot(c, r, None, *fi as usize)
            }
            _ => None,
        },
        Res::Make(m) => {
            let (fi, _) = m.fields.iter().find(|(_, x)| *x == e)?;
            match m.kind {
                MakeKind::Record(r) => field_slot(c, r, None, *fi as usize),
                MakeKind::Case(u, ci) => field_slot(c, u, Some(ci as usize), *fi as usize),
            }
        }
        _ => None,
    }
}
