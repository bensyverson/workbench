//! Expressions that take or give counted values: they know which operands they keep (made owned)
//! and which they only look at (released if they were temporaries). The rest are `expr_inner`'s.

use super::R;
use super::equal::{Ptrs, Z};
use super::fx::{Fx, Vals};
use super::list_prim::At;
use super::own::Ev;
use super::shape::{slots_of, zeros};
use crate::layout::Shape;
use crate::lir::{BinKind, Callee, Const, Op, Operand, ScalarTy, Stmt, UnKind};
use bench_ir::{ExprId, ExprKind, SrcSpan, Ty, TypeId};

const I32: ScalarTy = ScalarTy::I32;

/// The item type of a list type.
fn ta_elem(ir: &bench_ir::Program, list: TypeId) -> Option<TypeId> {
    match ir.types.get(list) {
        Some(Ty::List { elem, .. }) => Some(*elem),
        _ => None,
    }
}

fn c32(n: i32) -> Operand {
    Operand::Const(Const::I32(n))
}

impl Fx<'_, '_> {
    /// Each of `es` as an owned value, flattened (the parts of a record, a tuple, a case).
    fn owned_parts(&mut self, es: &[ExprId], span: SrcSpan) -> R<Vals> {
        let evs = self.evs(es)?;
        let mut out = Vec::new();
        for (ev, e) in evs.into_iter().zip(es) {
            let ty = self.ty_of(*e);
            out.extend(self.own(ev, ty, span)?);
        }
        Ok(out)
    }

    pub(super) fn ev_inner(&mut self, e: ExprId) -> R<Ev> {
        let f = self.f;
        let ir = self.lw.ir;
        let Some(x) = f.expr(e) else {
            return self.err("bad expression", super::none_span());
        };
        let (span, ty) = (x.span, x.ty);
        Ok(match &x.kind {
            ExprKind::Eq(a, b) | ExprKind::Ne(a, b) => {
                let evs = self.evs(&[*a, *b])?;
                let aty = self.ty_of(*a);
                // `==` ignores a param reference (bench-rt compares the copies); the shape's
                // compare would compare the reference slots too.
                if super::param::holds_param(&ir.types, aty) {
                    return self.err("== on a Param", span);
                }
                let r = self
                    .lw
                    .eq_values(&mut self.em, aty, &evs[0].vals, &evs[1].vals, Z::Ieee, Ptrs::Call, span)?;
                let r = if matches!(x.kind, ExprKind::Ne(..)) {
                    self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, r))
                } else {
                    r
                };
                self.release(&evs[0], aty, span)?;
                self.release(&evs[1], aty, span)?;
                Ev::borrowed(vec![r])
            }
            ExprKind::Cmp { op, a, b } if matches!(ir.types.get(self.ty_of(*a)), Some(Ty::Str)) => {
                let evs = self.evs(&[*a, *b])?;
                let f = self.lw.str_cmp_func();
                let c = self.em.local(I32);
                self.em.emit(Stmt::Call {
                    dsts: vec![c],
                    callee: Callee::Func(f),
                    args: vec![evs[0].vals[0], evs[1].vals[0]],
                });
                let k = match op {
                    bench_ir::CmpOp::Eq => BinKind::Eq,
                    bench_ir::CmpOp::Ne => BinKind::Ne,
                    bench_ir::CmpOp::Lt => BinKind::LtS,
                    bench_ir::CmpOp::Le => BinKind::LeS,
                    bench_ir::CmpOp::Gt => BinKind::GtS,
                    bench_ir::CmpOp::Ge => BinKind::GeS,
                };
                let r = self.bin32(k, Operand::Local(c), c32(0));
                self.release(&evs[0], self.ty_of(*a), span)?;
                self.release(&evs[1], self.ty_of(*b), span)?;
                Ev::borrowed(vec![r])
            }
            ExprKind::Cmp { op, a, b } if ir.types.get(self.ty_of(*a)).is_some_and(Ty::is_name_value) => {
                let evs = self.evs(&[*a, *b])?;
                let r = self.name_value_cmp(*op, self.ty_of(*a), &evs[0].vals, &evs[1].vals, span)?;
                self.release(&evs[0], self.ty_of(*a), span)?;
                self.release(&evs[1], self.ty_of(*b), span)?;
                Ev::borrowed(vec![r])
            }
            ExprKind::Select { cond, a, b } => {
                let cv = self.one(*cond)?;
                self.em.open();
                let av = self.ev(*a)?;
                let av = self.own(av, ty, span)?;
                let then = self.em.close();
                self.em.open();
                let bv = self.ev(*b)?;
                let bv = self.own(bv, ty, span)?;
                let els = self.em.close();
                let lay = self.lay_of(ty, span)?;
                // An arm with no statements is a plain operand: a select per slot.
                if self.em.is_empty_block(then) && self.em.is_empty_block(els) {
                    let vals = av
                        .iter()
                        .zip(&bv)
                        .zip(&lay.flat)
                        .map(|((p, q), t)| self.em.tmp(*t, Op::Select { cond: cv, a: *p, b: *q }))
                        .collect();
                    Ev::owned(vals)
                } else {
                    let r = self.em.locals_of(&lay.flat);
                    for (blk, vals) in [(then, &av), (els, &bv)] {
                        for (t, v) in r.iter().zip(vals.iter()) {
                            self.em.push_to(
                                blk,
                                Stmt::Set {
                                    dst: *t,
                                    op: Op::Move(*v),
                                },
                            );
                        }
                    }
                    self.em.emit(Stmt::If {
                        cond: cv,
                        then,
                        els: Some(els),
                    });
                    Ev::owned(r.into_iter().map(Operand::Local).collect())
                }
            }
            ExprKind::Wrap(a) => {
                let ev = self.ev(*a)?;
                let aty = self.ty_of(*a);
                let mut v = vec![c32(1)];
                v.extend(self.own(ev, aty, span)?);
                Ev::owned(v)
            }
            ExprKind::None => {
                let lay = self.lay_of(ty, span)?;
                Ev::owned(zeros(&lay.flat))
            }
            ExprKind::IsNone(a) => {
                let ev = self.ev(*a)?;
                let r = self.em.tmp(I32, Op::Un(UnKind::Eqz, I32, ev.vals[0]));
                self.release(&ev, self.ty_of(*a), span)?;
                Ev::borrowed(vec![r])
            }
            ExprKind::Unwrap(a) => {
                let mut ev = self.ev(*a)?;
                ev.vals = ev.vals.split_off(1);
                ev
            }
            ExprKind::Make { fields } => {
                let mut parts = self.owned_parts(fields, span)?;
                // A Param record made here is plain: its reference slot is 0.
                if self.lw.ir.types.is_param_record(ty) {
                    parts.push(c32(0));
                }
                if self.is_boxed_ty(ty) {
                    return self.make_box(ty, &parts, span);
                }
                Ev::owned(parts)
            }
            ExprKind::MakeTuple(xs) | ExprKind::MakeVec(xs) => Ev::owned(self.owned_parts(xs, span)?),
            ExprKind::MakeCase { case, fields } => {
                let vs = self.evs(fields)?;
                let mut owned = Vec::new();
                for (ev, e) in vs.into_iter().zip(fields) {
                    let fty = self.ty_of(*e);
                    owned.push(self.own(ev, fty, span)?);
                }
                let boxed = self.is_boxed_ty(ty);
                let lay = if boxed {
                    self.lw.box_layout(ty, span)?
                } else {
                    self.lay_of(ty, span)?
                };
                let Shape::Union { slot, cases, .. } = &lay.shape else {
                    return self.err("case of a non-union", span);
                };
                let mut out = zeros(&lay.flat);
                out[*slot as usize] = c32(*case as i32);
                let Some(shapes) = cases.get(*case as usize) else {
                    return self.err("case out of range", span);
                };
                for (p, v) in shapes.iter().zip(owned) {
                    for (s, o) in slots_of(p).into_iter().zip(v) {
                        out[s as usize] = o;
                    }
                }
                if boxed {
                    return self.make_box(ty, &out, span);
                }
                Ev::owned(out)
            }
            ExprKind::MakeList(xs) => self.make_list(xs, ty, span)?,
            // An empty map or set is a block of its own, so the first change to it is in place.
            ExprKind::Lit(bench_ir::Value::Map(es)) if es.is_empty() => self.make_map(&[], ty, span)?,
            ExprKind::Lit(bench_ir::Value::Set(xs)) if xs.is_empty() => self.make_map(&[], ty, span)?,
            ExprKind::MakeMap(entries) => {
                let es: Vec<(ExprId, Option<ExprId>)> = entries.iter().map(|(k, v)| (*k, Some(*v))).collect();
                self.make_map(&es, ty, span)?
            }
            ExprKind::MakeSet(xs) => {
                let es: Vec<(ExprId, Option<ExprId>)> = xs.iter().map(|k| (*k, None)).collect();
                self.make_map(&es, ty, span)?
            }
            ExprKind::KeyMissing { place, key } => self.key_missing(place, *key, span)?,
            ExprKind::Field(a, i) | ExprKind::Item(a, i) => {
                let ev = self.ev(*a)?;
                let aty = self.ty_of(*a);
                // `value` of a Param record: the live param when it is a reference.
                if matches!(x.kind, ExprKind::Field(..))
                    && let Some(v) = self.param_field(aty, &ev.vals, *i, span)?
                {
                    return Ok(Ev::borrowed(v));
                }
                let outer = self.lay_of(aty, span)?;
                // A boxed value's fields are read from its box.
                let (lay, vals) = if self.is_boxed_ty(aty) {
                    self.open_box(ev.vals[0], aty, span)?
                } else {
                    (outer.clone(), ev.vals.clone())
                };
                let Shape::Fields(parts) = &lay.shape else {
                    return self.err("field of a non-record", span);
                };
                let Some(p) = parts.get(*i as usize) else {
                    return self.err("field out of range", span);
                };
                let part: Vals = slots_of(p).into_iter().map(|s| vals[s as usize]).collect();
                if ev.owned && outer.shape.has_pointers() {
                    // The part outlives the temporary that held it.
                    self.dup_vals(p, &vals, span);
                    self.drop_vals(&outer.shape, &ev.vals, span);
                    Ev::owned(part)
                } else {
                    Ev {
                        vals: part,
                        owned: ev.owned,
                    }
                }
            }
            ExprKind::Comp(a, i) => {
                let v = self.expr(*a)?;
                match v.get(*i as usize) {
                    Some(o) => Ev::borrowed(vec![*o]),
                    None => return self.err("component out of range", span),
                }
            }
            ExprKind::Index(a, b) => {
                if matches!(ir.types.get(self.ty_of(*a)), Some(Ty::Vec(_))) {
                    let vs = self.exprs(&[*a, *b])?;
                    Ev::borrowed(vec![self.vec_index(&vs[0], vs[1][0], self.ty_of(*b), span)?])
                } else {
                    self.list_index(*a, *b, span)?
                }
            }
            ExprKind::IsCase(a, c) => {
                let ev = self.ev(*a)?;
                let aty = self.ty_of(*a);
                let tag = if self.is_boxed_ty(aty) {
                    self.box_tag(ev.vals[0], aty, span)?
                } else {
                    ev.vals[0]
                };
                let r = self.em.tmp(I32, Op::Bin(BinKind::Eq, I32, tag, c32(*c as i32)));
                self.release(&ev, self.ty_of(*a), span)?;
                Ev::borrowed(vec![r])
            }
            ExprKind::Retype(a) => self.ev(*a)?,
            ExprKind::Call { func, args } => Ev::owned(self.call(*func, args, span)?.1),
            ExprKind::Prim { op, args } => self.prim_ev(&op.0, args, ty, span)?,
            _ => Ev::borrowed(self.expr_inner(e)?),
        })
    }

    /// `concat` of strings (an interpolation of strings): one charge for the text made.
    fn concat(&mut self, args: &[ExprId], tys: &[TypeId], span: SrcSpan) -> R<Ev> {
        let evs = self.evs(args)?;
        let mut chars = c32(0);
        for ev in &evs {
            let n = self.load_u32(ev.vals[0], 8);
            chars = self.bin32(BinKind::Add, chars, n);
        }
        let site = self.site(&[bench_rt::TrapKind::Cells], span);
        self.em.emit(Stmt::Charge { n: chars, site });
        let cat = self.lw.str_cat_func();
        let mut acc = evs[0].vals[0];
        let mut temp: Option<Operand> = None;
        for ev in &evs[1..] {
            let out = self.em.local(I32);
            self.em.emit(Stmt::Call {
                dsts: vec![out],
                callee: Callee::Func(cat),
                args: vec![acc, ev.vals[0]],
            });
            if let Some(t) = temp {
                let h = self.heap_of(tys[0], span)?;
                self.em.emit(Stmt::Drop { value: t, heap: h });
            }
            acc = Operand::Local(out);
            temp = Some(acc);
        }
        if temp.is_none() {
            // One string: its text, as the same block. Owning it (a dup when borrowed) hands its
            // count to the result, so it is not released below.
            let vals = self.own(evs[0].clone(), tys[0], span)?;
            return Ok(Ev::owned(vals));
        }
        let result = Ev::owned(vec![acc]);
        for (ev, ty) in evs.iter().zip(tys) {
            self.release(ev, *ty, span)?;
        }
        Ok(result)
    }

    fn prim_ev(&mut self, name: &str, args: &[ExprId], ty: TypeId, span: SrcSpan) -> R<Ev> {
        let ir = self.lw.ir;
        let tys: Vec<TypeId> = args.iter().map(|a| self.ty_of(*a)).collect();
        let is_list = |t: &TypeId| matches!(ir.types.get(*t), Some(Ty::List { .. } | Ty::Bytes));
        let is_map = |t: &TypeId| matches!(ir.types.get(*t), Some(Ty::Map { .. }));
        let is_set = |t: &TypeId| matches!(ir.types.get(*t), Some(Ty::Set { .. }));
        let ir_int = |t: &TypeId| matches!(ir.types.get(*t), Some(Ty::Int(bench_ir::IntTy::I32)));
        let is_char = |t: &TypeId| matches!(ir.types.get(*t), Some(Ty::Char));
        let is_str = |t: &TypeId| matches!(ir.types.get(*t), Some(Ty::Str));
        let is_u16_list = |t: &TypeId| {
            matches!(ir.types.get(*t), Some(Ty::List { elem, max: None })
                if matches!(ir.types.get(*elem), Some(Ty::Int(bench_ir::IntTy::U16))))
        };
        // A map's or set's and the budget's forms stay native: the bridge cannot serve them.
        let skip = super::bridge_forced()
            && !matches!(
                name,
                "get"
                    | "contains"
                    | "keys"
                    | "values"
                    | "items"
                    | "Set"
                    | "Bytes"
                    | "count"
                    | "add"
                    | "concat"
                    | "show"
                    | "startsWith"
                    | "replace"
                    | "units"
            );
        match (if skip { "" } else { name }, tys.as_slice()) {
            ("get", [ta, _]) if is_map(ta) => return self.map_get(args, &tys, ty, span),
            ("get", [ta, tb]) if is_list(ta) && ir_int(tb) => {
                return self.list_opt_item(At::Get, args, &tys, ty, span);
            }
            ("first", [ta]) if is_list(ta) => return self.list_opt_item(At::First, args, &tys, ty, span),
            ("last", [ta]) if is_list(ta) => return self.list_opt_item(At::Last, args, &tys, ty, span),
            ("reversed", [ta]) if is_list(ta) => return self.list_reversed(args[0], *ta, ty, span),
            ("indexed", [ta]) if is_list(ta) => return self.list_indexed(args[0], *ta, ty, span),
            ("join", [ta, tb]) if is_str(tb) && ta_elem(ir, *ta).is_some_and(|e| is_str(&e)) => {
                return self.list_join(args, &tys, span);
            }
            ("contains", [ta, _]) if is_map(ta) || is_set(ta) => return self.map_contains(args, &tys, span),
            ("keys" | "values", [t]) if is_map(t) => return self.map_to_list(name, args[0], ty, span),
            ("items", [t]) if is_set(t) => return self.map_to_list(name, args[0], ty, span),
            ("Set", [t]) if is_list(t) && is_set(&ty) => return self.set_of_list(args[0], ty, span),
            ("Bytes", [t]) if is_list(t) && matches!(ir.types.get(ty), Some(Ty::Bytes)) => {
                return self.bytes_of(args[0], *t, span);
            }
            ("count", [t]) if is_list(t) || is_map(t) || is_set(t) => {
                let ev = self.ev(args[0])?;
                return Ok(Ev::borrowed(self.list_count(ev, *t, span)?));
            }
            ("contains" | "indexOf" | "lastIndexOf", [ta, tb])
                if is_list(ta) && ta_elem(ir, *ta) == Some(*tb) && !super::param::holds_param(&ir.types, *tb) =>
            {
                return self.list_find(name, args, &tys, span);
            }
            ("slice", [ta, ..]) if is_list(ta) && (2..=3).contains(&tys.len()) => {
                return self.list_slice(args, &tys, span);
            }
            ("add", [ta, tb]) if is_list(ta) || matches!(ir.types.get(*ta), Some(Ty::Str)) => {
                let mut evs = self.evs(args)?;
                let b = evs.pop().unwrap_or(Ev::borrowed(Vec::new()));
                let a = evs.pop().unwrap_or(Ev::borrowed(Vec::new()));
                return self.add(a, b, (*ta, *tb), ty, span);
            }
            ("startsWith", [ta, tb]) if is_str(ta) && is_str(tb) => return self.str_starts_with(args, &tys, span),
            ("replace", [ta, tb, tc]) if is_str(ta) && is_str(tb) && is_str(tc) => {
                return self.str_replace(args, &tys, span);
            }
            ("units", [ta]) if is_str(ta) && is_u16_list(&ty) => return self.str_units(args[0], *ta, ty, span),
            ("chars", [ta]) if is_str(ta) => return self.str_chars(args[0], *ta, ty, span),
            ("String.chars", [ta]) if is_list(ta) => return self.string_of_chars(args[0], *ta, span),
            ("String.units", [ta]) if is_list(ta) => return self.string_of_units(args[0], *ta, span),
            ("utf8", [ta]) if is_str(ta) => return self.str_utf8(args[0], *ta, ty, span),
            ("String.utf8", [ta]) if matches!(ir.types.get(*ta), Some(Ty::Bytes)) => {
                return self.string_of_utf8(args[0], *ta, span);
            }
            ("contains", [ta, tb]) if is_str(ta) && is_str(tb) => return self.str_contains(args, &tys, span),
            ("endsWith", [ta, tb]) if is_str(ta) && is_str(tb) => return self.str_ends_with(args, &tys, span),
            ("indexOf", [ta, tb]) if is_str(ta) && is_str(tb) => return self.str_index_of(args, &tys, span),
            ("trim", [ta]) if is_str(ta) => return self.str_trim(args[0], *ta, 3, span),
            ("trimStart", [ta]) if is_str(ta) => return self.str_trim(args[0], *ta, 1, span),
            ("trimEnd", [ta]) if is_str(ta) => return self.str_trim(args[0], *ta, 2, span),
            ("slice", [ta, ..]) if is_str(ta) && (2..=3).contains(&tys.len()) => {
                return self.str_slice(args, &tys, span);
            }
            ("split", [ta, tb]) if is_str(ta) && is_str(tb) => return self.str_split(args, &tys, ty, span),
            ("words", [ta]) if is_str(ta) => return self.str_words(args[0], *ta, ty, span),
            ("repeat", [ta, _]) if is_str(ta) => return self.str_repeat(args, &tys, span),
            ("toInt", [ta]) if is_str(ta) => return self.str_to_int(args[0], *ta, span),
            ("toF64", [ta]) if is_str(ta) => return self.str_to_f64(args[0], *ta, span),
            ("isSpace", [ta]) if is_char(ta) => return self.char_is_space(args[0]),
            ("isDigit", [ta]) if is_char(ta) => return self.char_is_digit(args[0]),
            ("show", [ta]) => {
                match ir.types.get(*ta) {
                    Some(Ty::Int(k)) => {
                        return self.int_show(args[0], !matches!(k, bench_ir::IntTy::U32 | bench_ir::IntTy::U64));
                    }
                    Some(Ty::Char) => return self.char_show(args[0]),
                    Some(Ty::Bool) => return self.names_show(args[0], &["false".to_string(), "true".to_string()]),
                    Some(Ty::Enum { members, .. }) => return self.names_show(args[0], members),
                    Some(Ty::Float(f)) if matches!(f, bench_ir::FloatTy::F32 | bench_ir::FloatTy::F64) => {
                        return self.float_show(args[0], matches!(f, bench_ir::FloatTy::F32), ty, span);
                    }
                    // A string shows as itself.
                    Some(Ty::Str) => return self.ev(args[0]),
                    _ => {}
                }
            }
            ("concat", ts) if !ts.is_empty() && ts.iter().all(|t| matches!(ir.types.get(*t), Some(Ty::Str))) => {
                return self.concat(args, &tys, span);
            }
            _ => {}
        }
        // A primitive over heap values has no native lowering yet (but those above): the bridge.
        let mut heap = false;
        for t in tys.iter().chain(std::iter::once(&ty)) {
            heap |= self.layout_has_ptr(*t, span)?;
        }
        if heap {
            let evs = self.evs(args)?;
            return self.bridged(name, &tys, ty, evs, span);
        }
        let vs = self.exprs(args)?;
        match self.prim(name, ty, &tys, vs.clone(), span)? {
            Some(v) => Ok(Ev::borrowed(v)),
            None => self.bridged(name, &tys, ty, vs.into_iter().map(Ev::borrowed).collect(), span),
        }
    }
}

impl Fx<'_, '_> {
    /// `a < b` and the rest on two typed names' values, as bench-rt's `val_cmp` orders what the
    /// payloads are: two of one number type, two strings, two characters, two bools (`false`
    /// first); a pair of two cases is not ordered (false).
    fn name_value_cmp(
        &mut self,
        op: bench_ir::CmpOp,
        ty: TypeId,
        a: &[Operand],
        b: &[Operand],
        span: SrcSpan,
    ) -> R<Operand> {
        use bench_ir::CmpOp;
        let lay = self.lay_of(ty, span)?;
        let Shape::Union { slot, cases, .. } = &lay.shape else {
            return self.err("name value of a non-union", span);
        };
        let at = |k: usize| match cases.get(k).and_then(|c| c.first()) {
            Some(Shape::Scalar { slot, .. } | Shape::Pointer { slot, .. }) => Some(*slot as usize),
            _ => None,
        };
        let (Some(si), Some(sf), Some(ss), Some(sb), Some(sc)) = (at(0), at(1), at(2), at(3), at(4)) else {
            return self.err("name value", span);
        };
        let (ta, tb) = (a[*slot as usize], b[*slot as usize]);
        let (k_f, k_i, k_u) = match op {
            CmpOp::Lt => (BinKind::Lt, BinKind::LtS, BinKind::LtS),
            CmpOp::Le => (BinKind::Le, BinKind::LeS, BinKind::LeS),
            CmpOp::Gt => (BinKind::Gt, BinKind::GtS, BinKind::GtS),
            CmpOp::Ge => (BinKind::Ge, BinKind::GeS, BinKind::GeS),
            CmpOp::Eq => (BinKind::Eq, BinKind::Eq, BinKind::Eq),
            CmpOp::Ne => (BinKind::Ne, BinKind::Ne, BinKind::Ne),
        };
        // Numbers of one case: an `int` widens exactly, so both compare as `f64`s.
        let widen = |fx: &mut Self, x: Operand| {
            fx.em.tmp(
                ScalarTy::F64,
                Op::Convert {
                    from: I32,
                    to: ScalarTy::F64,
                    signed: true,
                    a: x,
                },
            )
        };
        let num = |fx: &mut Self, t: Operand, v: &[Operand]| {
            let int = fx.bin32(BinKind::Eq, t, c32(0));
            let w = widen(fx, v[si]);
            fx.em.tmp(
                ScalarTy::F64,
                Op::Select {
                    cond: int,
                    a: w,
                    b: v[sf],
                },
            )
        };
        let (xa, xb) = (num(self, ta, a), num(self, tb, b));
        let numeric = {
            let (na, same) = (self.bin32(BinKind::LtU, ta, c32(2)), self.bin32(BinKind::Eq, ta, tb));
            self.bin32(BinKind::And, na, same)
        };
        let fres = self.em.tmp(I32, Op::Bin(k_f, ScalarTy::F64, xa, xb));
        let num_hit = self.bin32(BinKind::And, numeric, fres);
        // Strings.
        let both_str = {
            let (x, y) = (self.bin32(BinKind::Eq, ta, c32(2)), self.bin32(BinKind::Eq, tb, c32(2)));
            self.bin32(BinKind::And, x, y)
        };
        let sres = self.em.local(I32);
        self.em.set(sres, Op::Move(c32(0)));
        self.em.open();
        let f = self.lw.str_cmp_func();
        let c = self.em.local(I32);
        self.em.emit(Stmt::Call {
            dsts: vec![c],
            callee: Callee::Func(f),
            args: vec![a[ss], b[ss]],
        });
        let r = self.bin32(k_u, Operand::Local(c), c32(0));
        self.em.set(sres, Op::Move(r));
        let then = self.em.close();
        self.em.emit(Stmt::If {
            cond: both_str,
            then,
            els: None,
        });
        // Characters.
        let both_chr = {
            let (x, y) = (self.bin32(BinKind::Eq, ta, c32(4)), self.bin32(BinKind::Eq, tb, c32(4)));
            self.bin32(BinKind::And, x, y)
        };
        let cres = self.bin32(k_i, a[sc], b[sc]);
        let chr_hit = self.bin32(BinKind::And, both_chr, cres);
        // Bools: `false` (0) first.
        let both_bool = {
            let (x, y) = (self.bin32(BinKind::Eq, ta, c32(3)), self.bin32(BinKind::Eq, tb, c32(3)));
            self.bin32(BinKind::And, x, y)
        };
        let bres = self.bin32(k_i, a[sb], b[sb]);
        let bool_hit = self.bin32(BinKind::And, both_bool, bres);
        let either = self.bin32(BinKind::Or, num_hit, Operand::Local(sres));
        let either = self.bin32(BinKind::Or, either, chr_hit);
        Ok(self.bin32(BinKind::Or, either, bool_hit))
    }
}
