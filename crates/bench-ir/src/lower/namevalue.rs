//! A typed name's value (`<Name>.Value`, the per-entry `<T>` of `[<Name><T>: <T>]`): one IR type per
//! kind of name, a transparent tagged union with a case per value form in bench-rt's form-byte
//! order (`types::NAME_VALUE_CASES`). Where the checker knows the entry's type (`<m>[<c>]` with
//! `<c>: <Name><f64>` is an `f64?`) the value is unwrapped there; where a value is stored it is
//! wrapped. Both are conversions between a payload type and the union, made where an expression's
//! type (from the checker) and the type its IR holds differ (`Fx::nv_convert`).

use super::fx::Fx;
use super::{LowerError, Lowerer, R};
use crate::ir::*;
use crate::span::SrcSpan;
use crate::types::{Case, Field, FloatTy, IntTy, NAME_VALUE_CASES, Ty, TypeId};
use bench_check::DeclRef;

impl Lowerer<'_> {
    /// Refuses a kind that lists a type `<kind>.Value` has no case for (a narrower integer than
    /// `int`, `f32`, an enum): a stored value of it would not fit the union.
    pub fn check_name_forms(&self, kind: DeclRef, at: SrcSpan) -> R<()> {
        use bench_syntax::ast::{Decl, TypeKind};
        let cf = self.c.file(kind.file);
        let Some(Decl::Name { kind: decl, .. }) = cf.parsed.file.decls.get(kind.index as usize) else {
            return Ok(());
        };
        for t in &decl.listed {
            let held = matches!(&cf.parsed.ast[*t].kind, TypeKind::Named { name, qualifier: None }
                if matches!(name.as_str(), "int" | "f64" | "String" | "bool" | "Char"));
            if !held {
                return Err(LowerError {
                    internal: false,
                    message: format!(
                        "`{}` lists a type that has no case in `{}.Value` (only int, f64, String, bool and Char do)",
                        self.decl_name(kind),
                        self.decl_name(kind)
                    ),
                    span: at,
                });
            }
        }
        Ok(())
    }

    /// The IR type of `<kind>.Value`: made the first time. The union's declaration is the kind's.
    pub fn name_value_ty(&mut self, kind: DeclRef) -> TypeId {
        if let Some(t) = self.name_values.get(&kind) {
            return *t;
        }
        let mut name = format!("{}.Value", self.decl_name(kind));
        if !self.names.insert(name.clone()) {
            name = format!("{name}@{}", self.c.file(kind.file).path);
            self.names.insert(name.clone());
        }
        let id = self.prog.types.declare_union(kind, &name);
        self.name_values.insert(kind, id);
        let t = &mut self.prog.types;
        let forms = [t.int(IntTy::I32), t.float(FloatTy::F64), t.str_(), t.bool_(), t.char_()];
        let cases = NAME_VALUE_CASES
            .iter()
            .zip(forms)
            .map(|(n, f)| Case::new(n, vec![Field::new("v", f)]))
            .collect();
        t.define_cases(id, cases);
        id
    }
}

impl Fx<'_, '_> {
    /// The case of the name-value union `u` that holds a `payload`, if `u` is one and has it.
    fn nv_case(&self, u: TypeId, payload: TypeId) -> Option<u32> {
        let Ty::Union { cases, .. } = self.kind(u) else {
            return None;
        };
        if !self.kind(u).is_name_value() {
            return None;
        }
        cases.iter().position(|c| c.fields[0].ty == payload).map(|i| i as u32)
    }

    /// Whether `t` is a typed name's value union.
    pub fn is_nv(&self, t: TypeId) -> bool {
        self.kind(t).is_name_value()
    }

    /// `e` as a `want`, when the two differ only by a typed name's value: a payload wrapped into
    /// its case, a case unwrapped to its payload (the checker knows which), either under an
    /// optional. `None` when they differ otherwise (or not at all).
    pub fn nv_convert(&mut self, e: ExprId, want: TypeId) -> Option<ExprId> {
        let from = self.ety(e);
        if from == want {
            return None;
        }
        match (self.kind(from), self.kind(want)) {
            (_, w) if w.is_name_value() => {
                let case = self.nv_case(want, from)?;
                Some(self.e(want, ExprKind::MakeCase { case, fields: vec![e] }))
            }
            (f, _) if f.is_name_value() => {
                let case = self.nv_case(from, want)?;
                Some(self.nv_unwrap(e, from, want, case))
            }
            (Ty::Opt(a), Ty::Opt(b)) => {
                // Only when the inner types convert.
                if !(self.is_nv(a) && self.nv_case(a, b).is_some() || self.is_nv(b) && self.nv_case(b, a).is_some()) {
                    return None;
                }
                let l = self.spill_local("o", e);
                let x = self.e(from, ExprKind::Local(l));
                let none = self.is_none(x);
                // The conversion may need statements (a switch), which run only when present.
                let res = self.local("r", want);
                self.emit(StmtKind::Declare(res));
                let set_none = {
                    let n = self.e(want, ExprKind::None);
                    self.fb.stmt(StmtKind::Set(Place::local(res), n))
                };
                let then = self.fb.block(vec![set_none]);
                let (made, mut stmts) = self
                    .capture(|fx| {
                        let again = fx.e(from, ExprKind::Local(l));
                        let opened = fx.e(a, ExprKind::Unwrap(again));
                        let inner = fx.nv_convert(opened, b);
                        Ok(inner.map(|i| fx.e(want, ExprKind::Wrap(i))))
                    })
                    .ok()?;
                let wrapped = made?;
                stmts.push(self.fb.stmt(StmtKind::Set(Place::local(res), wrapped)));
                let els = self.fb.block(stmts);
                self.emit(StmtKind::If { cond: none, then, els });
                Some(self.e(want, ExprKind::Local(res)))
            }
            _ => None,
        }
    }

    /// The payload of a name-value `e` that is known to be case `case`: a switch on it. Any other
    /// case cannot happen (the checker typed the read), so that arm is the kit-bug `unwrap(none)`.
    fn nv_unwrap(&mut self, e: ExprId, union: TypeId, payload: TypeId, case: u32) -> ExprId {
        let on = self.spill("nv", e);
        let out = self.local("v", payload);
        self.emit(StmtKind::Declare(out));
        let bind = self.local("v", payload);
        let read = self.e(payload, ExprKind::Local(bind));
        let set = self.fb.stmt(StmtKind::Set(Place::local(out), read));
        let body = self.fb.block(vec![set]);
        let opt = self.tys().opt(payload);
        let none = self.e(opt, ExprKind::None);
        let bug = self.e(payload, ExprKind::Unwrap(none));
        let set_bug = self.fb.stmt(StmtKind::Set(Place::local(out), bug));
        let default = self.fb.block(vec![set_bug]);
        let _ = union;
        self.emit(StmtKind::Switch {
            on,
            arms: vec![Arm {
                pat: Pat::Tag(case),
                binds: vec![bind],
                body,
            }],
            default: Some(default),
        });
        self.e(payload, ExprKind::Local(out))
    }
}
