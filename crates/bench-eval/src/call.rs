//! Calls: a declared function, a core function, a function value, and the constructors.

use crate::interp::{Frame, Machine};
use crate::place::{Op, Place};
use bench_check::{CallInfo, CallTarget, FloatTy, StringFrom, TyKind};
use bench_rt::CoreCx;
use bench_rt::CoreHost;
use bench_rt::num;
use bench_rt::value::{Key, Val};
use bench_rt::{Flow, R};
use bench_syntax::ast::{ExprId, ExprKind};
use std::rc::Rc;
use wb_base::OrderedMap;

/// The most arguments a primitive call takes from the stack rather than a vector.
const CORE_ARGS_ON_STACK: usize = 4;

/// A call's argument values, and the places of those passed `inout` (by position).
type Evaluated = (Vec<Val>, Vec<(usize, Place)>);

impl<'a> Machine<'a> {
    /// Evaluates a resolved call. `pre` is the receiver when the caller already evaluated it
    /// (a `?.` chain asks first).
    pub(crate) fn eval_call(&mut self, fr: &mut Frame<'a>, id: ExprId, ci: &CallInfo, pre: Option<Val>) -> R {
        let span = fr.span(id);
        let site = (fr.fid, span);
        let ExprKind::Call { callee, args: ast_args } = &fr.file.parsed.ast[id].kind else {
            return Err(self.internal(fr.fid, span));
        };
        match &ci.target {
            CallTarget::Fn(d) => {
                let (vals, places) = self.eval_args(fr, ci, pre, false)?;
                let called = self.call_fn(*d, vals, site);
                self.store_back(fr, places, called.inouts, called.r)
            }
            CallTarget::Core(d) => {
                let cx = CoreCx {
                    fid: fr.fid,
                    span,
                    recv_ty: ci.args.first().and_then(|a| fr.info(a.expr)).map(|i| i.ty),
                };
                // A primitive with a few arguments and none `inout` (`sqrt(x)`, `min(a, b)`) takes
                // them from the stack: the same values in the same order, with no vector made.
                if ci.args.len() <= CORE_ARGS_ON_STACK && !ci.args.iter().any(|a| a.inout) {
                    let mut vals: [Val; CORE_ARGS_ON_STACK] = std::array::from_fn(|_| Val::Unit);
                    let mut pre = pre;
                    for (slot, a) in vals.iter_mut().zip(&ci.args) {
                        *slot = match pre.take() {
                            Some(v) => v,
                            None => self.eval(fr, a.expr)?,
                        };
                    }
                    return self.core_call(*d, &mut vals[..ci.args.len()], &cx);
                }
                let (mut vals, places) = self.eval_args(fr, ci, pre, true)?;
                let r = self.core_call(*d, &mut vals, &cx);
                let inouts = places
                    .iter()
                    .map(|(i, _)| (*i, std::mem::replace(&mut vals[*i], Val::Unit)))
                    .collect();
                self.store_back(fr, places, inouts, r)
            }
            CallTarget::Value => {
                let f = self.eval(fr, *callee)?;
                let (vals, _) = self.eval_args(fr, ci, pre, false)?;
                self.call_value(&f, vals, site)
            }
            CallTarget::With(fields) => {
                let recv = match pre {
                    Some(v) => v,
                    None => self.eval(fr, ci.args[0].expr)?,
                };
                let mut vals = Vec::with_capacity(fields.len());
                for (i, e) in fields {
                    vals.push((*i as usize, self.eval(fr, *e)?));
                }
                Ok(with_fields(recv, vals, self.has_derived.then_some(self.ck)))
            }
            CallTarget::Clamp { int, lo, hi } => {
                let v = self.eval(fr, ci.args[0].expr)?;
                let x = v.as_f64();
                // `nan` is `lo`, so a ranged `f64` never holds one (`[settle.clamped]`).
                let held = if x.is_nan() { *lo } else { x.clamp(*lo, *hi) };
                Ok(if *int { Val::Int(held as i64) } else { Val::F64(held) })
            }
            CallTarget::RangeConvert { int, f32, lo, hi } => {
                let v = self.eval(fr, ci.args[0].expr)?;
                // The operand widens to `f64` read by its own type, as an explicit `f64(<x>)`
                // conversion reads it: a `u64` past `i64::MAX` is a large positive (`[num.wide]`).
                // The widening itself does not trap: `[decide.range-conversion]` traps only an
                // out-of-range value, so the read is `int_to_f64_rounded`, not `int_to_f64`.
                let from = match ci
                    .args
                    .first()
                    .map(|a| self.kind(fr.info(a.expr).map_or(bench_check::ty::ERROR, |x| x.ty)))
                {
                    Some(TyKind::Int(f)) => Some(*f),
                    _ => None,
                };
                let x = match (from, &v) {
                    (Some(f), Val::Int(i)) => num::int_to_f64_rounded(f, *i),
                    _ => v.as_f64(),
                };
                if !(x >= *lo && x <= *hi) || (*int && x.fract() != 0.0) {
                    return Err(self.trap_at(fr.fid, bench_rt::TrapKind::Conversion, span));
                }
                // An `f32` range holds `f32` values "the same in every way" (`[range.type]`): the
                // result rounds to `f32`, after the compare (the operand is compared unrounded).
                Ok(match (int, f32) {
                    (true, _) => Val::Int(x as i64),
                    (_, true) => Val::F64(num::f32r(x)),
                    (false, false) => Val::F64(x),
                })
            }
            CallTarget::Unwrap => self.eval_unwrap(fr, id, ast_args),
            CallTarget::Site => self.eval_site(fr, ci.args[0].expr),
            CallTarget::Reads(kind) => self.eval_reads(fr, ci.args[0].expr, *kind),
            target => {
                let (vals, _) = self.eval_args(fr, ci, pre, false)?;
                self.construct(fr, id, target, ci, vals)
            }
        }
    }

    #[inline(never)]
    fn eval_args(&mut self, fr: &mut Frame<'a>, ci: &CallInfo, mut pre: Option<Val>, core: bool) -> R<Evaluated> {
        let mut vals = Vec::with_capacity(ci.args.len());
        let mut places = Vec::new();
        for (i, a) in ci.args.iter().enumerate() {
            if i == 0
                && let Some(v) = pre.take()
            {
                vals.push(v);
            } else if a.inout {
                let p = self.resolve_place(fr, a.expr)?;
                // A changing core function reads its other arguments before it changes the
                // receiver (`[decide.changing-call-reads]`), so the place is emptied only after
                // they have run.
                vals.push(if core {
                    Val::Unit
                } else {
                    self.place_op(fr, &p, Op::Take)?
                });
                places.push((i, p));
            } else {
                vals.push(self.eval(fr, a.expr)?);
            }
        }
        if core {
            for (i, p) in &places {
                vals[*i] = self.place_op(fr, p, Op::Take)?;
            }
        }
        Ok((vals, places))
    }

    /// Puts each `inout` argument's final value back in its place, whether the call gave a value
    /// or a failure; a trap ends the program, so nothing is stored for one.
    #[inline(never)]
    fn store_back(&mut self, fr: &mut Frame<'a>, places: Vec<(usize, Place)>, inouts: Vec<(usize, Val)>, r: R) -> R {
        if matches!(r, Err(Flow::Trap(_))) {
            return r;
        }
        for (i, v) in inouts {
            if let Some((_, p)) = places.iter().find(|(j, _)| *j == i) {
                self.place_op(fr, p, Op::Put(v))?;
            }
        }
        r
    }

    /// `unwrap(<a>, ..., <f>)` with an optional `else:`; every argument is evaluated, left to
    /// right.
    #[inline(never)]
    fn eval_unwrap(&mut self, fr: &mut Frame<'a>, id: ExprId, ast_args: &[bench_syntax::ast::Arg]) -> R {
        let site = (fr.fid, fr.span(id));
        let mut vals = Vec::new();
        let mut otherwise = None;
        for a in ast_args {
            let v = self.eval(fr, a.value)?;
            if a.label.as_deref() == Some("else") {
                otherwise = Some(v);
            } else {
                vals.push(v);
            }
        }
        let Some(f) = vals.pop() else {
            return Ok(Val::None);
        };
        if vals.iter().any(|v| matches!(v, Val::None)) {
            return Ok(otherwise.unwrap_or(Val::None));
        }
        self.call_value(&f, vals, site)
    }

    /// `int(x)`, `Char(n)`, `String(...)`, `Bytes(...)`, `Set(...)`, `List(n, f)`, `vec2(...)`.
    #[inline(never)]
    fn construct(&mut self, fr: &mut Frame<'a>, id: ExprId, target: &CallTarget, ci: &CallInfo, vals: Vec<Val>) -> R {
        let span = fr.span(id);
        let fid = fr.fid;
        let first = vals.first().cloned().unwrap_or(Val::Unit);
        match target {
            CallTarget::Convert(t) => {
                let to_f32 = matches!(self.kind(*t), TyKind::Float(FloatTy::F32));
                match (self.kind(*t), &first) {
                    (TyKind::Int(it), Val::Int(i)) => {
                        let from = match ci
                            .args
                            .first()
                            .map(|a| self.kind(fr.info(a.expr).map_or(bench_check::ty::ERROR, |x| x.ty)))
                        {
                            Some(TyKind::Int(f)) => *f,
                            _ => bench_check::IntTy::Int,
                        };
                        num::int_to_int(from, *it, *i).map(Val::Int)
                    }
                    (TyKind::Int(it), Val::F64(x)) => num::float_to_int(*it, *x).map(Val::Int),
                    (TyKind::Float(FloatTy::F64), Val::Int(i)) => {
                        let from = match ci
                            .args
                            .first()
                            .map(|a| self.kind(fr.info(a.expr).map_or(bench_check::ty::ERROR, |x| x.ty)))
                        {
                            Some(TyKind::Int(f)) => *f,
                            _ => bench_check::IntTy::Int,
                        };
                        num::int_to_f64(from, *i).map(Val::F64)
                    }
                    (TyKind::Float(_), v) => {
                        let x = v.as_f64();
                        Ok(Val::F64(if to_f32 { num::f32r(x) } else { x }))
                    }
                    _ => Ok(first),
                }
                .map_err(|k| self.trap_at(fid, k, span))
            }
            CallTarget::CharOf => Ok(u32::try_from(first.as_int())
                .ok()
                .and_then(char::from_u32)
                .map_or(Val::None, Val::Char)),
            CallTarget::StringFrom(StringFrom::Name) => Ok(first),
            CallTarget::StringFrom(kind) => {
                // A string made counts by code point; the source has at least as many items.
                let n = match &first {
                    Val::Bytes(b) => b.len(),
                    other => other.as_list().len(),
                };
                self.charge(n, fid, span)?;
                Ok(match kind {
                    StringFrom::Name => first.clone(),
                    StringFrom::Chars => Val::str(&first.as_list().iter().filter_map(char_of).collect::<String>()),
                    StringFrom::Utf8 => {
                        let bytes: Vec<u8> = match &first {
                            Val::Bytes(b) => b.to_vec(),
                            other => other.as_list().iter().map(|v| v.as_int() as u8).collect(),
                        };
                        String::from_utf8(bytes).map_or(Val::None, |s| Val::Str(Rc::new(s)))
                    }
                    StringFrom::Units => {
                        let units: Vec<u16> = first.as_list().iter().map(|v| v.as_int() as u16).collect();
                        num::decode_units(&units).map_or(Val::None, |s| Val::Str(Rc::new(s)))
                    }
                })
            }
            CallTarget::BytesOf => {
                let bytes: Vec<u8> = match &first {
                    Val::Bytes(b) => b.to_vec(),
                    other => other.as_list().iter().map(|v| v.as_int() as u8).collect(),
                };
                self.charge(bench_rt::bytes_cells(bytes.len()), fid, span)?;
                Ok(Val::bytes(bytes))
            }
            CallTarget::BytesCount => bench_rt::core_bytes::zeroed(self, first.as_int(), fid, span),
            CallTarget::SetOf => {
                let mut s: OrderedMap<Key, ()> = OrderedMap::new();
                for v in first.as_list() {
                    s.insert(Key(v.clone()), ());
                }
                self.charge(s.len(), fid, span)?;
                Ok(Val::Set(Rc::new(s)))
            }
            CallTarget::ListOf => {
                let n = first.as_int().max(0) as usize;
                self.charge(n, fid, span)?;
                let f = vals.get(1).cloned().unwrap_or(Val::Unit);
                let mut out = Vec::with_capacity(n.min(1 << 16));
                for i in 0..n {
                    out.push(self.call_value(&f, vec![Val::Int(i as i64)], (fid, span))?);
                }
                Ok(Val::list(out))
            }
            CallTarget::Vector(n) => {
                let mut a = [0.0; 4];
                for (slot, v) in a.iter_mut().zip(&vals) {
                    *slot = v.as_f64();
                }
                Ok(Val::Vec(*n, Rc::new(a)))
            }
            CallTarget::VectorF(n) => {
                let mut a = [0.0; 4];
                for (slot, v) in a.iter_mut().zip(&vals) {
                    *slot = v.as_f64();
                }
                Ok(Val::VecF(*n, Rc::new(a)))
            }
            // Each component rounds once, to nearest even (`[decide.vectors-f32]`).
            CallTarget::VecToF32(n) => match &first {
                Val::Vec(_, a) => Ok(Val::VecF(*n, Rc::new(a.map(num::f32r)))),
                _ => Err(self.internal(fid, span)),
            },
            CallTarget::VecToF64(n) => match &first {
                Val::VecF(_, a) => Ok(Val::Vec(*n, a.clone())),
                _ => Err(self.internal(fid, span)),
            },
            _ => {
                let _ = ci;
                Err(self.internal(fid, span))
            }
        }
    }
}

fn char_of(v: &Val) -> Option<char> {
    match v {
        Val::Char(c) => Some(*c),
        _ => None,
    }
}

/// `<r>.with(<field>: <v>, ...)` on a record or vector.
fn with_fields(mut recv: Val, fields: Vec<(usize, Val)>, derived: Option<&bench_check::Checked>) -> Val {
    match &mut recv {
        Val::Record(r) => {
            let rec = Rc::make_mut(r);
            for (i, v) in fields {
                rec.fields[i] = v;
            }
            if let Some(ck) = derived {
                rec.refresh(ck);
            }
        }
        Val::Vec(n, a) | Val::VecF(n, a) => {
            let arr = Rc::make_mut(a);
            for (i, v) in fields {
                arr[i] = v.as_f64();
            }
            // The lanes beyond the vector's size are not part of its value (the IR rebuilds from
            // `n` components), so a hidden NaN or `-0.0` does not outlive a `with`.
            arr[*n as usize..].fill(0.0);
        }
        _ => {}
    }
    recv
}
