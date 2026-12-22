//! Calls: your functions (one copy per type arguments), the core's (a `Prim`, or a `Change` for
//! the ones that change a place), constructors and conversions. A call on a function value and
//! the core's higher-order functions are leaf Z2u2WW's, and are reported, not lowered.

use super::fx::Fx;
use super::{R, Src};
use crate::ir::*;
use crate::types::{FloatTy, Ty, TypeId};
use bench_check::{CallInfo, CallTarget, DeclInfo, DeclRef, ExprInfo, Res, StringFrom};
use bench_syntax::ast::{ExprId as AExpr, ExprKind as K};
use wb_base::Span;

const HIGHER_ORDER: [&str; 10] = [
    "splitBefore",
    "map",
    "filter",
    "flatMap",
    "reduce",
    "any",
    "all",
    "find",
    "findIndex",
    "sorted",
];

/// Functions of `core_bodies.bench` that are primitives of the same name (they have no body
/// there): the cells a body stands for, charged where bench-rt charges them, and bench-rt's
/// check before it builds a batch; and `splitBefore`'s and the `Bytes` bodies' helpers.
const BODY_PRIMS: [&str; 9] = [
    "charge",
    "reserve",
    "charsOf",
    "joinChars",
    "rawBytes",
    "f32FromBits",
    "f64FromBits",
    "f32Bits",
    "f64Half",
];

/// A `Bytes` accessor, setter, `fill` or `copy`: a core body (`core_bodies.bench`), not a primitive.
fn is_bytes_body(name: &str) -> bool {
    if matches!(name, "fill" | "copy") {
        return true;
    }
    let base = match name.strip_prefix("set") {
        Some(r) => r.to_ascii_lowercase(),
        None => name.to_string(),
    };
    ["u16", "u32", "i32", "f32", "f64"]
        .iter()
        .any(|t| base.strip_prefix(t).is_some_and(|e| e == "le" || e == "be"))
}

/// The core functions that change their first argument's place.
const CHANGING: &[&str] = &[
    "push",
    "swapAt",
    "truncate",
    "removeFirst",
    "removeLast",
    "insert",
    "remove",
    // `<rng>.next()` advances the `Rng` it draws from.
    "next",
];

impl Fx<'_, '_> {
    pub fn call(&mut self, info: &ExprInfo, sp: Span) -> R<ExprId> {
        let ci = match &info.res {
            Res::Call(ci) => ci,
            Res::Chain(_) | Res::Step(_) => {
                let builder = self.c.types.show(info.ty);
                return Err(self.unsupported(
                    sp,
                    &format!(
                        "a builder value made while the Program plays (`{builder}()` and its steps): make it in a \
                         top-level `let`, or hold what changes in a `record`"
                    ),
                ));
            }
            _ => return Err(self.internal(sp, "a call the checker did not resolve")),
        };
        if info.short {
            return self.chain_call(ci, info, sp);
        }
        let t = self.ty(info.ty, sp)?;
        self.call_to(ci, t, sp)
    }

    /// A call inside a `?.` chain: its receiver is the optional the chain has made so far, and
    /// the call runs on the opened receiver or the whole chain is `none`. The call's own type is
    /// the chain's inner type (the checker refuses a chain that would be `T??`).
    fn chain_call(&mut self, ci: &CallInfo, info: &ExprInfo, sp: Span) -> R<ExprId> {
        // A unit call's chain is `unit?`, which the IR cannot hold: it never gets a type here.
        let ck: &bench_check::Checked = self.c;
        let unit_inner = ck
            .types
            .optional_inner(info.ty)
            .filter(|i| matches!(ck.types.kind(*i), bench_check::TyKind::Unit));
        let (t, own) = match unit_inner {
            Some(i) => {
                let u = self.ty(i, sp)?;
                (u, u)
            }
            None => {
                let t = self.ty(info.ty, sp)?;
                let Ty::Opt(own) = self.kind(t) else {
                    return Err(self.internal(sp, "a call in a `?.` chain whose type is not optional"));
                };
                (t, own)
            }
        };
        let Some(recv) = ci.args.first().map(|a| a.expr) else {
            return Err(self.internal(sp, "a call in a `?.` chain with no receiver"));
        };
        if let CallTarget::Core(d) = &ci.target
            && CHANGING.contains(&self.decl_name(*d))
        {
            return Err(self.internal(sp, "a changing call in a `?.` chain, which the checker refuses (A026)"));
        }
        let obj = self.expr(recv)?;
        let fails = match &ci.target {
            CallTarget::Fn(d) => matches!(self.c.decl(*d), Some(DeclInfo::Fn(sig)) if sig.fails.can_fail()),
            _ => false,
        };
        if matches!(self.kind(own), Ty::Unit) {
            return self.unit_chain_call(ci, recv, obj, own, fails, t, sp);
        }
        let hoisted = self.short_link(obj, true, t, sp, |fx, opened| {
            fx.receiver = Some((recv, opened));
            let r = fx.call_to(ci, own, sp);
            fx.receiver = None;
            // A failing call stands in a `TryCall` statement, in this arm (`try o?.g()`).
            if fails { fx.hoist_try(r?, own, sp) } else { r }
        })?;
        if fails {
            self.try_done = Some(hoisted);
        }
        Ok(hoisted)
    }

    /// A unit call in a `?.` chain (`o?.log()`): it runs as a statement in the arm where the
    /// receiver is present, and gives no value (the chain's `unit?` cannot be held).
    #[allow(clippy::too_many_arguments)]
    fn unit_chain_call(
        &mut self,
        ci: &CallInfo,
        recv: AExpr,
        obj: ExprId,
        own: TypeId,
        fails: bool,
        t: TypeId,
        sp: Span,
    ) -> R<ExprId> {
        let ot = self.ety(obj);
        let Ty::Opt(inner) = self.kind(ot) else {
            return Err(self.internal(sp, "`?.` on a value that is not optional"));
        };
        let l = self.spill_local("o", obj);
        self.at(sp);
        let read = self.e(ot, ExprKind::Local(l));
        let cond = self.is_none(read);
        let ((), stmts) = self.capture(|fx| {
            let o = fx.e(ot, ExprKind::Local(l));
            let opened = fx.e(inner, ExprKind::Unwrap(o));
            fx.receiver = Some((recv, opened));
            let call = fx.call_to(ci, own, sp);
            fx.receiver = None;
            let call = call?;
            if fails {
                fx.hoist_try(call, own, sp)?;
            } else {
                fx.at(sp);
                fx.emit(StmtKind::Eval(call));
            }
            Ok(())
        })?;
        let els = self.fb.block(stmts);
        let then = self.fb.block(vec![]);
        self.at(sp);
        self.emit(StmtKind::If { cond, then, els });
        let _ = t;
        // The value is the unit marker a change gives: never read.
        let marker = self.e(own, ExprKind::None);
        if fails {
            self.try_done = Some(marker);
        }
        Ok(marker)
    }

    fn call_to(&mut self, ci: &CallInfo, t: TypeId, sp: Span) -> R<ExprId> {
        match &ci.target {
            // A core function that fails with its lambda's failure is resolved as a function.
            CallTarget::Fn(d) if d.file == self.c.core_file => self.core_call(ci, *d, t, sp),
            CallTarget::Fn(d) => self.user_call(ci, *d, t, sp),
            CallTarget::Core(d) => self.core_call(ci, *d, t, sp),
            CallTarget::Value => self.value_call(ci, t, sp),
            CallTarget::ListOf => self.list_of_call(ci, t, sp),
            CallTarget::Unwrap => self.unwrap_call(ci, t, sp),
            CallTarget::With(fields) => self.with(ci, fields, t, sp),
            CallTarget::Clamp { lo, hi, .. } => {
                let Some(a) = ci.args.first() else {
                    return Err(self.internal(sp, "`.clamped()` with no operand"));
                };
                let x = self.expr(a.expr)?;
                self.at(sp);
                Ok(self.e(t, ExprKind::Clamp { a: x, lo: *lo, hi: *hi }))
            }
            CallTarget::RangeConvert { lo, hi, .. } => {
                let Some(a) = ci.args.first() else {
                    return Err(self.internal(sp, "a range conversion with no operand"));
                };
                let x = self.expr(a.expr)?;
                self.at(sp);
                Ok(self.e(t, ExprKind::RangeConvert { a: x, lo: *lo, hi: *hi }))
            }
            CallTarget::Site | CallTarget::Reads(_) => Err(self.unsupported(
                sp,
                "`site` and `reads` read the chain's build-time bookkeeping (the sites of its items, the \
                     source of a lambda), which no IR value holds: a `check` that calls them runs on bench-eval \
                     at build (Bench stage 2)",
            )),
            CallTarget::Convert(to) => {
                let to = self.ty(*to, sp)?;
                self.convert(ci, to, sp)
            }
            CallTarget::CharOf => self.prim_call("Char", ci, t, sp),
            // A name is its text (`[name.text]`): `String(<name>)` is the same string, charging nothing.
            CallTarget::StringFrom(StringFrom::Name) => {
                let Some(a) = ci.args.first() else {
                    return Err(self.internal(sp, "`String(<name>)` with no argument"));
                };
                self.expr(a.expr)
            }
            CallTarget::StringFrom(k) => {
                let name = match k {
                    StringFrom::Name => return Err(self.internal(sp, "`String(<name>)` handled above")),
                    StringFrom::Chars => "String.chars",
                    StringFrom::Utf8 => "String.utf8",
                    StringFrom::Units => "String.units",
                };
                self.prim_call(name, ci, t, sp)
            }
            CallTarget::BytesOf => self.prim_call("Bytes", ci, t, sp),
            CallTarget::BytesCount => self.prim_call("Bytes.count", ci, t, sp),
            CallTarget::SetOf => self.prim_call("Set", ci, t, sp),
            CallTarget::Vector(_) | CallTarget::VectorF(_) => {
                let es = self.in_order(&ci.args.iter().map(|a| a.expr).collect::<Vec<_>>(), |fx, x| fx.expr(x))?;
                for e in &es {
                    if !matches!(self.kind(self.ety(*e)), Ty::Float(_)) {
                        return Err(self.internal(sp, "a vector component that is not a float"));
                    }
                }
                self.at(sp);
                Ok(self.e(t, ExprKind::MakeVec(es)))
            }
            CallTarget::VecToF32(n) => self.prim_call(&format!("vec{n}f"), ci, t, sp),
            CallTarget::VecToF64(n) => self.prim_call(&format!("vec{n}"), ci, t, sp),
        }
    }

    fn prim_call(&mut self, name: &str, ci: &CallInfo, t: TypeId, sp: Span) -> R<ExprId> {
        let xs: Vec<AExpr> = ci.args.iter().map(|a| a.expr).collect();
        let args = self.in_order(&xs, |fx, x| fx.expr(x))?;
        self.at(sp);
        Ok(self.e(
            t,
            ExprKind::Prim {
                op: PrimOp::new(name),
                args,
            },
        ))
    }

    /// An argument that is a value or, for `inout`, a place, with what it hoisted.
    fn arg(&mut self, x: AExpr, inout: bool, want: Option<TypeId>) -> R<Arg> {
        if inout {
            return Ok(Arg::Place(self.place_of(x)?));
        }
        Ok(Arg::Value(match want {
            Some(w) => self.expr_as(x, w)?,
            None => self.expr(x)?,
        }))
    }

    fn user_call(&mut self, ci: &CallInfo, d: DeclRef, t: TypeId, sp: Span) -> R<ExprId> {
        // `charge(n)` and `reserve(n)` of the core's bodies are the primitives of those names.
        if self.src == Src::Core && BODY_PRIMS.contains(&self.decl_name(d)) {
            let name = self.decl_name(d).to_string();
            return self.prim_call(&name, ci, t, sp);
        }
        let mut targs = Vec::new();
        for a in &ci.type_args {
            targs.push(self.ty(*a, sp)?);
        }
        self.inst_call(self.src, d, &ci.args, targs, t, sp)
    }

    /// Lowers call arguments left to right (a default after them, in its own file); when a later
    /// one hoists statements the earlier values are spilled first.
    pub fn args_in_order(
        &mut self,
        srcs: &[(Option<AExpr>, bool, TypeId, Option<AExpr>)],
        decl: DeclRef,
        sp: Span,
    ) -> R<Vec<Arg>> {
        let mut parts: Vec<(Arg, Vec<StmtId>)> = Vec::new();
        for (x, inout, pt, default) in srcs {
            // A map default an `inout` place names is stored when that argument runs, before the
            // later arguments (bench-eval walks the place there).
            let (arg, stmts) = self.capture(|fx| {
                let (arg, inserts) = fx.with_inserts(|fx| match (x, default) {
                    (Some(x), _) => fx.arg(*x, *inout, Some(*pt)),
                    (None, Some(dflt)) => Ok(Arg::Value(fx.in_decl(decl, |fx| fx.expr_as(*dflt, *pt))?)),
                    (None, None) => Err(fx.internal(Span::new(0, 0), "a missing argument with no default")),
                })?;
                fx.flush_inserts(&inserts, sp);
                Ok(arg)
            })?;
            parts.push((arg, stmts));
        }
        let last = parts.iter().rposition(|(_, s)| !s.is_empty());
        let mut out = Vec::new();
        for (i, (arg, stmts)) in parts.into_iter().enumerate() {
            if let Some(b) = self.cur.last_mut() {
                b.extend(stmts);
            }
            out.push(match arg {
                Arg::Value(e) if last.is_some_and(|l| i < l) && !self.is_simple(e) => Arg::Value(self.spill("t", e)),
                a => a,
            });
        }
        Ok(out)
    }

    fn core_call(&mut self, ci: &CallInfo, d: DeclRef, t: TypeId, sp: Span) -> R<ExprId> {
        let c: &bench_check::Checked = self.c;
        let name = self.decl_name(d).to_string();
        let ast_args: Vec<AExpr> = ci.args.iter().map(|a| a.expr).collect();
        if HIGHER_ORDER.contains(&name.as_str()) {
            return self.hof_call(ci, &name, t, sp);
        }
        if ast_args.iter().any(|x| {
            matches!(
                self.cfile().expr(*x).map(|i| c.types.kind(i.ty)),
                Some(bench_check::TyKind::Func { .. })
            )
        }) {
            return Err(self.unsupported(
                sp,
                &format!("`{name}` takes a function and has no core body (`splitBefore`, `Bytes` `filter`/`sorted`)"),
            ));
        }
        if is_bytes_body(&name) {
            return self.bytes_call(ci, &name, t, sp);
        }
        if CHANGING.contains(&name.as_str()) {
            return self.change_call(&name, &ast_args, sp);
        }
        // The core's parameter types, with this call's type arguments, say where a `T` goes into
        // a `T?`.
        let mut wants: Vec<Option<TypeId>> = vec![None; ast_args.len()];
        if let Some(DeclInfo::Fn(sig)) = c.decl(d) {
            let mut targs = Vec::new();
            for a in &ci.type_args {
                targs.push(self.ty(*a, sp)?);
            }
            let sub: super::Subst = sig.type_params.iter().copied().zip(targs).collect();
            for (i, ps) in sig.params.iter().enumerate().take(ast_args.len()) {
                wants[i] = self
                    .lw
                    .ir_ty_in(self.c, ps.ty, &sub, super::src_span(self.file, sp))
                    .ok();
            }
        }
        let items: Vec<(AExpr, Option<TypeId>)> = ast_args.iter().copied().zip(wants).collect();
        let args = self.in_order(&items, |fx, (x, w)| match w {
            Some(w) => fx.expr_as(x, w),
            None => fx.expr(x),
        })?;
        self.at(sp);
        Ok(self.e(
            t,
            ExprKind::Prim {
                op: PrimOp::new(&name),
                args,
            },
        ))
    }

    /// `push`, `insert`, `remove`, `swapAt`, `truncate`, `removeFirst`, `removeLast`: a `Change`
    /// of the place the first argument names. The other arguments run after the place's indexes
    /// and before the change (`[decide.changing-call-reads]`).
    fn change_call(&mut self, name: &str, args: &[AExpr], sp: Span) -> R<ExprId> {
        let (place, inserts) = self.with_inserts(|fx| fx.place_of(args[0]))?;
        let pt = self.place_type(&place, sp)?;
        let int = self.tys().int(crate::types::IntTy::I32);
        let u8t = self.tys().int(crate::types::IntTy::U8);
        // A `Bytes` is a list of `u8` for every changing function (`[decide.bytes-lists]`).
        let pk = match self.kind(pt) {
            Ty::Bytes => Ty::List { elem: u8t, max: None },
            k => k,
        };
        let (op, wants): (ChangeOp, Vec<Option<TypeId>>) = match (name, pk.clone()) {
            ("push", Ty::List { elem, .. }) => (ChangeOp::Push, vec![Some(elem); args.len() - 1]),
            ("removeFirst", _) => (ChangeOp::RemoveFirst, vec![]),
            ("removeLast", _) => (ChangeOp::RemoveLast, vec![]),
            ("truncate", _) => (ChangeOp::Truncate, vec![None]),
            ("swapAt", _) => (ChangeOp::SwapAt, vec![None, None]),
            ("insert", Ty::List { elem, .. }) => (ChangeOp::Insert, vec![Some(int), Some(elem)]),
            ("insert", Ty::Set { elem }) => (ChangeOp::Insert, vec![Some(elem)]),
            ("remove", Ty::List { .. }) => (ChangeOp::Remove, vec![None]),
            ("remove", Ty::Set { elem }) => (ChangeOp::Remove, vec![Some(elem)]),
            ("remove", Ty::Map { key, .. }) => (ChangeOp::Remove, vec![Some(key)]),
            ("next", Ty::Record { ref name, .. }) if name == "Rng" => (ChangeOp::Next, vec![]),
            _ => return Err(self.unsupported(sp, &format!("`{name}` on this type"))),
        };
        let items: Vec<(AExpr, Option<TypeId>)> = args[1..].iter().copied().zip(wants).collect();
        let mut es = self.in_order(&items, |fx, (x, w)| match w {
            Some(w) => fx.expr_as(x, w),
            None => fx.expr(x),
        })?;
        self.at(sp);
        if !inserts.is_empty() {
            // The arguments read the map as it was before the default is stored.
            for e in &mut es {
                if !self.is_simple(*e) {
                    *e = self.spill("t", *e);
                }
            }
            self.flush_inserts(&inserts, sp);
        }
        let (dst, result) = match (op, pk) {
            (ChangeOp::RemoveFirst | ChangeOp::RemoveLast, Ty::List { elem, .. }) => {
                let l = self.local("item", elem);
                (Some(l), Some((l, elem)))
            }
            (ChangeOp::Next, _) => {
                let f64_ = self.tys().float(crate::types::FloatTy::F64);
                let l = self.local("draw", f64_);
                (Some(l), Some((l, f64_)))
            }
            _ => (None, None),
        };
        self.emit(StmtKind::Change {
            place: place.clone(),
            op,
            args: es,
            dst,
        });
        self.refresh(&place, sp)?;
        match result {
            Some((l, elem)) => Ok(self.e(elem, ExprKind::Local(l))),
            None => {
                // A change gives nothing; the call's own value is unit and never read.
                let unit = self.tys().unit();
                Ok(self.e(unit, ExprKind::None))
            }
        }
    }

    /// `<r>.with(<field>: <v>, ...)` on a record or vector: a new value, the others copied.
    fn with(&mut self, ci: &CallInfo, fields: &[(u32, AExpr)], t: TypeId, sp: Span) -> R<ExprId> {
        let recv = ci.args[0].expr;
        let mut srcs: Vec<(AExpr, Option<TypeId>)> = vec![(recv, None)];
        let want: Vec<TypeId> = match self.kind(t) {
            Ty::Record { fields: fs, .. } => fs.iter().map(|f| f.ty).collect(),
            Ty::Vec(v) => vec![self.tys().float(v.of); v.n as usize],
            _ => return Err(self.internal(sp, "`with` on a type that is not a record or vector")),
        };
        // A builder record omits its function fields, so a declared index is mapped to its slot.
        let mapped: Vec<(u32, AExpr)>;
        let fields = match self.lw.slots.get(&t) {
            Some(slots) => {
                let mut m = Vec::new();
                for (i, x) in fields {
                    match slots.get(*i as usize).copied().flatten() {
                        Some(j) => m.push((j, *x)),
                        None => return Err(self.unsupported(sp, "`with` on a builder's function-valued field")),
                    }
                }
                mapped = m;
                &mapped[..]
            }
            None => fields,
        };
        for (i, x) in fields {
            srcs.push((*x, want.get(*i as usize).copied()));
        }
        let mut es = self.in_order(&srcs, |fx, (x, w)| match w {
            Some(w) => fx.expr_as(x, w),
            None => fx.expr(x),
        })?;
        self.at(sp);
        let r = self.spill_local("r", es[0]);
        let rt = self.ety(es[0]);
        let derived = self.derived_of(t);
        if derived.is_some() || !fields.windows(2).all(|w| w[0].0 < w[1].0) {
            // The path is read from the new fields, so each given one is bound first, in order;
            // so is each when they are written out of declaration order (`[lines.eval-order]`).
            for e in es.iter_mut().skip(1) {
                if !self.is_simple(*e) && !matches!(self.fb.get_expr(*e).kind, ExprKind::Local(_)) {
                    *e = self.spill("t", *e);
                }
            }
        }
        let mut out: Vec<Option<ExprId>> = Vec::new();
        for (i, w) in want.iter().enumerate() {
            if derived
                .as_ref()
                .is_some_and(|d| d.iter().any(|(j, _)| *j as usize == i))
            {
                out.push(None);
                continue;
            }
            let given = fields.iter().position(|(f, _)| *f as usize == i);
            out.push(Some(match given {
                Some(g) => es[1 + g],
                None => {
                    let base = self.e(rt, ExprKind::Local(r));
                    match self.kind(t) {
                        Ty::Vec(_) => self.e(*w, ExprKind::Comp(base, i as u32)),
                        _ => self.e(*w, ExprKind::Field(base, i as u32)),
                    }
                }
            }));
        }
        let out = match &derived {
            Some(d) => self.fill_derived(d, out)?,
            None => out.into_iter().flatten().collect(),
        };
        Ok(match self.kind(t) {
            Ty::Vec(_) => self.e(t, ExprKind::MakeVec(out)),
            _ => self.e(t, ExprKind::Make { fields: out }),
        })
    }

    /// `int(x)`, `u8(x)`, `f64(x)`, `f32(x)`.
    fn convert(&mut self, ci: &CallInfo, to: TypeId, sp: Span) -> R<ExprId> {
        let a = self.expr(ci.args[0].expr)?;
        self.at(sp);
        let from = self.ety(a);
        if from == to {
            return Ok(a);
        }
        let conv = |fx: &mut Self, kind, a, ty| fx.e(ty, ExprKind::Convert { kind, a });
        Ok(match (self.kind(from), self.kind(to)) {
            (Ty::Int(f), Ty::Int(t)) => {
                let kind = if f.fits_in(t) {
                    ConvKind::Widen
                } else {
                    ConvKind::Checked
                };
                conv(self, kind, a, to)
            }
            // A 64-bit integer has an `f64` of its own only when it is exact: `conversion` otherwise.
            (Ty::Int(f), Ty::Float(FloatTy::F64)) if f.bits() == 64 => conv(self, ConvKind::Checked, a, to),
            (Ty::Int(_), Ty::Float(FloatTy::F64)) => conv(self, ConvKind::Widen, a, to),
            (Ty::Int(_), Ty::Float(FloatTy::F32)) => {
                let f64_ = self.tys().float(FloatTy::F64);
                let wide = conv(self, ConvKind::Widen, a, f64_);
                conv(self, ConvKind::Round, wide, to)
            }
            (Ty::Float(_), Ty::Int(_)) => conv(self, ConvKind::Checked, a, to),
            (Ty::Float(FloatTy::F64), Ty::Float(FloatTy::F32)) => conv(self, ConvKind::Round, a, to),
            (Ty::Float(FloatTy::F32), Ty::Float(FloatTy::F64)) => conv(self, ConvKind::ExactFloat, a, to),
            _ => return Err(self.internal(sp, "a conversion between types that have none")),
        })
    }
}

#[allow(dead_code)]
fn _kinds(_: K) {}
