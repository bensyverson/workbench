//! Expressions: `start_expr` pushes an expression's operands to evaluate (a leaf is computed at
//! once) and `finish_expr` pops their values and computes it. `&&`, `||` and `select` are lazy:
//! they evaluate their condition and then only the operand they need.

use super::{Interp, NodeRef, Task, Tracer};
use crate::ir::*;
use crate::types::{FloatTy, IntTy, Ty, VecTy};
use bench_rt::num;
use bench_rt::{CoreCx, CoreHost, Key, R, Rec, TrapKind, Val, val_cmp, val_eq};
use bench_syntax::ast::BinaryOp;
use std::cmp::Ordering;
use std::rc::Rc;
use wb_base::OrderedMap;

#[derive(Clone, Copy)]
pub(super) enum Lazy {
    And,
    Or,
    Select,
}

impl<T: Tracer> Interp<'_, T> {
    fn expr_of<'f>(&self, f: &'f Function, e: ExprId) -> R<&'f Expr> {
        f.exprs.get(e.index()).ok_or_else(|| self.internal_here())
    }

    /// Pushes the value of a finished expression.
    fn done(&mut self, e: ExprId, ex: &Expr, v: Val, touched: &[LocalId]) {
        if T::ENABLED {
            self.trace(NodeRef::Expr(e), ex.span, touched, Some(&v));
        }
        self.vals.push(v);
    }

    pub(super) fn pop_n(&mut self, n: usize) -> R<Vec<Val>> {
        match self.vals.len().checked_sub(n) {
            Some(at) => Ok(self.vals.split_off(at)),
            None => Err(self.internal_here()),
        }
    }

    pub(super) fn start_expr(&mut self, f: &Function, e: ExprId) -> R<()> {
        let ex = self.expr_of(f, e)?;
        self.here = ex.span;
        let func = self.frame()?.func;
        match &ex.kind {
            ExprKind::Lit(_) => {
                let v = self
                    .lits
                    .get(func.index())
                    .and_then(|l| l.get(e.index()))
                    .ok_or_else(|| self.internal_here())?
                    .clone();
                self.done(e, ex, v, &[]);
            }
            ExprKind::Const(c) => {
                let v = self.consts.get(c.index()).ok_or_else(|| self.internal_here())?.clone();
                self.done(e, ex, v, &[]);
            }
            ExprKind::Local(l) => {
                let v = self.local(*l)?.clone();
                self.done(e, ex, v, &[*l]);
            }
            ExprKind::Read(place) => {
                let v = self.place_read(place)?;
                self.done(e, ex, v, &[place.local]);
            }
            ExprKind::KeyMissing { place, key } => {
                let m = self.place_key_missing(place, *key)?;
                self.done(e, ex, Val::Bool(m), &[place.local]);
            }
            ExprKind::None => self.done(e, ex, Val::None, &[]),
            ExprKind::Member(i) => {
                let Some(Ty::Enum { decl, .. }) = self.prog.types.get(ex.ty) else {
                    return Err(self.internal_here());
                };
                self.done(e, ex, Val::Enum(*decl, *i), &[]);
            }
            ExprKind::And(a, _) => {
                self.tasks.push(Task::AndRhs(e));
                self.tasks.push(Task::Expr(*a));
            }
            ExprKind::Or(a, _) => {
                self.tasks.push(Task::OrRhs(e));
                self.tasks.push(Task::Expr(*a));
            }
            ExprKind::Select { cond, .. } => {
                self.tasks.push(Task::SelectArm(e));
                self.tasks.push(Task::Expr(*cond));
            }
            kind => {
                self.tasks.push(Task::Fin(e));
                self.push_operands(kind);
            }
        }
        Ok(())
    }

    /// Pushes the operands so the first is evaluated first (the last is pushed first).
    fn push_operands(&mut self, kind: &ExprKind) {
        use ExprKind::*;
        let t = &mut self.tasks;
        match kind {
            Int { a, b, .. } | Float { a, b, .. } => {
                t.extend(b.iter().map(|b| Task::Expr(*b)));
                t.push(Task::Expr(*a));
            }
            Vector { args, .. } | Prim { args, .. } => t.extend(args.iter().rev().map(|a| Task::Expr(*a))),
            Cmp { a, b, .. } | Eq(a, b) | Ne(a, b) | Index(a, b) => {
                t.push(Task::Expr(*b));
                t.push(Task::Expr(*a));
            }
            Not(a)
            | Wrap(a)
            | Clamp { a, .. }
            | RangeConvert { a, .. }
            | IsNone(a)
            | Unwrap(a)
            | Retype(a)
            | Convert { a, .. } => t.push(Task::Expr(*a)),
            Field(a, _) | Item(a, _) | Comp(a, _) | IsCase(a, _) => t.push(Task::Expr(*a)),
            Make { fields } | MakeCase { fields, .. } => t.extend(fields.iter().rev().map(|a| Task::Expr(*a))),
            MakeTuple(xs) | MakeVec(xs) | MakeList(xs) | MakeSet(xs) => {
                t.extend(xs.iter().rev().map(|a| Task::Expr(*a)))
            }
            MakeMap(entries) => {
                for (k, v) in entries.iter().rev() {
                    t.push(Task::Expr(*v));
                    t.push(Task::Expr(*k));
                }
            }
            Call { args, .. } => {
                for a in args.iter().rev() {
                    if let Arg::Value(x) = a {
                        t.push(Task::Expr(*x));
                    }
                }
            }
            Lit(_) | Const(_) | Local(_) | Read(_) | KeyMissing { .. } | None | Member(_) => {}
            And(..) | Or(..) | Select { .. } => {}
        }
    }

    pub(super) fn lazy_expr(&mut self, f: &Function, e: ExprId, which: Lazy) -> R<()> {
        let ex = self.expr_of(f, e)?;
        self.here = ex.span;
        let a = self.pop()?.as_bool();
        match (which, &ex.kind) {
            (Lazy::And, ExprKind::And(_, b)) => {
                if a {
                    self.tasks.push(Task::Expr(*b));
                } else {
                    self.done(e, ex, Val::Bool(false), &[]);
                }
            }
            (Lazy::Or, ExprKind::Or(_, b)) => {
                if a {
                    self.done(e, ex, Val::Bool(true), &[]);
                } else {
                    self.tasks.push(Task::Expr(*b));
                }
            }
            (Lazy::Select, ExprKind::Select { a: x, b: y, .. }) => {
                self.tasks.push(Task::Expr(if a { *x } else { *y }));
            }
            _ => return Err(self.internal_here()),
        }
        Ok(())
    }

    pub(super) fn finish_expr(&mut self, f: &Function, e: ExprId) -> R<()> {
        let ex = self.expr_of(f, e)?;
        self.here = ex.span;
        let v = match &ex.kind {
            ExprKind::Int { op, ity, b, .. } => {
                let bv = if b.is_some() { Some(self.pop()?) } else { None };
                let a = self.pop()?;
                self.int_op(*op, *ity, &a, bv.as_ref())?
            }
            ExprKind::Float { op, fty, b, .. } => {
                let bv = if b.is_some() { Some(self.pop()?) } else { None };
                let a = self.pop()?.as_f64();
                let r = match (op, &bv) {
                    (FloatOp::Neg, _) => -a,
                    (_, Some(b)) => num::float_binop(float_binary(*op), *fty == FloatTy::F32, a, b.as_f64()),
                    _ => return Err(self.internal_here()),
                };
                Val::F64(r)
            }
            ExprKind::Vector { op, vty, args } => {
                let xs = self.pop_n(args.len())?;
                self.vec_op(*op, *vty, xs)?
            }
            ExprKind::Cmp { op, a: ea, .. } => {
                let b = self.pop()?;
                let a = self.pop()?;
                let unsigned64 = matches!(self.prog.types.get(self.expr_of(f, *ea)?.ty), Some(Ty::Int(IntTy::U64)));
                // `[num.ieee]`: `!=` is the negation of `==`, so a NaN is unequal to everything.
                let ne = *op == CmpOp::Ne;
                let want: &[Ordering] = match op {
                    CmpOp::Lt => &[Ordering::Less],
                    CmpOp::Le => &[Ordering::Less, Ordering::Equal],
                    CmpOp::Gt => &[Ordering::Greater],
                    CmpOp::Ge => &[Ordering::Greater, Ordering::Equal],
                    CmpOp::Eq => &[Ordering::Equal],
                    CmpOp::Ne => &[],
                };
                let got = match (&a, &b) {
                    // A `u64` is held as its bits, so it orders as unsigned.
                    (Val::Int(x), Val::Int(y)) if unsigned64 => Some((*x as u64).cmp(&(*y as u64))),
                    _ => val_cmp(&a, &b),
                };
                Val::Bool(if ne {
                    got != Some(Ordering::Equal)
                } else {
                    got.is_some_and(|o| want.contains(&o))
                })
            }
            ExprKind::Eq(..) => {
                let b = self.pop()?;
                Val::Bool(val_eq(&self.pop()?, &b))
            }
            ExprKind::Ne(..) => {
                let b = self.pop()?;
                Val::Bool(!val_eq(&self.pop()?, &b))
            }
            ExprKind::Not(_) => Val::Bool(!self.pop()?.as_bool()),
            ExprKind::Convert { kind, a: ea } => {
                let a = self.pop()?;
                let from = self.expr_of(f, *ea)?.ty;
                self.convert(*kind, from, ex.ty, a)?
            }
            ExprKind::Wrap(_) | ExprKind::Retype(_) => self.pop()?,
            ExprKind::Clamp { lo, hi, .. } => match self.pop()? {
                Val::Int(i) => Val::Int((i as f64).clamp(*lo, *hi) as i64),
                v => {
                    let x = v.as_f64();
                    Val::F64(if x.is_nan() { *lo } else { x.clamp(*lo, *hi) })
                }
            },
            // `<Alias>(<x>)`: bench-eval's range conversion — the operand widened to `f64` read
            // by its own type's signedness (`[num.wide]`: a `u64` past `i64::MAX` is a large
            // positive; the widening itself never traps, `[decide.range-conversion]` traps only
            // out of range), the bounds compared (a `nan` fails both and so traps), an integer
            // base also whole, and an `f32` base rounded to `f32` (`[range.type]`).
            ExprKind::RangeConvert { a, lo, hi } => {
                let v = self.pop()?;
                let from = self.expr_of(f, *a)?.ty;
                let x = match (self.prog.types.get(from), &v) {
                    (Some(Ty::Int(i)), Val::Int(k)) => num::int_to_f64_rounded(super::convert::check_int(*i), *k),
                    _ => v.as_f64(),
                };
                let int = matches!(self.prog.types.get(ex.ty), Some(Ty::Int(_)));
                let f32_base = matches!(self.prog.types.get(ex.ty), Some(Ty::Float(FloatTy::F32)));
                if !(x >= *lo && x <= *hi) || (int && x.fract() != 0.0) {
                    return Err(self.trap(TrapKind::Conversion));
                }
                if int {
                    Val::Int(x as i64)
                } else if f32_base {
                    Val::F64(num::f32r(x))
                } else {
                    Val::F64(x)
                }
            }
            ExprKind::IsNone(_) => Val::Bool(matches!(self.pop()?, Val::None)),
            ExprKind::Unwrap(_) => match self.pop()? {
                Val::None => return Err(self.internal_here()),
                v => v,
            },
            ExprKind::Make { fields } => {
                let Some(Ty::Record { decl, .. }) = self.prog.types.get(ex.ty) else {
                    return Err(self.internal_here());
                };
                let fs = self.pop_n(fields.len())?;
                Val::Record(Rc::new(Rec {
                    decl: *decl,
                    index: 0,
                    fields: fs,
                }))
            }
            // A typed name's value is its payload.
            ExprKind::MakeCase { fields, .. } if self.prog.types.get(ex.ty).is_some_and(|t| t.is_name_value()) => {
                match self.pop_n(fields.len())?.pop() {
                    Some(v) => v,
                    None => return Err(self.internal_here()),
                }
            }
            ExprKind::MakeCase { case, fields } => {
                // A closure union has no declaration: its cases are told apart by index alone.
                let decl = match self.prog.types.get(ex.ty) {
                    Some(Ty::Union { decl, .. }) => *decl,
                    Some(Ty::Closures { .. }) => super::convert::CLOSURE_DECL,
                    _ => return Err(self.internal_here()),
                };
                let fs = self.pop_n(fields.len())?;
                Val::Case(Rc::new(Rec {
                    decl,
                    index: *case,
                    fields: fs,
                }))
            }
            ExprKind::MakeTuple(xs) => Val::Tuple(Rc::new(self.pop_n(xs.len())?)),
            ExprKind::MakeList(xs) => Val::list(self.pop_n(xs.len())?),
            ExprKind::MakeVec(xs) => {
                let Some(Ty::Vec(VecTy { n, of })) = self.prog.types.get(ex.ty) else {
                    return Err(self.internal_here());
                };
                let mut a = [0.0; 4];
                for (slot, v) in a.iter_mut().zip(self.pop_n(xs.len())?) {
                    *slot = v.as_f64();
                }
                match of {
                    FloatTy::F64 => Val::Vec(*n, Rc::new(a)),
                    FloatTy::F32 => Val::VecF(*n, Rc::new(a)),
                }
            }
            ExprKind::MakeSet(xs) => {
                let mut s: OrderedMap<Key, ()> = OrderedMap::new();
                for v in self.pop_n(xs.len())? {
                    s.insert(Key(v), ());
                }
                Val::Set(Rc::new(s))
            }
            ExprKind::MakeMap(entries) => {
                let mut m: OrderedMap<Key, Val> = OrderedMap::new();
                let mut it = self.pop_n(entries.len() * 2)?.into_iter();
                while let (Some(k), Some(v)) = (it.next(), it.next()) {
                    m.insert(Key(k), v);
                }
                Val::Map(Rc::new(m))
            }
            ExprKind::Field(_, i) => match &self.pop()? {
                Val::Record(r) => r.fields.get(*i as usize).cloned().ok_or_else(|| self.internal_here())?,
                // A param reference reads the param as it is now.
                Val::Param(id, _) => match self.params.value(*id) {
                    Some(Val::Record(r)) => r.fields.get(*i as usize).cloned().ok_or_else(|| self.internal_here())?,
                    _ => return Err(self.internal_here()),
                },
                _ => return Err(self.internal_here()),
            },
            ExprKind::Item(_, i) => match &self.pop()? {
                Val::Tuple(t) => t.get(*i as usize).cloned().ok_or_else(|| self.internal_here())?,
                _ => return Err(self.internal_here()),
            },
            ExprKind::Comp(_, i) => match &self.pop()? {
                Val::Vec(_, a) | Val::VecF(_, a) => {
                    Val::F64(a.get(*i as usize).copied().ok_or_else(|| self.internal_here())?)
                }
                _ => return Err(self.internal_here()),
            },
            ExprKind::Index(..) => {
                let i = self.pop()?;
                let o = self.pop()?;
                let k = usize::try_from(i.as_int()).ok();
                match &o {
                    Val::List(xs) => k
                        .and_then(|k| xs.get(k))
                        .cloned()
                        .ok_or_else(|| self.trap(TrapKind::Index))?,
                    Val::Bytes(b) => k
                        .and_then(|k| b.get(k))
                        .map(|x| Val::Int(i64::from(*x)))
                        .ok_or_else(|| self.trap(TrapKind::Index))?,
                    Val::Vec(n, a) | Val::VecF(n, a) => k
                        .filter(|k| *k < *n as usize)
                        .and_then(|k| a.get(k))
                        .map(|x| Val::F64(*x))
                        .ok_or_else(|| self.trap(TrapKind::Index))?,
                    _ => return Err(self.internal_here()),
                }
            }
            ExprKind::IsCase(_, c) => match &self.pop()? {
                Val::Case(r) => Val::Bool(r.index == *c),
                Val::Enum(_, i) => Val::Bool(*i == *c),
                v => match super::convert::name_value_case(v) {
                    Some(form) => Val::Bool(form == *c),
                    None => return Err(self.internal_here()),
                },
            },
            ExprKind::Call { func, args } => {
                let n = args.iter().filter(|a| matches!(a, Arg::Value(_))).count();
                let mut vs = self.pop_n(n)?.into_iter();
                let mut out = Vec::with_capacity(args.len());
                for a in args {
                    out.push(match a {
                        Arg::Value(_) => vs.next().ok_or_else(|| self.internal_here())?,
                        Arg::Place(p) => self.place_take(p)?,
                    });
                }
                self.push_frame(*func, out, Some(e))?;
                return Ok(());
            }
            ExprKind::Prim { op, args } => {
                let xs = self.pop_n(args.len())?;
                let first_ty = args.first().and_then(|a| f.exprs.get(a.index())).map(|x| x.ty);
                self.prim(&op.0, ex.ty, first_ty, xs)?
            }
            ExprKind::Lit(_)
            | ExprKind::Const(_)
            | ExprKind::Local(_)
            | ExprKind::Read(_)
            | ExprKind::KeyMissing { .. }
            | ExprKind::None
            | ExprKind::Member(_)
            | ExprKind::And(..)
            | ExprKind::Or(..)
            | ExprKind::Select { .. } => return Err(self.internal_here()),
        };
        self.done(e, ex, v, &[]);
        Ok(())
    }

    fn int_op(&self, op: IntOp, ity: IntTy, a: &Val, b: Option<&Val>) -> R {
        let t = super::convert::check_int(ity);
        let x = a.as_int();
        let r = match (op, b) {
            (IntOp::Neg, _) => num::int_neg(t, x),
            (IntOp::Abs, _) => num::int_abs(t, x),
            (IntOp::Not, _) => Ok(num::int_not(t, x)),
            (_, Some(b)) => {
                let bop = match op {
                    IntOp::Add => BinaryOp::Add,
                    IntOp::Sub => BinaryOp::Sub,
                    IntOp::Mul => BinaryOp::Mul,
                    IntOp::Div => BinaryOp::Div,
                    IntOp::Rem => BinaryOp::Rem,
                    IntOp::Pow => BinaryOp::Pow,
                    IntOp::AddW => BinaryOp::AddWrap,
                    IntOp::SubW => BinaryOp::SubWrap,
                    IntOp::MulW => BinaryOp::MulWrap,
                    IntOp::AddS => BinaryOp::AddSat,
                    IntOp::SubS => BinaryOp::SubSat,
                    IntOp::And => BinaryOp::BitAnd,
                    IntOp::Or => BinaryOp::BitOr,
                    IntOp::Xor => BinaryOp::BitXor,
                    IntOp::Shl => BinaryOp::Shl,
                    IntOp::Shr => BinaryOp::Shr,
                    IntOp::Neg | IntOp::Abs | IntOp::Not => return Err(self.internal_here()),
                };
                num::int_binop(bop, t, x, b.as_int())
            }
            _ => return Err(self.internal_here()),
        };
        r.map(Val::Int).map_err(|k| self.trap(k))
    }

    fn convert(&self, kind: ConvKind, from: crate::types::TypeId, to: crate::types::TypeId, a: Val) -> R {
        let target = self.prog.types.get(to);
        let from_int = match self.prog.types.get(from) {
            Some(Ty::Int(f)) => super::convert::check_int(*f),
            _ => bench_check::IntTy::Int,
        };
        let r = match (kind, target, &a) {
            (ConvKind::Widen, Some(Ty::Float(_)), v) => Ok(Val::F64(v.as_f64())),
            (ConvKind::Widen | ConvKind::ExactFloat, _, _) => Ok(a),
            (ConvKind::Round, _, v) => Ok(Val::F64(num::f32r(v.as_f64()))),
            (ConvKind::Checked, Some(Ty::Int(t)), Val::Int(i)) => {
                num::int_to_int(from_int, super::convert::check_int(*t), *i).map(Val::Int)
            }
            (ConvKind::Checked, Some(Ty::Int(t)), Val::F64(x)) => {
                num::float_to_int(super::convert::check_int(*t), *x).map(Val::Int)
            }
            (ConvKind::Checked, Some(Ty::Float(_)), Val::Int(i)) => num::int_to_f64(from_int, *i).map(Val::F64),
            _ => return Err(self.internal_here()),
        };
        r.map_err(|k| self.trap(k))
    }

    /// Vector operations, componentwise; an `f32` vector rounds each component's result.
    fn vec_op(&mut self, op: VecOp, vty: VecTy, xs: Vec<Val>) -> R {
        let f32_ty = vty.of == FloatTy::F32;
        let round = |x: f64| if f32_ty { num::f32r(x) } else { x };
        let comps = |v: &Val| match v {
            Val::Vec(_, a) | Val::VecF(_, a) => Some(**a),
            _ => None,
        };
        let wrap = |a: [f64; 4]| {
            if f32_ty {
                Val::VecF(vty.n, Rc::new(a))
            } else {
                Val::Vec(vty.n, Rc::new(a))
            }
        };
        let bad = self.internal_here();
        let name = match op {
            VecOp::Dot => "dot",
            VecOp::Length => "length",
            VecOp::Normalize => "normalize",
            VecOp::Mix => "mix",
            VecOp::Cross => "cross",
            _ => "",
        };
        if !name.is_empty() {
            let mut xs = xs;
            let cx = CoreCx {
                fid: self.here.file,
                span: self.here.range,
                recv_ty: None,
            };
            return self.core_call_named(name, None, &mut xs, &cx);
        }
        let (Some(a), second) = (xs.first().and_then(comps), xs.get(1)) else {
            return Err(bad);
        };
        let r = match (op, second) {
            (VecOp::Neg, _) => a.map(|x| -x),
            (VecOp::ScaleMul | VecOp::ScaleDiv, Some(t)) => {
                let t = t.as_f64();
                a.map(|x| round(if op == VecOp::ScaleMul { x * t } else { x / t }))
            }
            (_, Some(b)) => {
                let b = comps(b).ok_or(bad)?;
                let mut out = [0.0; 4];
                for i in 0..4 {
                    out[i] = round(match op {
                        VecOp::Add => a[i] + b[i],
                        VecOp::Sub => a[i] - b[i],
                        VecOp::Mul => a[i] * b[i],
                        _ => a[i] / b[i],
                    });
                }
                out
            }
            _ => return Err(self.internal_here()),
        };
        Ok(wrap(r))
    }
}

fn float_binary(op: FloatOp) -> BinaryOp {
    match op {
        FloatOp::Add => BinaryOp::Add,
        FloatOp::Sub => BinaryOp::Sub,
        FloatOp::Mul => BinaryOp::Mul,
        FloatOp::Div => BinaryOp::Div,
        FloatOp::Rem | FloatOp::Neg => BinaryOp::Rem,
    }
}
