//! Expression rules. Each expression carries its type and so do its children, so a node is
//! checked from its own fields and its children's declared types: the walk needs no recursion and
//! no result passed upward.

use super::func::Walk;
use super::table::value_matches;
use super::{Node, Rule};
use crate::ir::*;
use crate::types::{FloatTy, IntTy, Ty, TypeId};

impl<'a> Walk<'a> {
    /// Checks the expression tree under `root` and returns the root's type. `failing_ok` says the
    /// root may be a call of a failing function (the `call` of a `TryCall`); no other node may.
    pub(super) fn tree(&mut self, root: ExprId, at: Node, failing_ok: bool) -> Option<TypeId> {
        let f = self.f;
        let root_ty = f.expr(root).map(|e| e.ty);
        let mut stack = vec![(root, failing_ok)];
        while let Some((id, ok)) = stack.pop() {
            let Some(e) = f.expr(id) else {
                self.report(Rule::BadId, at, format!("expression e{} does not exist", id.0));
                continue;
            };
            if std::mem::replace(&mut self.seen_expr[id.index()], true) {
                self.report(
                    Rule::SharedNode,
                    Node::Expr(id),
                    format!("expression e{} has two parents", id.0),
                );
                continue;
            }
            self.check_span(Node::Expr(id), e.span);
            self.expr(id, e, ok);
            let kids = e.kind.children();
            for c in &kids {
                if let Some(ct) = self.child_ty(*c)
                    && matches!(self.ty(ct), Some(Ty::Unit))
                {
                    self.report(
                        Rule::UnitMisused,
                        Node::Expr(*c),
                        "a unit call is not a value, so it is no operand".to_string(),
                    );
                }
            }
            stack.extend(kids.into_iter().rev().map(|c| (c, false)));
        }
        root_ty
    }

    fn child_ty(&self, c: ExprId) -> Option<TypeId> {
        self.f.expr(c).map(|e| e.ty)
    }

    /// The child's type is the scalar `want`.
    fn expect_scalar(&mut self, at: Node, what: &str, c: ExprId, want: Ty) {
        let Some(got) = self.child_ty(c) else { return };
        match self.find(&want) {
            Some(w) => {
                self.same(at, what, got, w);
            }
            None => {
                let msg = format!("{what}: {want:?} is not in the type table");
                self.report(Rule::BadTypeId, at, msg);
            }
        }
    }

    fn arity(&mut self, at: Node, what: &str, got: usize, want: usize) -> bool {
        if got == want {
            return true;
        }
        self.report(Rule::BadArity, at, format!("{what}: {got} given, {want} expected"));
        false
    }

    /// Each child has the type of the field or item at the same position.
    fn expect_all(&mut self, at: Node, what: &str, children: &[ExprId], want: &[TypeId]) {
        if !self.arity(at, what, children.len(), want.len()) {
            return;
        }
        for (i, (c, w)) in children.iter().zip(want).enumerate() {
            if let Some(got) = self.child_ty(*c) {
                self.same(at, &format!("{what} {i}"), got, *w);
            }
        }
    }

    fn expr(&mut self, id: ExprId, e: &'a Expr, failing_ok: bool) {
        let at = Node::Expr(id);
        let t = e.ty;
        if self.ty(t).is_none() {
            let msg = format!("type t{} is not in the table", t.0);
            self.report(Rule::BadTypeId, at, msg);
            return;
        }
        let ty = self.ty(t);
        match &e.kind {
            ExprKind::Lit(v) => {
                if let Err(why) = value_matches(&self.p.types, v, t) {
                    self.report(Rule::BadLiteral, at, why);
                }
            }
            ExprKind::Const(c) => match self.p.consts.get(c.index()) {
                None => self.report(Rule::BadId, at, format!("constant c{} does not exist", c.0)),
                Some(k) => {
                    self.same(at, "the constant", k.ty, t);
                }
            },
            ExprKind::Local(l) => {
                if self.use_local(*l, at)
                    && let Some(lt) = self.local_ty(*l)
                {
                    self.same(at, "the local", lt, t);
                }
            }
            ExprKind::Read(place) => {
                if let Some(pt) = self.place_ty(place, at) {
                    self.same(at, "the place", pt, t);
                }
            }
            ExprKind::KeyMissing { place, key } => {
                self.result_is(at, t, Ty::Bool);
                if let Some(pt) = self.place_ty(place, at) {
                    match self.ty(pt) {
                        Some(Ty::Map { key: kt, .. }) => {
                            let kt = *kt;
                            if self.use_local(*key, at)
                                && let Some(lt) = self.local_ty(*key)
                            {
                                self.same(at, "the key", lt, kt);
                            }
                        }
                        _ => {
                            let msg = format!("key-missing asks a map, not {}", self.show(pt));
                            self.report(Rule::BadOperand, at, msg);
                        }
                    }
                }
            }
            ExprKind::Int { op, ity, a, b } => self.int_op(at, t, *op, *ity, *a, *b),
            ExprKind::Float { op, fty, a, b } => {
                if op.is_unary() == b.is_some() {
                    let msg = format!("{} takes {} operand(s)", op.name(), 2 - op.is_unary() as usize);
                    self.report(Rule::BadArity, at, msg);
                }
                self.expect_scalar(at, "the operand", *a, Ty::Float(*fty));
                if let Some(b) = b {
                    self.expect_scalar(at, "the second operand", *b, Ty::Float(*fty));
                }
                self.result_is(at, t, Ty::Float(*fty));
            }
            ExprKind::Vector { op, vty, args } => self.vector_op(at, t, *op, *vty, args),
            ExprKind::Cmp { op, a, b } => {
                if matches!(op, CmpOp::Eq | CmpOp::Ne) {
                    self.report(
                        Rule::BadOperand,
                        at,
                        "Cmp orders; use Eq or Ne to test equality".to_string(),
                    );
                }
                if let (Some(ta), Some(tb)) = (self.child_ty(*a), self.child_ty(*b)) {
                    self.same(at, "the second operand", tb, ta);
                    if !matches!(self.ty(ta), Some(Ty::Int(_) | Ty::Float(_) | Ty::Char | Ty::Str)) {
                        let msg = format!("{} has no order", self.show(ta));
                        self.report(Rule::BadOperand, at, msg);
                    }
                }
                self.result_is(at, t, Ty::Bool);
            }
            ExprKind::CmpNum { a, b, .. } => {
                for c in [a, b] {
                    if let Some(tc) = self.child_ty(*c)
                        && !matches!(self.ty(tc), Some(Ty::Int(_) | Ty::Float(_)))
                    {
                        let msg = format!("{} is not a number", self.show(tc));
                        self.report(Rule::BadOperand, at, msg);
                    }
                }
                self.result_is(at, t, Ty::Bool);
            }
            ExprKind::Eq(a, b) | ExprKind::Ne(a, b) => {
                if let (Some(ta), Some(tb)) = (self.child_ty(*a), self.child_ty(*b)) {
                    self.same(at, "the second operand", tb, ta);
                }
                self.result_is(at, t, Ty::Bool);
            }
            ExprKind::And(a, b) | ExprKind::Or(a, b) => {
                self.expect_scalar(at, "the operand", *a, Ty::Bool);
                self.expect_scalar(at, "the second operand", *b, Ty::Bool);
                self.result_is(at, t, Ty::Bool);
            }
            ExprKind::Not(a) => {
                self.expect_scalar(at, "the operand", *a, Ty::Bool);
                self.result_is(at, t, Ty::Bool);
            }
            ExprKind::Select { cond, a, b } => {
                self.expect_scalar(at, "the condition", *cond, Ty::Bool);
                for c in [a, b] {
                    if let Some(tc) = self.child_ty(*c) {
                        self.same(at, "an arm", tc, t);
                    }
                }
            }
            ExprKind::Convert { kind, a } => {
                if let Some(from) = self.child_ty(*a) {
                    self.convert(at, *kind, from, t);
                }
            }
            ExprKind::Wrap(a) => match ty {
                Some(Ty::Opt(inner)) => {
                    if let Some(ta) = self.child_ty(*a) {
                        self.same(at, "the wrapped value", ta, *inner);
                    }
                }
                _ => self.not_a(at, "Wrap", "an optional", t),
            },
            ExprKind::None => {
                if !matches!(ty, Some(Ty::Opt(_))) {
                    self.not_a(at, "None", "an optional", t);
                }
            }
            ExprKind::IsNone(a) => {
                self.expect_opt(at, *a);
                self.result_is(at, t, Ty::Bool);
            }
            ExprKind::Unwrap(a) => {
                if let Some(inner) = self.expect_opt(at, *a) {
                    self.same(at, "the opened value", t, inner);
                }
            }
            ExprKind::Make { fields } => match ty {
                Some(Ty::Record { fields: fs, .. }) => {
                    let want: Vec<TypeId> = fs.iter().map(|f| f.ty).collect();
                    self.expect_all(at, "field", fields, &want);
                }
                _ => self.not_a(at, "Make", "a record", t),
            },
            ExprKind::MakeCase { case, fields } => match ty {
                Some(Ty::Union { cases, .. } | Ty::Closures { cases, .. }) => match cases.get(*case as usize) {
                    None => {
                        let msg = format!("case {case}, and {} has {}", self.show(t), cases.len());
                        self.report(Rule::BadIndex, at, msg);
                    }
                    Some(c) => {
                        let want: Vec<TypeId> = c.fields.iter().map(|f| f.ty).collect();
                        self.expect_all(at, "field", fields, &want);
                    }
                },
                _ => self.not_a(at, "MakeCase", "a union", t),
            },
            ExprKind::Member(i) => match ty {
                Some(Ty::Enum { members, .. }) => {
                    if *i as usize >= members.len() {
                        let msg = format!("member {i}, and {} has {}", self.show(t), members.len());
                        self.report(Rule::BadIndex, at, msg);
                    }
                }
                _ => self.not_a(at, "Member", "an enum", t),
            },
            ExprKind::MakeTuple(items) => match ty {
                Some(Ty::Tuple(ts)) => self.expect_all(at, "item", items, ts),
                _ => self.not_a(at, "MakeTuple", "a tuple", t),
            },
            ExprKind::MakeVec(items) => match ty {
                Some(Ty::Vec(v)) => {
                    if self.arity(at, "components", items.len(), v.n as usize) {
                        for c in items {
                            self.expect_scalar(at, "a component", *c, Ty::Float(v.of));
                        }
                    }
                }
                _ => self.not_a(at, "MakeVec", "a vector", t),
            },
            ExprKind::MakeList(items) => match ty {
                Some(Ty::List { elem, max }) => {
                    if let Some(m) = max
                        && items.len() > *m as usize
                    {
                        let msg = format!("{} items in a list of max {m}", items.len());
                        self.report(Rule::BadArity, at, msg);
                    }
                    for c in items {
                        if let Some(tc) = self.child_ty(*c) {
                            self.same(at, "an item", tc, *elem);
                        }
                    }
                }
                _ => self.not_a(at, "MakeList", "a list", t),
            },
            ExprKind::MakeSet(items) => match ty {
                Some(Ty::Set { elem }) => {
                    for c in items {
                        if let Some(tc) = self.child_ty(*c) {
                            self.same(at, "an item", tc, *elem);
                        }
                    }
                }
                _ => self.not_a(at, "MakeSet", "a set", t),
            },
            ExprKind::MakeMap(entries) => match ty {
                Some(Ty::Map { key, val }) => {
                    for (k, v) in entries {
                        if let Some(tk) = self.child_ty(*k) {
                            self.same(at, "a key", tk, *key);
                        }
                        if let Some(tv) = self.child_ty(*v) {
                            self.same(at, "a value", tv, *val);
                        }
                    }
                }
                _ => self.not_a(at, "MakeMap", "a map", t),
            },
            ExprKind::Field(a, i) => self.part(at, *a, *i, t, "Field"),
            ExprKind::Item(a, i) => self.part(at, *a, *i, t, "Item"),
            ExprKind::Comp(a, i) => self.part(at, *a, *i, t, "Comp"),
            ExprKind::Index(a, i) => self.index(at, *a, *i, t),
            ExprKind::IsCase(a, case) => {
                if let Some(ta) = self.child_ty(*a) {
                    match self.ty(ta) {
                        Some(Ty::Union { cases, .. } | Ty::Closures { cases, .. }) => {
                            if *case as usize >= cases.len() {
                                let msg = format!("case {case}, and {} has {}", self.show(ta), cases.len());
                                self.report(Rule::BadIndex, at, msg);
                            }
                        }
                        _ => self.not_a(at, "IsCase", "a union", ta),
                    }
                }
                self.result_is(at, t, Ty::Bool);
            }
            ExprKind::Retype(a) => self.retype(at, *a, t),
            ExprKind::Call { func, args } => self.call(at, t, *func, args, failing_ok),
            ExprKind::Prim { op, args } => {
                let tys: Vec<TypeId> = args.iter().filter_map(|a| self.child_ty(*a)).collect();
                if let Some(sigs) = self.sigs
                    && tys.len() == args.len()
                    && let Err(why) = sigs.check(&op.0, &tys, t, &self.p.types)
                {
                    self.report(Rule::TypeMismatch, at, format!("primitive {}: {why}", op.0));
                }
            }
        }
    }

    fn result_is(&mut self, at: Node, got: TypeId, want: Ty) {
        match self.find(&want) {
            Some(w) => {
                self.same(at, "the result", got, w);
            }
            None => {
                let msg = format!("the result: {want:?} is not in the type table");
                self.report(Rule::BadTypeId, at, msg);
            }
        }
    }

    fn not_a(&mut self, at: Node, node: &str, what: &str, got: TypeId) {
        let msg = format!("{node} makes {what}, not {}", self.show(got));
        self.report(Rule::BadOperand, at, msg);
    }

    fn expect_opt(&mut self, at: Node, a: ExprId) -> Option<TypeId> {
        let ta = self.child_ty(a)?;
        match self.ty(ta) {
            Some(Ty::Opt(inner)) => Some(*inner),
            _ => {
                let msg = format!("{} is not an optional", self.show(ta));
                self.report(Rule::BadOperand, at, msg);
                None
            }
        }
    }

    fn int_op(&mut self, at: Node, t: TypeId, op: IntOp, ity: IntTy, a: ExprId, b: Option<ExprId>) {
        if op.is_unary() == b.is_some() {
            let msg = format!("{} takes {} operand(s)", op.name(), if op.is_unary() { 1 } else { 2 });
            self.report(Rule::BadArity, at, msg);
        }
        self.expect_scalar(at, "the operand", a, Ty::Int(ity));
        if let Some(b) = b {
            if op.is_shift() {
                // A shift count may be any integer width; it is masked to the width.
                if let Some(tb) = self.child_ty(b)
                    && !matches!(self.ty(tb), Some(Ty::Int(_)))
                {
                    let msg = format!("a shift count is an integer, not {}", self.show(tb));
                    self.report(Rule::BadOperand, at, msg);
                }
            } else {
                self.expect_scalar(at, "the second operand", b, Ty::Int(ity));
            }
        }
        self.result_is(at, t, Ty::Int(ity));
    }

    fn vector_op(&mut self, at: Node, t: TypeId, op: VecOp, vty: crate::types::VecTy, args: &[ExprId]) {
        if !(2..=4).contains(&vty.n) {
            let msg = format!("a vector has 2 to 4 components, not {}", vty.n);
            self.report(Rule::BadOperand, at, msg);
            return;
        }
        if !self.arity(at, op.name(), args.len(), op.arity()) {
            return;
        }
        let (Some(vec), Some(scalar)) = (self.find(&Ty::Vec(vty)), self.scalar_of(vty.of)) else {
            self.report(
                Rule::BadTypeId,
                at,
                "the vector type or its scalar is not in the table".to_string(),
            );
            return;
        };
        let want: Vec<TypeId> = match op {
            VecOp::Add | VecOp::Sub | VecOp::Mul | VecOp::Div | VecOp::Dot => vec![vec, vec],
            VecOp::Neg | VecOp::Length | VecOp::Normalize => vec![vec],
            VecOp::ScaleMul | VecOp::ScaleDiv => vec![vec, scalar],
            VecOp::Mix => vec![vec, vec, scalar],
            VecOp::Cross => {
                if vty.n != 3 {
                    self.report(Rule::BadOperand, at, "cross is defined on three components".to_string());
                }
                vec![vec, vec]
            }
        };
        self.expect_all(at, "operand", args, &want);
        let result = match op {
            VecOp::Dot | VecOp::Length => scalar,
            _ => vec,
        };
        self.same(at, "the result", t, result);
    }

    fn convert(&mut self, at: Node, kind: ConvKind, from: TypeId, to: TypeId) {
        let (f, g) = (self.ty(from), self.ty(to));
        let ok = match (kind, f, g) {
            (ConvKind::Widen, Some(Ty::Int(a)), Some(Ty::Int(b))) => a.fits_in(*b),
            (ConvKind::Widen, Some(Ty::Int(_)), Some(Ty::Float(FloatTy::F64))) => true,
            (ConvKind::Checked, Some(Ty::Int(_) | Ty::Float(_)), Some(Ty::Int(_))) => true,
            (ConvKind::Round, Some(Ty::Float(FloatTy::F64)), Some(Ty::Float(FloatTy::F32))) => true,
            (ConvKind::ExactFloat, Some(Ty::Float(FloatTy::F32)), Some(Ty::Float(FloatTy::F64))) => true,
            _ => false,
        };
        if !ok {
            let msg = format!(
                "{} cannot convert {} to {}",
                kind.name(),
                self.show(from),
                self.show(to)
            );
            self.report(Rule::BadOperand, at, msg);
        }
    }

    /// `Field`, `Item` and `Comp`: a part of a record, tuple or vector.
    fn part(&mut self, at: Node, a: ExprId, i: u32, t: TypeId, node: &str) {
        let Some(ta) = self.child_ty(a) else { return };
        let (want, count) = match (node, self.ty(ta)) {
            ("Field", Some(Ty::Record { fields, .. })) => (fields.get(i as usize).map(|f| f.ty), fields.len()),
            ("Item", Some(Ty::Tuple(items))) => (items.get(i as usize).copied(), items.len()),
            ("Comp", Some(Ty::Vec(v))) => (self.scalar_of(v.of), v.n as usize),
            _ => {
                let msg = format!("{node} of {}", self.show(ta));
                self.report(Rule::BadOperand, at, msg);
                return;
            }
        };
        if i as usize >= count {
            let msg = format!("{node} {i}, and {} has {count}", self.show(ta));
            self.report(Rule::BadIndex, at, msg);
        } else if let Some(want) = want {
            self.same(at, "the part", t, want);
        }
    }

    fn index(&mut self, at: Node, a: ExprId, i: ExprId, t: TypeId) {
        if let Some(ti) = self.child_ty(i)
            && !matches!(self.ty(ti), Some(Ty::Int(_)))
        {
            let msg = format!("an index is an integer, not {}", self.show(ti));
            self.report(Rule::BadOperand, at, msg);
        }
        let Some(ta) = self.child_ty(a) else { return };
        let want = match self.ty(ta) {
            Some(Ty::List { elem, .. }) => Some(*elem),
            Some(Ty::Bytes) => self.find(&Ty::Int(IntTy::U8)),
            Some(Ty::Vec(v)) => self.scalar_of(v.of),
            _ => {
                let msg = format!("{} has no index", self.show(ta));
                self.report(Rule::BadOperand, at, msg);
                return;
            }
        };
        if let Some(want) = want {
            self.same(at, "the element", t, want);
        }
    }

    fn retype(&mut self, at: Node, a: ExprId, t: TypeId) {
        let Some(ta) = self.child_ty(a) else { return };
        match (self.ty(ta), self.ty(t)) {
            (Some(Ty::List { elem: e1, max: m1 }), Some(Ty::List { elem: e2, max: m2 })) => {
                if e1 != e2 {
                    let msg = format!("Retype changes the item type, {} to {}", self.show(ta), self.show(t));
                    self.report(Rule::TypeMismatch, at, msg);
                    return;
                }
                let wider = match (m1, m2) {
                    (_, None) => true,
                    (None, Some(_)) => false,
                    (Some(n), Some(m)) => m >= n,
                };
                if !wider {
                    let msg = format!("Retype from {} to {} narrows the max", self.show(ta), self.show(t));
                    self.report(Rule::RetypeNotWider, at, msg);
                }
            }
            _ => {
                let msg = format!("Retype from {} to {}: both must be lists", self.show(ta), self.show(t));
                self.report(Rule::BadOperand, at, msg);
            }
        }
    }

    fn call(&mut self, at: Node, t: TypeId, func: FuncId, args: &[Arg], failing_ok: bool) {
        let p: &'a Program = self.p;
        let Some(callee) = p.funcs.get(func.index()) else {
            let msg = format!("function f{} does not exist", func.0);
            self.report(Rule::BadId, at, msg);
            return;
        };
        if callee.fails.is_some() && !failing_ok {
            let msg = format!("{} can fail, so its call stands only in a TryCall", callee.name);
            self.report(Rule::FailingCallOutsideTryCall, at, msg);
        }
        self.same(at, "the call", t, callee.result);
        if !self.arity(at, "arguments", args.len(), callee.params.len()) {
            return;
        }
        for (i, (arg, param)) in args.iter().zip(&callee.params).enumerate() {
            let Some(want) = callee.local(param.local).map(|l| l.ty) else {
                continue;
            };
            match (arg, param.mode) {
                (Arg::Value(e), ParamMode::Value) => {
                    if let Some(got) = self.child_ty(*e) {
                        self.same(at, &format!("argument {i}"), got, want);
                    }
                }
                (Arg::Place(place), ParamMode::Inout) => {
                    if let Some(got) = self.place_ty(place, at) {
                        self.same(at, &format!("inout argument {i}"), got, want);
                    }
                }
                _ => {
                    let msg = format!("argument {i} is a value where an inout place goes, or the reverse");
                    self.report(Rule::TypeMismatch, at, msg);
                }
            }
        }
    }

    /// The type a place holds, after every step; each local the place names must be in scope.
    pub(super) fn place_ty(&mut self, place: &Place, at: Node) -> Option<TypeId> {
        self.place_ty_of(place, at, false)
    }

    /// `place_ty`; `plain_store` says the place is the target of a plain `Set`, whose last step may
    /// be an entry with no default (the store overwrites it; every other use reads the entry).
    pub(super) fn place_ty_of(&mut self, place: &Place, at: Node, plain_store: bool) -> Option<TypeId> {
        let mut ok = true;
        for l in place.locals() {
            // An entry's default is read only when the key is missing, so it may be a `Declare`d
            // local that the missing arm sets: it must exist and be in scope, not be set.
            let is_default = place
                .path
                .iter()
                .any(|s| matches!(s, Step::Entry { default: Some(d), .. } if *d == l));
            let was = self.assigned.get(l.index()).copied();
            if is_default && let Some(slot) = self.assigned.get_mut(l.index()) {
                *slot = true;
            }
            ok &= self.use_local(l, at);
            if is_default && let (Some(slot), Some(w)) = (self.assigned.get_mut(l.index()), was) {
                *slot = w;
            }
        }
        if !ok {
            return None;
        }
        let mut t = self.local_ty(place.local)?;
        let last = place.path.len().saturating_sub(1);
        for (i, step) in place.path.iter().enumerate() {
            let next = match (step, self.ty(t)) {
                (Step::Field(i), Some(Ty::Record { fields, .. })) => fields.get(*i as usize).map(|f| f.ty),
                (Step::Item(i), Some(Ty::Tuple(items))) => items.get(*i as usize).copied(),
                (Step::Comp(i), Some(Ty::Vec(v))) => {
                    if (*i as usize) < v.n as usize {
                        self.scalar_of(v.of)
                    } else {
                        None
                    }
                }
                (Step::Index(l), Some(Ty::List { elem, .. })) => {
                    self.expect_int_local(at, *l);
                    Some(*elem)
                }
                (Step::Index(l), Some(Ty::Bytes)) => {
                    self.expect_int_local(at, *l);
                    self.find(&Ty::Int(IntTy::U8))
                }
                (Step::Unwrap, Some(Ty::Opt(inner))) => Some(*inner),
                (Step::Entry { key, default }, Some(Ty::Map { key: kt, val })) => {
                    let key_ok = self.local_ty(*key).is_none_or(|lt| lt == *kt);
                    let default_ok = match default {
                        Some(d) => self.local_ty(*d).is_none_or(|lt| lt == *val),
                        None => plain_store && i == last,
                    };
                    (key_ok && default_ok).then_some(*val)
                }
                _ => None,
            };
            match next {
                Some(n) => t = n,
                None => {
                    let msg = format!("step {step:?} does not fit {}", self.show(t));
                    self.report(Rule::BadPlace, at, msg);
                    return None;
                }
            }
        }
        Some(t)
    }

    fn expect_int_local(&mut self, at: Node, l: LocalId) {
        if let Some(lt) = self.local_ty(l)
            && !matches!(self.ty(lt), Some(Ty::Int(_)))
        {
            let msg = format!("an index is an integer, not {}", self.show(lt));
            self.report(Rule::BadPlace, at, msg);
        }
    }
}
