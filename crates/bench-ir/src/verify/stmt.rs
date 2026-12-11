//! Statement rules: types, switch coverage, loops and labels, return and failure, `TryCall`.

use super::Node;
use super::Rule;
use super::func::{Walk, Work};
use crate::ir::*;
use crate::types::{FloatTy, Ty, TypeId};

/// What a changing operation expects of an argument.
enum Want {
    Ty(TypeId),
    AnyInt,
}

impl<'a> Walk<'a> {
    pub(super) fn stmt(&mut self, at: Node, kind: &StmtKind, work: &mut Vec<Work>) {
        match kind {
            StmtKind::Let(l, e) => {
                let t = self.tree(*e, at, false);
                if let (Some(t), Some(lt)) = (t, self.local_ty(*l)) {
                    self.same(at, "the bound expression", t, lt);
                }
                self.bind(*l, at);
            }
            StmtKind::Declare(l) => {
                self.bind(*l, at);
                if let Some(a) = self.assigned.get_mut(l.index()) {
                    *a = false;
                }
            }
            StmtKind::Set(place, e) => {
                let t = self.tree(*e, at, false);
                // Storing the whole local sets it; a store into part of it reads the rest.
                if place.path.is_empty()
                    && let Some(a) = self.assigned.get_mut(place.local.index())
                {
                    *a = true;
                }
                let pt = self.place_ty(place, at);
                if let (Some(t), Some(pt)) = (t, pt) {
                    self.same(at, "the stored expression", t, pt);
                }
            }
            StmtKind::Change { place, op, args, dst } => self.change(at, place, *op, args, *dst),
            StmtKind::Eval(e) => {
                self.tree(*e, at, false);
            }
            StmtKind::If { cond, then, els } => {
                self.expect_bool(*cond, at, "the condition");
                work.push(Work::Join);
                work.push(Work::ArmEnd);
                work.push(Work::Block(*els, Vec::new()));
                work.push(Work::ArmEnd);
                work.push(Work::Block(*then, Vec::new()));
                work.push(Work::Fork);
            }
            StmtKind::Switch { on, arms, default } => self.switch(at, *on, arms, *default, work),
            StmtKind::ForRange {
                label,
                counter,
                start,
                end,
                body,
            } => {
                let (s, e) = (self.tree(*start, at, false), self.tree(*end, at, false));
                if let (Some(s), Some(e)) = (s, e) {
                    self.same(at, "the range's end", e, s);
                    if !matches!(self.ty(s), Some(Ty::Int(_))) {
                        let msg = format!("a range counts integers, not {}", self.show(s));
                        self.report(Rule::BadOperand, at, msg);
                    }
                    if let Some(ct) = self.local_ty(*counter) {
                        self.same(at, "the counter", ct, s);
                    }
                }
                self.enter_loop(*label, at, work);
                work.push(Work::LoopEnd);
                work.push(Work::Block(*body, vec![*counter]));
                work.push(Work::Fork);
            }
            StmtKind::ForEach {
                label,
                binding,
                source,
                body,
            } => {
                if let Some(st) = self.tree(*source, at, false) {
                    self.for_each_item(at, st, *binding);
                }
                self.enter_loop(*label, at, work);
                work.push(Work::LoopEnd);
                work.push(Work::Block(*body, vec![*binding]));
                work.push(Work::Fork);
            }
            StmtKind::While {
                label,
                test,
                cond,
                body,
            } => {
                self.enter_loop(*label, at, work);
                let Node::Stmt(stmt) = at else { return };
                work.push(Work::WhileTest {
                    stmt,
                    test: *test,
                    cond: *cond,
                    body: *body,
                });
            }
            StmtKind::Loop { label, body } => {
                self.enter_loop(*label, at, work);
                work.push(Work::LoopEnd);
                work.push(Work::Block(*body, Vec::new()));
                work.push(Work::Fork);
            }
            StmtKind::Break(l) | StmtKind::Continue(l) => {
                if !self.labels_active.contains(l) {
                    let msg = format!("label {} is not an enclosing loop", l.0);
                    self.report(Rule::BadLabel, at, msg);
                }
            }
            StmtKind::Return(e) => self.ret(at, *e),
            StmtKind::Fail(e) => {
                let t = self.tree(*e, at, false);
                match (self.f.fails, t) {
                    (None, _) => self.report(Rule::BadReturn, at, "Fail in a function that cannot fail".to_string()),
                    (Some(want), Some(got)) if want != got => {
                        let msg = format!(
                            "Fail gives {}, the function fails with {}",
                            self.show(got),
                            self.show(want)
                        );
                        self.report(Rule::BadReturn, at, msg);
                    }
                    _ => {}
                }
            }
            StmtKind::TryCall {
                call,
                ok,
                on_ok,
                err,
                on_fail,
            } => self.try_call(at, *call, *ok, *on_ok, *err, *on_fail, work),
        }
    }

    pub(super) fn expect_bool(&mut self, e: ExprId, at: Node, what: &str) {
        if let Some(t) = self.tree(e, at, false)
            && !matches!(self.ty(t), Some(Ty::Bool) | None)
        {
            let msg = format!("{what} has type {}, expected bool", self.show(t));
            self.report(Rule::TypeMismatch, at, msg);
        }
    }

    fn ret(&mut self, at: Node, e: Option<ExprId>) {
        let result = self.f.result;
        let is_unit = matches!(self.ty(result), Some(Ty::Unit));
        match e {
            None if !is_unit => {
                let msg = format!("bare Return in a function giving {}", self.show(result));
                self.report(Rule::BadReturn, at, msg);
            }
            None => {}
            Some(e) => {
                let t = self.tree(e, at, false);
                if is_unit {
                    self.report(Rule::BadReturn, at, "a unit function returns no value".to_string());
                } else if let Some(t) = t
                    && t != result
                {
                    let msg = format!(
                        "Return gives {}, the function gives {}",
                        self.show(t),
                        self.show(result)
                    );
                    self.report(Rule::BadReturn, at, msg);
                }
            }
        }
    }

    /// What a `for` over a value of type `st` binds.
    fn for_each_item(&mut self, at: Node, st: TypeId, binding: LocalId) {
        let item = match self.ty(st) {
            Some(Ty::List { elem, .. }) | Some(Ty::Set { elem }) => Some(*elem),
            Some(Ty::Bytes) => self.find(&Ty::Int(crate::types::IntTy::U8)),
            Some(Ty::Str) => self.find(&Ty::Char),
            Some(Ty::Map { key, val, .. }) => self.find(&Ty::Tuple(vec![*key, *val])),
            _ => {
                let msg = format!("cannot loop over {}", self.show(st));
                self.report(Rule::BadOperand, at, msg);
                return;
            }
        };
        match (item, self.local_ty(binding)) {
            (Some(item), Some(bt)) => {
                self.same(at, "the loop binding", bt, item);
            }
            (None, _) => {
                let msg = format!("the items of {} are not a type in the table", self.show(st));
                self.report(Rule::BadTypeId, at, msg);
            }
            _ => {}
        }
    }

    fn change(&mut self, at: Node, place: &Place, op: ChangeOp, args: &[ExprId], dst: Option<LocalId>) {
        let pt = self.place_ty(place, at);
        let tys: Vec<Option<TypeId>> = args.iter().map(|a| self.tree(*a, at, false)).collect();
        let Some(pt) = pt else { return };
        let int = Want::AnyInt;
        // A `Bytes` takes the list functions with `u8` items (`[decide.bytes-lists]`).
        let u8t = self.find(&Ty::Int(crate::types::IntTy::U8));
        let pty = match (self.ty(pt), u8t) {
            (Some(Ty::Bytes), Some(u)) => Some(Ty::List { elem: u, max: None }),
            (t, _) => t.cloned(),
        };
        let (wants, item): (Vec<Want>, Option<TypeId>) = match (op, pty.as_ref()) {
            (ChangeOp::Push, Some(Ty::List { elem, .. })) => {
                // `push(<x>, …)` takes one item or more (the checker's `is_variadic`).
                ((0..args.len().max(1)).map(|_| Want::Ty(*elem)).collect(), None)
            }
            (ChangeOp::RemoveFirst | ChangeOp::RemoveLast, Some(Ty::List { elem, .. })) => (vec![], Some(*elem)),
            (ChangeOp::Truncate, Some(Ty::List { .. })) => (vec![int], None),
            (ChangeOp::SwapAt, Some(Ty::List { .. })) => (vec![int, Want::AnyInt], None),
            (ChangeOp::Insert, Some(Ty::List { elem, .. })) => (vec![int, Want::Ty(*elem)], None),
            (ChangeOp::Insert | ChangeOp::Remove, Some(Ty::Set { elem })) => (vec![Want::Ty(*elem)], None),
            (ChangeOp::Remove, Some(Ty::List { .. })) => (vec![int], None),
            (ChangeOp::Remove, Some(Ty::Map { key, .. })) => (vec![Want::Ty(*key)], None),
            (ChangeOp::Next, Some(Ty::Record { name, .. })) if name == "Rng" => {
                (vec![], self.find(&Ty::Float(crate::types::FloatTy::F64)))
            }
            _ => {
                let msg = format!("{} does not change a {}", op.name(), self.show(pt));
                self.report(Rule::BadOperand, at, msg);
                return;
            }
        };
        if wants.len() != args.len() {
            let msg = format!("{} takes {} arguments, got {}", op.name(), wants.len(), args.len());
            self.report(Rule::BadArity, at, msg);
        } else {
            for (w, t) in wants.iter().zip(&tys) {
                let Some(t) = t else { continue };
                match w {
                    Want::Ty(want) => {
                        self.same(at, "an argument", *t, *want);
                    }
                    Want::AnyInt => {
                        if !matches!(self.ty(*t), Some(Ty::Int(_))) {
                            let msg = format!("an index is an integer, not {}", self.show(*t));
                            self.report(Rule::BadOperand, at, msg);
                        }
                    }
                }
            }
        }
        if let Some(d) = dst {
            match (item, self.local_ty(d)) {
                (Some(item), Some(dt)) => {
                    self.same(at, "the destination", dt, item);
                }
                (None, _) => self.report(
                    Rule::BadOperand,
                    at,
                    format!("{} gives no item for a destination", op.name()),
                ),
                _ => {}
            }
            self.bind(d, at);
        }
    }

    fn switch(&mut self, at: Node, on: ExprId, arms: &[Arm], default: Option<BlockId>, work: &mut Vec<Work>) {
        enum Kind {
            /// A union, closure union or enum, and its case count.
            Tags(usize),
            Int(crate::types::IntTy),
            Char,
            Str,
            Other,
        }
        let on_ty = self.tree(on, at, false);
        let p: &'a Program = self.p;
        let kind = match on_ty.and_then(|t| p.types.get(t)) {
            Some(Ty::Union { cases, .. } | Ty::Closures { cases, .. }) => Kind::Tags(cases.len()),
            Some(Ty::Enum { members, .. }) => Kind::Tags(members.len()),
            Some(Ty::Int(i)) => Kind::Int(*i),
            Some(Ty::Char) => Kind::Char,
            Some(Ty::Str) => Kind::Str,
            _ => {
                if let Some(t) = on_ty {
                    let msg = format!("cannot switch on {}", self.show(t));
                    self.report(Rule::BadOperand, at, msg);
                }
                Kind::Other
            }
        };
        let cases = match on_ty.and_then(|t| p.types.get(t)) {
            Some(Ty::Union { cases, .. } | Ty::Closures { cases, .. }) => Some(cases.as_slice()),
            _ => None,
        };
        work.push(Work::Join);
        let mut seen: Vec<&Pat> = Vec::new();
        let mut covered = vec![false; if let Kind::Tags(n) = kind { n } else { 0 }];
        for arm in arms {
            if seen.contains(&&arm.pat) {
                self.report(Rule::DuplicateArm, at, format!("two arms match {:?}", arm.pat));
            }
            seen.push(&arm.pat);
            let bad = |w: &mut Self, why: String| w.report(Rule::BadPattern, at, why);
            match (&arm.pat, &kind) {
                (Pat::Tag(i), Kind::Tags(n)) => {
                    if (*i as usize) < *n {
                        covered[*i as usize] = true;
                        self.check_binds(at, arm, cases.and_then(|c| c.get(*i as usize)));
                    } else {
                        bad(self, format!("case {i}, and there are {n}"));
                    }
                }
                (Pat::Int(v), Kind::Int(i)) => {
                    if i.read(*v) < i.min() || i.read(*v) > i.max() {
                        bad(self, format!("{v} does not fit {}", i.name()));
                    }
                    self.check_binds(at, arm, None);
                }
                (Pat::Char(_), Kind::Char) | (Pat::Str(_), Kind::Str) => {
                    self.check_binds(at, arm, None);
                }
                (_, Kind::Other) => {}
                (pat, _) => bad(self, format!("{pat:?} does not fit the switched type")),
            }
            work.push(Work::ArmEnd);
            work.push(Work::Block(arm.body, arm.binds.clone()));
        }
        if let Some(d) = default {
            work.push(Work::ArmEnd);
            work.push(Work::Block(d, Vec::new()));
        }
        work.push(Work::Fork);
        let exhaustive = default.is_some()
            || matches!(kind, Kind::Tags(_)) && covered.iter().all(|c| *c)
            || matches!(kind, Kind::Other);
        if !exhaustive {
            let msg = match kind {
                Kind::Tags(_) => {
                    let missing: Vec<String> = covered
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| !**c)
                        .map(|(i, _)| i.to_string())
                        .collect();
                    format!("no arm for case {} and no default", missing.join(", "))
                }
                _ => "a switch on a value with no finite cases needs a default".to_string(),
            };
            self.report(Rule::NonExhaustive, at, msg);
        }
    }

    /// A union arm binds one local per field of its case, of the field's type; any other arm
    /// binds none.
    fn check_binds(&mut self, at: Node, arm: &Arm, case: Option<&'a crate::types::Case>) {
        let fields: &[crate::types::Field] = case.map(|c| c.fields.as_slice()).unwrap_or(&[]);
        if arm.binds.len() != fields.len() {
            let msg = format!(
                "arm binds {} locals, the case has {} fields",
                arm.binds.len(),
                fields.len()
            );
            self.report(Rule::BadPattern, at, msg);
            return;
        }
        for (l, f) in arm.binds.iter().zip(fields) {
            if let Some(lt) = self.local_ty(*l)
                && lt != f.ty
            {
                let msg = format!(
                    "field {} is {}, its binder is {}",
                    f.name,
                    self.show(f.ty),
                    self.show(lt)
                );
                self.report(Rule::BadPattern, at, msg);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn try_call(
        &mut self,
        at: Node,
        call: ExprId,
        ok: Option<LocalId>,
        on_ok: BlockId,
        err: LocalId,
        on_fail: BlockId,
        work: &mut Vec<Work>,
    ) {
        self.tree(call, at, true);
        let p: &'a Program = self.p;
        let callee = match self.f.expr(call).map(|e| &e.kind) {
            Some(ExprKind::Call { func, .. }) => p.funcs.get(func.index()),
            Some(_) => {
                self.report(Rule::BadTryCall, at, "the call of a TryCall is a Call".to_string());
                None
            }
            None => None,
        };
        if let Some(callee) = callee {
            match callee.fails {
                None => {
                    let msg = format!("{} cannot fail, so it needs no TryCall", callee.name);
                    self.report(Rule::BadTryCall, at, msg);
                }
                Some(fails) => {
                    if let Some(et) = self.local_ty(err)
                        && et != fails
                    {
                        let msg = format!("err is {}, the callee fails with {}", self.show(et), self.show(fails));
                        self.report(Rule::BadTryCall, at, msg);
                    }
                }
            }
            if let Some(ok) = ok {
                let unit = matches!(self.ty(callee.result), Some(Ty::Unit));
                match self.local_ty(ok) {
                    Some(_) if unit => {
                        self.report(Rule::BadTryCall, at, "a unit result has no value for ok".to_string())
                    }
                    Some(ot) if ot != callee.result => {
                        let msg = format!("ok is {}, the callee gives {}", self.show(ot), self.show(callee.result));
                        self.report(Rule::BadTryCall, at, msg);
                    }
                    _ => {}
                }
            }
        }
        // `err` is in scope in `on_fail`. `ok` is in scope in `on_ok`, and after the statement
        // too when `on_fail` leaves: then there is no path to the next statement without a value.
        work.push(Work::Join);
        work.push(Work::ArmEnd);
        if self.block_diverges(on_fail) && ok.is_some() {
            work.push(Work::Block(on_ok, Vec::new()));
            if let Some(ok) = ok {
                work.push(Work::BindOuter(ok));
            }
        } else {
            work.push(Work::Block(on_ok, ok.into_iter().collect()));
        }
        work.push(Work::ArmEnd);
        work.push(Work::Block(on_fail, vec![err]));
        work.push(Work::Fork);
    }

    /// The integer-or-float scalar a vector's components are.
    pub(super) fn scalar_of(&self, of: FloatTy) -> Option<TypeId> {
        self.find(&Ty::Float(of))
    }
}
