//! The types typed names carry (`[typed.declaring-field]`), learned as chains declare them, and
//! the `name-type` trap of `[decide.value-write]`: a `<Name>.Value` written under an untyped name
//! whose type is not the value's.
//!
//! A name is its text at run time and carries no Program, so the types it carries are kept beside
//! it here, keyed by its kind and text, each with the Program that declared it (`[name.once]` is
//! per Program). A builder value carries its Program's name (`[value.name]`), so a function handed
//! one runs "in" that Program (`Machine::program`), and a write is checked against that Program's
//! types for the name. Where no Program is known (the function was handed no builder value, or
//! builder values of two Programs) or the Program does not declare the text, the write fits when
//! it fits any Program's type: a correct write never traps, and a wrong one passes unseen only there.

use crate::interp::{Frame, Machine};
use crate::place::{Place, Proj};
use bench_check::{DeclRef, Res, StepForm, StepSig, TyId, TyKind};
use bench_rt::value::Val;
use bench_rt::{R, TrapKind};
use bench_syntax::ast::{Arg, ExprId, ExprKind};
use std::rc::Rc;
use wb_base::Span;

impl<'a> Machine<'a> {
    /// The kind of a name type: `<Name>` or `<Name><X>`.
    fn kind_decl(&self, t: TyId) -> Option<DeclRef> {
        match self.ck.types.kind(t) {
            TyKind::NameKind(d) | TyKind::TypedName(d, _) => Some(*d),
            _ => None,
        }
    }

    /// Whether `text` is a name of the kind `kind` that a Program declares, in the Program being
    /// run (`building` while a `let` builds; else the one the running function's builder values
    /// say), or in any when none is known (`[settle.name-from-text]`).
    pub(crate) fn declared_name(&self, kind: DeclRef, text: &str) -> bool {
        let Some(programs) = self.declared_names.get(&(kind, text.to_string())) else {
            return false;
        };
        match self.program.as_ref().or(self.building.as_ref()) {
            Some(p) => programs.contains(p),
            None => true,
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
        if let (Some(k), Val::Str(n)) = (kind, name) {
            let program = self.building.clone().unwrap_or_default();
            let key = (k, n.to_string());
            match self.declared_names.get_mut(&key) {
                Some(programs) if programs.contains(&program) => {}
                Some(programs) => programs.push(program),
                None => {
                    self.declared_names.insert(key, vec![program]);
                }
            }
        }
        if let (Some(k), Val::Str(n), Some(t)) = (kind, name, ty) {
            let key = (k, n.to_string());
            let entry = (self.building.clone().unwrap_or_default(), t);
            match self.name_types.get_mut(&key) {
                Some(types) if types.contains(&entry) => {}
                Some(types) => types.push(entry),
                None => {
                    self.name_types.insert(key, vec![entry]);
                }
            }
        }
    }

    /// The Program a call's arguments say it runs in: the one every builder value among them (also
    /// inside a list or tuple) belongs to. A call with no builder value keeps the caller's; builder values of two Programs
    /// say none. Returns the caller's, to restore on return.
    pub(crate) fn enter_program(&mut self, args: &[Val]) -> Option<Rc<String>> {
        let outer = self.program.clone();
        if self.declared_names.is_empty() {
            return outer;
        }
        let mut found: Option<Option<Rc<String>>> = None;
        for a in args {
            self.note_program(a, 0, &mut found);
        }
        if let Some(p) = found {
            self.program = p;
        }
        outer
    }

    /// Folds the builder values in `v` into `found`: `v` itself, or the items of a list or tuple
    /// (an optional is its plain value), two levels down.
    fn note_program(&self, v: &Val, depth: u8, found: &mut Option<Option<Rc<String>>>) {
        match v {
            Val::Record(r) if self.ck.builders.contains_key(&r.decl) && r.fields.len() >= 3 => {
                let Val::Str(name) = &r.fields[r.fields.len() - 3] else {
                    return;
                };
                *found = Some(match found.take() {
                    None => Some(name.clone()),
                    Some(Some(p)) if p == *name => Some(p),
                    Some(_) => None,
                });
            }
            Val::List(items) if depth < 2 => items.iter().for_each(|x| self.note_program(x, depth + 1, found)),
            Val::Tuple(items) if depth < 2 => items.iter().for_each(|x| self.note_program(x, depth + 1, found)),
            _ => {}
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
            (TyKind::NameKind(d), _) => {
                let name = self.eval(fr, e)?;
                self.learn(Some(d), &name, None);
            }
            (TyKind::Map(k, _, _), ExprKind::Map(items)) => {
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
                let (d, t) = match self.ck.types.kind(elem).clone() {
                    TyKind::TypedName(d, x) => (Some(d), self.carried(x)),
                    TyKind::NameKind(d) => (Some(d), None),
                    _ => (None, None),
                };
                if d.is_some() {
                    for &item in items {
                        let name = self.eval(fr, item)?;
                        self.learn(d, &name, t);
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
        let Some(Proj::Key(Val::Str(name), ..)) = place.path.last() else {
            return Ok(());
        };
        let Some(declared) = self.name_types.get(&(*kind, name.to_string())) else {
            return Ok(());
        };
        let own: Vec<TyId> = declared
            .iter()
            .filter(|(p, _)| self.program.as_ref() == Some(p))
            .map(|(_, t)| *t)
            .collect();
        let wants: Vec<TyId> = if own.is_empty() {
            declared.iter().map(|(_, t)| *t).collect()
        } else {
            own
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
