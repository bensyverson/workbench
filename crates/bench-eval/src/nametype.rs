//! The types typed names carry (`[typed.declaring-field]`), learned as chains declare them, and
//! the `name-type` trap of `[decide.value-write]`: a `<Name>.Value` written under an untyped name
//! whose type is not the value's.
//!
//! A name is its text at run time and carries no Program, so the types it carries are kept beside
//! it here, keyed by its kind and text: one type per Program that declares the text
//! (`[name.once]` is per Program). A write fits when its value fits any of them, so a correct
//! write never traps; two Programs that declare the same text with different types make a wrong
//! write of one's type under the other's name pass unseen.

use crate::interp::{Frame, Machine};
use crate::place::{Place, Proj};
use bench_check::{DeclRef, Res, StepForm, StepSig, TyId, TyKind};
use bench_rt::value::Val;
use bench_rt::{R, TrapKind};
use bench_syntax::ast::{Arg, ExprId, ExprKind};
use wb_base::Span;

impl<'a> Machine<'a> {
    /// The kind of a name type: `<Name>` or `<Name><X>`.
    fn kind_decl(&self, t: TyId) -> Option<DeclRef> {
        match self.ck.types.kind(t) {
            TyKind::NameKind(d) | TyKind::TypedName(d, _) => Some(*d),
            _ => None,
        }
    }

    /// A type a name can carry: one a `<Name>.Value` holds (`[settle.typed-list]`).
    fn carried(&self, t: TyId) -> Option<TyId> {
        match self.ck.types.kind(t) {
            TyKind::Int(_) | TyKind::Float(_) | TyKind::String | TyKind::Bool | TyKind::Char | TyKind::Enum(_) => {
                Some(t)
            }
            _ => None,
        }
    }

    /// What a lambda written for a per-entry `<T>` gives: the type the name carries.
    fn lambda_result(&self, fr: &Frame<'a>, e: ExprId) -> Option<TyId> {
        match fr.info(e).map(|i| &i.res) {
            Some(Res::Lambda(li)) => self.carried(li.ret),
            _ => None,
        }
    }

    fn learn(&mut self, kind: Option<DeclRef>, name: &Val, ty: Option<TyId>) {
        if let (Some(k), Val::Str(n), Some(t)) = (kind, name, ty) {
            let key = (k, n.to_string());
            match self.name_types.get_mut(&key) {
                Some(types) if types.contains(&t) => {}
                Some(types) => types.push(t),
                None => {
                    self.name_types.insert(key, vec![t]);
                }
            }
        }
    }

    /// Learns the types of the names one builder step declares: a `[new <Name><X>]` or
    /// `[<Name><X>: <T>]` field's, a map step whose item is a lambda giving the name's type, and a
    /// case's `new` field or map of names (`[case.type-var]`, `[case.name-map]`).
    pub(crate) fn learn_step(
        &mut self,
        fr: &mut Frame<'a>,
        sig: &StepSig,
        case_fields: Option<&[bench_check::FieldSig]>,
        args: &[Arg],
    ) -> R<()> {
        let kind = sig.kind.and_then(|k| self.kind_decl(k));
        match (sig.form, case_fields) {
            (StepForm::New | StepForm::Map, _) => {
                let Some(first) = args.first() else { return Ok(()) };
                let ty = sig
                    .named_ty
                    .and_then(|t| self.carried(t))
                    .or_else(|| args.get(1).and_then(|a| self.lambda_result(fr, a.value)));
                let name = self.eval(fr, first.value)?;
                self.learn(kind, &name, ty);
            }
            (StepForm::UnionList, Some(fields)) => {
                // A lambda among the case's arguments gives the case's `<T>`.
                let shared = args.iter().find_map(|a| self.lambda_result(fr, a.value));
                for (i, f) in fields.iter().enumerate().filter(|(_, f)| f.declares) {
                    let Some(a) = args
                        .iter()
                        .find(|a| a.label.as_deref() == Some(&f.name))
                        .or(args.get(i))
                    else {
                        continue;
                    };
                    self.learn_field(fr, f.ty, a.value, shared)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn learn_field(&mut self, fr: &mut Frame<'a>, ty: TyId, e: ExprId, shared: Option<TyId>) -> R<()> {
        let ast = &fr.file.parsed.ast;
        match (self.ck.types.kind(ty).clone(), &ast[e].kind) {
            (TyKind::TypedName(d, x), _) => {
                let t = self.carried(x).or(shared);
                let name = self.eval(fr, e)?;
                self.learn(Some(d), &name, t);
            }
            (TyKind::Map(k, _), ExprKind::Map(items)) => {
                let kind = self.kind_decl(k);
                let fixed = match self.ck.types.kind(k) {
                    TyKind::TypedName(_, x) => self.carried(*x),
                    _ => None,
                };
                for &(key, value) in items {
                    let t = fixed.or_else(|| self.lambda_result(fr, value));
                    let name = self.eval(fr, key)?;
                    self.learn(kind, &name, t);
                }
            }
            (TyKind::List { elem, .. }, ExprKind::List(items)) => {
                if let TyKind::TypedName(d, x) = self.ck.types.kind(elem).clone() {
                    for &item in items {
                        let name = self.eval(fr, item)?;
                        self.learn(Some(d), &name, self.carried(x));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// `[decide.value-write]`: before `<m>[<c>] = <v>` stores, with `<c>` an untyped name and `<v>`
    /// a `<Name>.Value`, the value must be of the type `<c>` carries.
    pub(crate) fn check_value_write(
        &self,
        fr: &Frame<'a>,
        span: Span,
        target: ExprId,
        value: ExprId,
        place: &Place,
        v: &Val,
    ) -> R<()> {
        let ck = self.ck;
        let Some(vt) = fr.info(value).map(|i| i.ty) else {
            return Ok(());
        };
        let TyKind::NameValue(kind) = ck.types.kind(ck.types.optional_inner(vt).unwrap_or(vt)) else {
            return Ok(());
        };
        let ExprKind::Index { index, .. } = &fr.file.parsed.ast[target].kind else {
            return Ok(());
        };
        if !matches!(fr.info(*index).map(|i| ck.types.kind(i.ty)), Some(TyKind::NameKind(_))) {
            return Ok(());
        }
        let Some(Proj::Key(Val::Str(name), _)) = place.path.last() else {
            return Ok(());
        };
        let Some(wants) = self.name_types.get(&(*kind, name.to_string())) else {
            return Ok(());
        };
        let fits = wants.iter().any(|&want| match (ck.types.kind(want), v) {
            (TyKind::Int(_), Val::Int(_)) | (TyKind::Float(_), Val::F64(_)) => true,
            (TyKind::String, Val::Str(_)) | (TyKind::Bool, Val::Bool(_)) | (TyKind::Char, Val::Char(_)) => true,
            (TyKind::Enum(d), Val::Enum(e, _)) => d == e,
            _ => false,
        });
        if fits || matches!(v, Val::None) {
            return Ok(());
        }
        Err(self.trap_at(fr.fid, TrapKind::NameType, span))
    }
}
