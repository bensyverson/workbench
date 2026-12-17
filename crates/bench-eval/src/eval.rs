//! Expressions.

use crate::interp::{Frame, Machine};
use bench_check::{DeclInfo, DeclRef, FloatTy, IndexKind, Make, MakeKind, Prop, Res, TyKind};
use bench_rt::CoreHost;
use bench_rt::fmt::{self, Format};
use bench_rt::num;
use bench_rt::value::{FuncVal, Key, Rec, Val, val_cmp, val_eq};
use bench_rt::{Flow, R, TrapKind};
use bench_syntax::ast::{BinaryOp, Body, ExprId, ExprKind, StringPart, UnaryOp};
use std::cmp::Ordering;
use std::rc::Rc;
use wb_base::OrderedMap;

/// The most fields a record literal tracks on the stack (`Machine::make`).
const GIVEN_ON_STACK: usize = 32;

impl<'a> Machine<'a> {
    /// The spine of the interpreter: only the forms that recur on every call path stay here, so
    /// this frame is small (call depth is bounded by a budget, not by the native stack, and a
    /// 1 MiB stack must hold the whole budget).
    pub(crate) fn eval(&mut self, fr: &mut Frame<'a>, id: ExprId) -> R {
        if self.stack_spent() {
            return Err(self.trap_at(fr.fid, TrapKind::Depth, fr.span(id)));
        }
        self.eval_spine(fr, id)
    }

    fn eval_spine(&mut self, fr: &mut Frame<'a>, id: ExprId) -> R {
        let file = fr.file;
        match &file.parsed.ast[id].kind {
            ExprKind::Paren(inner) => self.eval(fr, *inner),
            ExprKind::Ident(_) => self.eval_name(fr, id),
            ExprKind::Binary { op, left, right } => self.eval_binary(fr, id, *op, *left, *right),
            ExprKind::Call { .. } => self.eval_call_expr(fr, id),
            _ => self.eval_rest(fr, id),
        }
    }

    #[inline(never)]
    fn eval_call_expr(&mut self, fr: &mut Frame<'a>, id: ExprId) -> R {
        let file = fr.file;
        let ExprKind::Call { callee, .. } = &file.parsed.ast[id].kind else {
            return Ok(Val::Unit);
        };
        let info = file.expr(id);
        let short = info.is_some_and(|i| i.short);
        match info.map(|i| &i.res) {
            Some(Res::Call(ci)) => {
                // A call in a `?.` chain gives `none` when its receiver does.
                if short && let ExprKind::Member { object, .. } = &file.parsed.ast[*callee].kind {
                    let recv = self.eval(fr, *object)?;
                    if matches!(recv, Val::None) {
                        return Ok(Val::None);
                    }
                    return self.eval_call(fr, id, ci, Some(recv));
                }
                self.eval_call(fr, id, ci, None)
            }
            Some(Res::Make(m)) => self.make(fr, m),
            Some(Res::Chain(_) | Res::Step(_)) => self.eval_chain(fr, id),
            Some(Res::NameFromText) => self.name_from_text(fr, id),
            _ => Err(self.internal(fr.fid, fr.span(id))),
        }
    }

    #[inline(never)]
    fn eval_rest(&mut self, fr: &mut Frame<'a>, id: ExprId) -> R {
        let file = fr.file;
        let e = &file.parsed.ast[id];
        let info = file.expr(id);
        let span = e.span;
        // A link of a `?.` chain gives `none` when the part before it did.
        let short = info.is_some_and(|i| i.short);
        if matches!(info.map(|i| &i.res), Some(Res::Path)) {
            return self.eval_path(fr, id);
        }
        match &e.kind {
            ExprKind::Int { value, raw } | ExprKind::Float { value, raw } => Ok(match info.map(|i| self.kind(i.ty)) {
                Some(TyKind::Float(FloatTy::F32)) => Val::F64(num::f32r(*value)),
                Some(TyKind::Float(_)) => Val::F64(*value),
                // A 64-bit literal is read from its digits: an `f64` holds 53 bits.
                Some(TyKind::Int(t)) if t.bits() == 64 => {
                    Val::Int(num::held(bench_syntax::lexer::int_value(raw, *value)))
                }
                _ => Val::Int(*value as i64),
            }),
            ExprKind::String(parts) => self.eval_string(fr, id, parts),
            ExprKind::Char(c) => Ok(c.map_or(Val::Unit, Val::Char)),
            ExprKind::Bool(b) => Ok(Val::Bool(*b)),
            ExprKind::None => Ok(Val::None),
            ExprKind::Ident(_) => self.eval_name(fr, id),
            ExprKind::Paren(inner) => self.eval(fr, *inner),
            ExprKind::Dot { .. } | ExprKind::AnonRecord(_) => match info.map(|i| &i.res) {
                Some(Res::EnumMember { decl, index }) => Ok(Val::Enum(*decl, *index)),
                Some(Res::Make(m)) => self.make(fr, m),
                Some(Res::Name) => Ok(Val::Str(Rc::new(match &e.kind {
                    ExprKind::Dot { name, .. } => name.clone(),
                    _ => String::new(),
                }))),
                _ => Err(self.internal(fr.fid, span)),
            },
            ExprKind::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for i in items {
                    out.push(self.eval(fr, *i)?);
                }
                Ok(self.collection_of(fr, id, out))
            }
            ExprKind::Map(pairs) => {
                let mut m: OrderedMap<Key, Val> = OrderedMap::new();
                for (k, v) in pairs {
                    let k = self.eval(fr, *k)?;
                    let v = self.eval(fr, *v)?;
                    m.insert(Key(k), v);
                }
                Ok(Val::Map(Rc::new(m)))
            }
            ExprKind::Collection(_) => Ok(self.collection_of(fr, id, Vec::new())),
            ExprKind::Tuple(items) => {
                let mut out = Vec::with_capacity(items.len());
                for i in items {
                    out.push(self.eval(fr, *i)?);
                }
                Ok(Val::Tuple(Rc::new(out)))
            }
            ExprKind::Lambda { .. } => self.make_lambda(fr, id),
            ExprKind::Unary { op, operand } => {
                let v = self.eval(fr, *operand)?;
                self.unary(fr, id, *op, v)
            }
            ExprKind::Try(inner) => match self.eval(fr, *inner) {
                Err(Flow::Fail(v)) => Err(Flow::Raise(v)),
                other => other,
            },
            ExprKind::Fail(inner) => {
                let v = self.eval(fr, *inner)?;
                Err(Flow::Raise(v))
            }
            ExprKind::Binary { op, left, right } => self.eval_binary(fr, id, *op, *left, *right),
            ExprKind::Is { operand, pattern } => {
                let v = self.eval(fr, *operand)?;
                let m = self.pat_matches(fr, *pattern, &crate::stmt::Subj::Plain(v))?;
                Ok(Val::Bool(m))
            }
            ExprKind::Member { object, optional, .. } => {
                match info.map(|i| &i.res) {
                    Some(Res::EnumMember { decl, index }) => return Ok(Val::Enum(*decl, *index)),
                    Some(Res::Make(m)) => return self.make(fr, m),
                    Some(Res::Handle(_) | Res::HandleCase { .. } | Res::Const(_) | Res::Func(_) | Res::CoreFn(_)) => {
                        return self.eval_name(fr, id);
                    }
                    Some(Res::Name | Res::NameCase { .. }) => {
                        if let Some(r) = self.eval_name_res(fr, id) {
                            return r;
                        }
                    }
                    _ => {}
                }
                if !*optional && !short {
                    let fr: &Frame<'a> = fr;
                    if let Some(o) = self.path_ref(fr, *object) {
                        return self.member(fr, id, o);
                    }
                }
                let o = self.eval(fr, *object)?;
                if (*optional || short) && matches!(o, Val::None) {
                    return Ok(Val::None);
                }
                self.member(fr, id, &o)
            }
            ExprKind::Call { .. } => self.eval_call_expr(fr, id),
            ExprKind::Index { object, index, default } => {
                // `page.out["<part>.<control>"]` is a handle, not a map read
                if matches!(info.map(|i| &i.res), Some(Res::Handle(_) | Res::HandleCase { .. })) {
                    return self.eval_name(fr, id);
                }
                let kind = match info.map(|i| &i.res) {
                    Some(Res::Index(k)) => *k,
                    _ => IndexKind::List,
                };
                // Both sides paths of locals (`xs[i]`): neither has an effect, so both are read in place.
                if default.is_none() && !short {
                    let fr: &Frame<'a> = fr;
                    if let (Some(o), Some(i)) = (self.path_ref(fr, *object), self.path_ref(fr, *index)) {
                        return self.index(fr, span, kind, o, i, None);
                    }
                }
                let o = self.eval(fr, *object)?;
                if short && matches!(o, Val::None) {
                    return Ok(Val::None);
                }
                let i = self.eval(fr, *index)?;
                // `[decide.map-default-lazy]`: the default runs only when the key is missing.
                let present = matches!((&o, kind), (Val::Map(m), IndexKind::Map) if m.contains_key(&Key(i.clone())));
                let d = match default {
                    Some(d) if !present => Some(self.eval(fr, *d)?),
                    _ => None,
                };
                self.index(fr, span, kind, &o, &i, d)
            }
            ExprKind::IfExpr { cond, then, otherwise } => {
                if self.eval(fr, *cond)?.as_bool() {
                    self.eval(fr, *then)
                } else {
                    self.eval(fr, *otherwise)
                }
            }
            ExprKind::MatchExpr { subject, arms } => {
                let kind = match info.map(|i| &i.res) {
                    Some(Res::Match(k)) => *k,
                    _ => bench_check::MatchKind::Union,
                };
                let at = self.select_arm(fr, *subject, arms, kind)?;
                match at.and_then(|i| arms.get(i)) {
                    Some(arm) => match arm.body {
                        Body::Expr(b) => self.eval(fr, b),
                        Body::Block(b) => self.exec_block(fr, b).map(|()| Val::Unit),
                    },
                    None => Err(self.internal(fr.fid, span)),
                }
            }
            ExprKind::Range { .. } | ExprKind::Bounds { .. } => Err(self.internal(fr.fid, span)),
        }
    }

    #[inline(never)]
    fn eval_name(&mut self, fr: &mut Frame<'a>, id: ExprId) -> R {
        match fr.info(id).map(|i| &i.res) {
            Some(Res::Local(l)) => Ok(fr.locals[l.0 as usize].clone()),
            Some(Res::Const(d)) => Ok(self.const_value(*d)),
            // A Control is its name (`[ui.names]`).
            Some(Res::Control(_)) => match &fr.file.parsed.ast[id].kind {
                ExprKind::Ident(n) => Ok(Val::Str(Rc::new(n.clone()))),
                _ => Err(self.internal(fr.fid, fr.span(id))),
            },
            Some(Res::Func(d)) => Ok(Val::Func(Rc::new(FuncVal::Fn(*d)))),
            Some(Res::CoreFn(d)) => Ok(Val::Func(Rc::new(FuncVal::Core(*d)))),
            Some(Res::Handle(h)) => Ok(self.handle_value(h)),
            Some(Res::HandleCase { case, union, inner }) => {
                let v = self.eval_res(fr, id, inner)?;
                Ok(Val::Case(Rc::new(Rec {
                    decl: *union,
                    index: *case,
                    fields: vec![v],
                })))
            }
            _ => match self.eval_name_res(fr, id) {
                Some(r) => r,
                None => Err(self.internal(fr.fid, fr.span(id))),
            },
        }
    }

    /// A handle as a value (`[wb.handles]`): a tuple `(kind, part, port, name?, field?)`. `kind` is
    /// `"part"`, `"in"`, `"out"`, `"frame"`, `"in.field"` or `"out.field"`; `part` is the name of the part's
    /// `let`; `port` is the port's name, the union case's or the frame's (empty for a part); `name` is the
    /// declared name of a port per declared name; `field` is a field handle's record field.
    fn handle_value(&self, h: &bench_check::HandleInfo) -> Val {
        use bench_check::HandleKind as K;
        let word = match h.kind {
            K::Part => "part",
            K::In => "in",
            K::Out => "out",
            K::Frame => "frame",
            K::View => "view",
            K::PageOut => "page.out",
            K::Field { input: true } => "in.field",
            K::Field { input: false } => "out.field",
        };
        let s = |t: &str| Val::Str(Rc::new(t.to_string()));
        let opt = |t: &Option<String>| t.as_deref().map_or(Val::None, s);
        Val::Tuple(Rc::new(vec![
            s(word),
            s(if h.kind == K::PageOut {
                "page"
            } else {
                &self.decl(h.part).head().name
            }),
            s(&h.port),
            opt(&h.name),
            opt(&h.field),
        ]))
    }

    /// The value an expression's resolution `res` gives (what a bare handle or slider written for a
    /// union's case holds, `[wb.bare-handles]`).
    fn eval_res(&mut self, fr: &mut Frame<'a>, id: ExprId, res: &Res) -> R {
        match res {
            Res::Handle(h) => Ok(self.handle_value(h)),
            Res::Const(d) => Ok(self.const_value(*d)),
            Res::Local(l) => Ok(fr.locals[l.0 as usize].clone()),
            _ => Err(self.internal(fr.fid, fr.span(id))),
        }
    }

    /// The param record a reference (`Val::Param`) names, as the param is now: `set_param` and
    /// the build keep it in `consts`.
    pub(crate) fn resolve_param(&self, id: bench_rt::ParamId) -> Option<&Val> {
        let d = self.ck.const_order.get(id.index())?;
        self.consts.get(d)
    }

    /// Notes that the `let` being computed read the value of param `id`.
    pub(crate) fn note_param_read(&mut self, id: bench_rt::ParamId) {
        if let Some(d) = self.building_decl {
            let read = (d, id.index());
            if !self.param_reads.contains(&read) {
                self.param_reads.push(read);
            }
        }
    }

    #[inline(never)]
    fn const_value(&self, d: DeclRef) -> Val {
        if let Some(r) = self.param_refs.get(&d) {
            return r.clone();
        }
        if d.file == self.ck.core_file {
            return match self.decl(d).head().name.as_str() {
                "pi" => Val::F64(bench_math::PI),
                "inf" => Val::F64(f64::INFINITY),
                _ => Val::F64(f64::NAN),
            };
        }
        match self.consts.get(&d) {
            Some(v) => v.clone(),
            None => {
                if self.files_phase {
                    self.unready.set(true);
                }
                Val::Unit
            }
        }
    }

    /// A list literal's items as the collection its place wants: a list, `Bytes`, or (for `[]`)
    /// an empty map or set.
    #[inline(never)]
    fn collection_of(&self, fr: &Frame<'a>, id: ExprId, items: Vec<Val>) -> Val {
        match fr.info(id).map(|i| self.kind(i.ty)) {
            Some(TyKind::Map(..)) => Val::Map(Rc::new(OrderedMap::new())),
            Some(TyKind::Set(_)) => Val::Set(Rc::new(OrderedMap::new())),
            Some(TyKind::Bytes) => Val::bytes(items.iter().map(|v| v.as_int() as u8).collect()),
            _ => Val::List(Rc::new(items)),
        }
    }

    #[inline(never)]
    fn make_lambda(&mut self, fr: &mut Frame<'a>, id: ExprId) -> R {
        let Some(Res::Lambda(li)) = fr.info(id).map(|i| &i.res) else {
            return Err(self.internal(fr.fid, fr.span(id)));
        };
        // Captured variables are copied when the lambda is made (`[decide.capture]`).
        let captures = li
            .captures
            .iter()
            .map(|l| (*l, fr.locals[l.0 as usize].clone()))
            .collect();
        Ok(Val::Func(Rc::new(FuncVal::Lambda {
            file: fr.fid,
            expr: id,
            captures,
            nlocals: fr.locals.len(),
        })))
    }

    /// A record or union case made with labels; fields left out take their default or `none`.
    #[inline(never)]
    pub(crate) fn make(&mut self, fr: &mut Frame<'a>, m: &Make) -> R {
        let (d, index, sigs) = match m.kind {
            MakeKind::Record(d) => match self.ck.decl(d) {
                Some(DeclInfo::Record { fields }) => (d, 0, fields),
                _ => return Ok(Val::Unit),
            },
            MakeKind::Case(d, i) => match self.ck.decl(d) {
                Some(DeclInfo::Union { cases }) => match cases.get(i as usize) {
                    Some(c) => (d, i, &c.fields),
                    None => return Ok(Val::Unit),
                },
                _ => return Ok(Val::Unit),
            },
        };
        // The fields go straight into the record's vector; which were given is kept beside it
        // (on the stack for a record of up to `GIVEN_ON_STACK` fields).
        let n = sigs.len();
        let mut out = vec![Val::None; n];
        let mut given_stack = [false; GIVEN_ON_STACK];
        let mut given_heap = Vec::new();
        let given: &mut [bool] = if n <= GIVEN_ON_STACK {
            &mut given_stack[..n]
        } else {
            given_heap.resize(n, false);
            &mut given_heap
        };
        for (fi, e) in &m.fields {
            out[*fi as usize] = self.eval(fr, *e)?;
            given[*fi as usize] = true;
        }
        for (i, sig) in sigs.iter().enumerate() {
            if !given[i]
                && let Some(e) = sig.default
            {
                out[i] = self.eval_default(d, e)?;
            }
        }
        let mut rec = Rec {
            decl: d,
            index,
            fields: out,
        };
        if self.has_derived {
            rec.refresh(self.ck);
        }
        let rec = Rc::new(rec);
        Ok(match m.kind {
            MakeKind::Record(_) => Val::Record(rec),
            MakeKind::Case(..) => Val::Case(rec),
        })
    }

    #[inline(never)]
    fn eval_string(&mut self, fr: &mut Frame<'a>, id: ExprId, parts: &[StringPart]) -> R {
        // The kit's `view` package keeps a gesture's record or value as the run made it, but only
        // while a `ui` entry runs under `call_ui` (a view, panel, extent, preview or action a host
        // reads): elsewhere the engines make text. `"{x}"` of a type parameter, alone, is `x`
        // itself (the checker lets only that package print one).
        if let [StringPart::Interp { expr, .. }] = parts
            && self.in_ui
            && fr.file.pkg.as_deref() == Some("view")
            && matches!(fr.info(*expr).map(|i| self.kind(i.ty)), Some(TyKind::Param(_)))
        {
            return self.eval(fr, *expr);
        }
        let mut out = String::new();
        for p in parts {
            match p {
                StringPart::Text { value, .. } => out.push_str(value),
                StringPart::Interp { expr, format, .. } => {
                    let v = self.eval(fr, *expr)?;
                    out.push_str(&self.print(fr, *expr, &v, format.as_deref())?);
                }
            }
        }
        // A literal costs nothing; an interpolation makes a string, one cell per code point.
        if parts.iter().any(|p| matches!(p, StringPart::Interp { .. })) {
            self.charge(out.chars().count(), fr.fid, fr.span(id))?;
        }
        Ok(Val::Str(Rc::new(out)))
    }

    /// `[settle.print-word]`: a value as text in an interpolation.
    #[inline(never)]
    fn print(&self, fr: &Frame<'a>, expr: ExprId, v: &Val, spec: Option<&str>) -> R<String> {
        let f = spec.map(Format::parse).unwrap_or_default();
        // The decimals are cells the text will cost: stop before expanding them, not after.
        if let Some(n) = f.decimals {
            self.guard(n, fr.fid, fr.span(expr))?;
        }
        let f32_ty = matches!(
            fr.info(expr).map(|i| self.kind(i.ty)),
            Some(TyKind::Float(FloatTy::F32))
        );
        let text = match v {
            Val::Int(i) => match (fr.info(expr).map(|i| self.kind(i.ty)), f.hex, f.decimals) {
                // `[str.hex]`: two's complement at the type's width; a type it cannot read is `i64`'s.
                (Some(TyKind::Int(t)), Some(h), _) => fmt::to_hex(num::read(*t, *i), t.bits(), h.upper, h.pad),
                (_, Some(h), _) => fmt::to_hex(i128::from(*i), 64, h.upper, h.pad),
                (Some(TyKind::Int(t)), None, Some(n)) => fmt::int_to_fixed(num::read(*t, *i), n),
                (_, None, Some(n)) => fmt::to_fixed(*i as f64, n),
                (Some(TyKind::Int(t)), None, None) => num::read(*t, *i).to_string(),
                (_, None, None) => i.to_string(),
            },
            Val::F64(x) => match f.decimals {
                Some(n) => fmt::to_fixed(*x, n),
                None if f32_ty => fmt::js_f32(*x),
                None => fmt::js_f64(*x),
            },
            Val::Str(s) => return Ok(s.to_string()),
            Val::Char(c) => return Ok(c.to_string()),
            Val::Bool(b) => return Ok(b.to_string()),
            Val::Enum(d, i) => {
                return Ok(match self.ck.decl(*d) {
                    Some(DeclInfo::Enum { members }) => members.get(*i as usize).cloned().unwrap_or_default(),
                    _ => String::new(),
                });
            }
            other => return Ok(other.show()),
        };
        Ok(if f.commas { fmt::group_commas(&text) } else { text })
    }

    #[inline(never)]
    fn unary(&mut self, fr: &Frame<'a>, id: ExprId, op: UnaryOp, v: Val) -> R {
        let span = fr.span(id);
        let ty = fr.info(id).map(|i| self.kind(i.ty));
        match (op, &v, ty) {
            (UnaryOp::Not, Val::Bool(b), _) => Ok(Val::Bool(!b)),
            (UnaryOp::Neg, Val::F64(x), _) => Ok(Val::F64(-x)),
            (UnaryOp::Neg, Val::Int(i), Some(TyKind::Int(t))) => num::int_neg(*t, *i)
                .map(Val::Int)
                .map_err(|k| self.trap_at(fr.fid, k, span)),
            (UnaryOp::Neg, Val::Vec(n, a), _) => Ok(Val::Vec(*n, Rc::new([-a[0], -a[1], -a[2], -a[3]]))),
            (UnaryOp::Neg, Val::VecF(n, a), _) => Ok(Val::VecF(*n, Rc::new([-a[0], -a[1], -a[2], -a[3]]))),
            (UnaryOp::BitNot, Val::Int(i), Some(TyKind::Int(t))) => Ok(Val::Int(num::int_not(*t, *i))),
            _ => Ok(v),
        }
    }

    fn eval_binary(&mut self, fr: &mut Frame<'a>, id: ExprId, op: BinaryOp, l: ExprId, r: ExprId) -> R {
        match op {
            BinaryOp::And => {
                return Ok(Val::Bool(self.eval(fr, l)?.as_bool() && self.eval(fr, r)?.as_bool()));
            }
            BinaryOp::Or => {
                return Ok(Val::Bool(self.eval(fr, l)?.as_bool() || self.eval(fr, r)?.as_bool()));
            }
            BinaryOp::Coalesce => {
                let a = self.eval(fr, l)?;
                return if matches!(a, Val::None) {
                    self.eval(fr, r)
                } else {
                    Ok(a)
                };
            }
            _ => {}
        }
        let a = self.eval(fr, l)?;
        let b = self.eval(fr, r)?;
        match (&a, &b) {
            (Val::F64(x), Val::F64(y)) => return Ok(self.float_binary(fr, id, op, *x, *y)),
            (Val::Int(x), Val::Int(y)) => return self.int_binary(fr, id, l, op, *x, *y),
            _ => {}
        }
        let ord = |want: &[Ordering]| Ok(Val::Bool(val_cmp(&a, &b).is_some_and(|o| want.contains(&o))));
        match op {
            BinaryOp::Eq => Ok(Val::Bool(val_eq(&a, &b))),
            BinaryOp::Ne => Ok(Val::Bool(!val_eq(&a, &b))),
            BinaryOp::Lt => ord(&[Ordering::Less]),
            BinaryOp::Le => ord(&[Ordering::Less, Ordering::Equal]),
            BinaryOp::Gt => ord(&[Ordering::Greater]),
            BinaryOp::Ge => ord(&[Ordering::Greater, Ordering::Equal]),
            _ => {
                let ty = fr.info(id).map_or(bench_check::ty::ERROR, |i| i.ty);
                self.arith(fr.fid, fr.span(id), ty, op, a, b)
            }
        }
    }

    /// A binary operator on two floats: what `val_eq`, `val_cmp` and `arith` give for them,
    /// without moving the operands through those.
    fn float_binary(&self, fr: &Frame<'a>, id: ExprId, op: BinaryOp, x: f64, y: f64) -> Val {
        match op {
            BinaryOp::Eq => Val::Bool(x == y),
            BinaryOp::Ne => Val::Bool(x != y),
            BinaryOp::Lt => Val::Bool(x < y),
            BinaryOp::Le => Val::Bool(x <= y),
            BinaryOp::Gt => Val::Bool(x > y),
            BinaryOp::Ge => Val::Bool(x >= y),
            _ => {
                let f32_ty = fr
                    .info(id)
                    .is_some_and(|i| matches!(self.kind(i.ty), TyKind::Float(FloatTy::F32)));
                Val::F64(num::float_binop(op, f32_ty, x, y))
            }
        }
    }

    /// A binary operator on two integers: what `val_eq`, `val_cmp` and `arith` give for them.
    fn int_binary(&self, fr: &Frame<'a>, id: ExprId, l: ExprId, op: BinaryOp, x: i64, y: i64) -> R {
        // A `u64` is held as its bits, so an order reads the operands' type.
        let ord = || {
            let t = match fr.info(l).map(|i| self.kind(i.ty)) {
                Some(TyKind::Int(t)) => *t,
                _ => bench_check::IntTy::Int,
            };
            num::int_cmp(t, x, y)
        };
        Ok(Val::Bool(match op {
            BinaryOp::Eq => x == y,
            BinaryOp::Ne => x != y,
            BinaryOp::Lt => ord().is_lt(),
            BinaryOp::Le => ord().is_le(),
            BinaryOp::Gt => ord().is_gt(),
            BinaryOp::Ge => ord().is_ge(),
            _ => {
                let t = match fr.info(id).map(|i| self.kind(i.ty)) {
                    Some(TyKind::Int(t)) => *t,
                    _ => bench_check::IntTy::Int,
                };
                return num::int_binop(op, t, x, y)
                    .map(Val::Int)
                    .map_err(|k| self.trap_at(fr.fid, k, fr.span(id)));
            }
        }))
    }

    /// An arithmetic operator on two values whose result has type `ty`.
    #[inline(never)]
    pub(crate) fn arith(
        &mut self,
        fid: bench_check::FileId,
        span: wb_base::Span,
        ty: bench_check::TyId,
        op: BinaryOp,
        mut a: Val,
        b: Val,
    ) -> R {
        let trap = |s: &Self, k| s.trap_at(fid, k, span);
        let kind = self.kind(ty);
        // `a` is changed in place where it can be: a `Val` has a `Drop`, so it is not matched by value.
        Ok(match (&mut a, &b) {
            (Val::Int(x), Val::Int(y)) => match kind {
                TyKind::Int(t) => Val::Int(num::int_binop(op, *t, *x, *y).map_err(|k| trap(self, k))?),
                _ => Val::Int(num::int_binop(op, bench_check::IntTy::Int, *x, *y).map_err(|k| trap(self, k))?),
            },
            (Val::F64(x), Val::F64(y)) => Val::F64(num::float_binop(
                op,
                matches!(kind, TyKind::Float(FloatTy::F32)),
                *x,
                *y,
            )),
            (Val::Str(x), Val::Str(y)) => {
                // Only what is added counts: one cell per code point.
                self.charge(y.chars().count(), fid, span)?;
                let mut s = std::mem::take(Rc::make_mut(x));
                s.push_str(y);
                Val::Str(Rc::new(s))
            }
            (Val::List(x), Val::List(y)) => {
                let mut xs = std::mem::take(Rc::make_mut(x));
                xs.extend(y.iter().cloned());
                if let TyKind::List { max: Some(m), .. } = kind
                    && xs.len() as u64 > *m
                {
                    return Err(trap(self, TrapKind::Capacity));
                }
                self.charge(y.len(), fid, span)?;
                Val::List(Rc::new(xs))
            }
            (Val::Bytes(x), Val::Bytes(y)) => {
                // Only what is added counts: one cell per 16 bytes, rounded up.
                self.charge(bench_rt::bytes_cells(y.len()), fid, span)?;
                let mut xs = std::mem::take(Rc::make_mut(x));
                xs.extend_from_slice(y);
                Val::bytes(xs)
            }
            (Val::Vec(n, x), Val::Vec(_, y)) => {
                let f = |i: usize| match op {
                    BinaryOp::Add => x[i] + y[i],
                    _ => x[i] - y[i],
                };
                Val::Vec(*n, Rc::new([f(0), f(1), f(2), f(3)]))
            }
            (Val::Vec(n, x), Val::F64(t)) => {
                let f = |i: usize| match op {
                    BinaryOp::Mul => x[i] * t,
                    _ => x[i] / t,
                };
                Val::Vec(*n, Rc::new([f(0), f(1), f(2), f(3)]))
            }
            (Val::F64(t), Val::Vec(n, x)) => Val::Vec(*n, Rc::new([*t * x[0], *t * x[1], *t * x[2], *t * x[3]])),
            // Each component operation rounds its result to `f32` (`[settle.float-edges]`).
            (Val::VecF(n, x), Val::VecF(_, y)) => {
                let f = |i: usize| {
                    num::f32r(match op {
                        BinaryOp::Add => x[i] + y[i],
                        _ => x[i] - y[i],
                    })
                };
                Val::VecF(*n, Rc::new([f(0), f(1), f(2), f(3)]))
            }
            (Val::VecF(n, x), Val::F64(t)) => {
                let f = |i: usize| {
                    num::f32r(match op {
                        BinaryOp::Mul => x[i] * t,
                        _ => x[i] / t,
                    })
                };
                Val::VecF(*n, Rc::new([f(0), f(1), f(2), f(3)]))
            }
            (Val::F64(t), Val::VecF(n, x)) => Val::VecF(*n, Rc::new([0, 1, 2, 3].map(|i| num::f32r(*t * x[i])))),
            _ => return Ok(a),
        })
    }

    /// A path of field reads on a local, borrowed from the frame: what a member read reads
    /// without cloning each handle on the way. Evaluating such a path has no effect, so reading
    /// it in place gives the same value. `None` for any other form, and for a link the ordinary
    /// path must take (an optional link, a derived field, a field that is `none`, which may be an
    /// unset required one); the caller then evaluates the expression.
    fn path_ref<'f>(&self, fr: &'f Frame<'a>, id: ExprId) -> Option<&'f Val> {
        match &fr.file.parsed.ast[id].kind {
            ExprKind::Paren(inner) => self.path_ref(fr, *inner),
            ExprKind::Ident(_) => match fr.info(id)?.res {
                Res::Local(l) => fr.locals.get(l.0 as usize),
                _ => None,
            },
            ExprKind::Member {
                object,
                optional: false,
                ..
            } => {
                let info = fr.info(id)?;
                let Res::Field(i) = info.res else { return None };
                if info.short {
                    return None;
                }
                let Val::Record(r) = self.path_ref(fr, *object)? else {
                    return None;
                };
                let v = r.fields.get(i as usize)?;
                let derived = self.has_derived
                    && matches!(self.ck.decl(r.decl), Some(DeclInfo::Record { fields })
                        if fields.get(i as usize).is_some_and(|f| f.derived.is_some()));
                (!matches!(v, Val::None) && !derived).then_some(v)
            }
            _ => None,
        }
    }

    /// `<o>.<member>` for a field, tuple item, vector component or property.
    #[inline(never)]
    fn member(&mut self, fr: &Frame<'a>, id: ExprId, o: &Val) -> R {
        let span = fr.span(id);
        let res = fr.info(id).map(|i| &i.res);
        // A param reference reads the param as it is now.
        let live = match o {
            Val::Param(id, _) => {
                self.note_param_read(*id);
                self.resolve_param(*id).cloned()
            }
            _ => None,
        };
        let o = live.as_ref().unwrap_or(o);
        Ok(match (res, o) {
            (Some(Res::Field(i)), Val::Record(r)) => {
                let v = &r.fields[*i as usize];
                // A step function sees the chain so far (`[decide.partial-builder]`): a required
                // field not yet called is `none` though its type is no optional.
                let unset = matches!(v, Val::None)
                    && self
                        .ck
                        .builders
                        .get(&r.decl)
                        .and_then(|s| s.get(*i as usize))
                        .is_some_and(|s| s.required);
                if unset {
                    return Err(self.trap_at(fr.fid, TrapKind::Unset, span));
                }
                // Only a record with a derived field reads one through its path.
                if self.has_derived {
                    r.field(self.ck, *i as usize)
                } else {
                    v.clone()
                }
            }
            (Some(Res::TupleItem(i)), Val::Tuple(t)) => t[*i as usize].clone(),
            (Some(Res::VecComponent(i)), Val::Vec(_, a) | Val::VecF(_, a)) => Val::F64(a[*i as usize]),
            (Some(Res::Property(Prop::Name)), Val::Record(r)) if self.builder_fields(o).is_some() => {
                r.fields[self.builder_fields(o).unwrap_or(0)].clone()
            }
            (Some(Res::Property(p)), _) => self.property(fr.fid, span, *p, o)?,
            (Some(Res::NameEntry), Val::Str(name)) => {
                let kind = match &fr.file.parsed.ast[id].kind {
                    ExprKind::Member { object, .. } => fr.info(*object).map(|i| self.kind(i.ty)),
                    _ => None,
                };
                match kind {
                    Some(TyKind::NameKind(k)) => match self.name_entry(*k, name) {
                        Some(v) => v,
                        None => return Err(self.internal(fr.fid, span)),
                    },
                    _ => return Err(self.internal(fr.fid, span)),
                }
            }
            _ => return Err(self.internal(fr.fid, span)),
        })
    }

    #[inline(never)]
    fn index(
        &mut self,
        fr: &Frame<'a>,
        span: wb_base::Span,
        kind: IndexKind,
        o: &Val,
        i: &Val,
        default: Option<Val>,
    ) -> R {
        match (kind, o) {
            (IndexKind::Map | IndexKind::MapKnown, Val::Map(m)) => Ok(match (m.get(&Key(i.clone())), default) {
                (Some(v), _) => v.clone(),
                (None, Some(d)) => d,
                (None, None) => Val::None,
            }),
            (_, Val::List(xs)) => match usize::try_from(i.as_int()).ok().and_then(|k| xs.get(k)) {
                Some(v) => Ok(v.clone()),
                None => Err(self.trap_at(fr.fid, TrapKind::Index, span)),
            },
            (_, Val::Bytes(b)) => match usize::try_from(i.as_int()).ok().and_then(|k| b.get(k)) {
                Some(v) => Ok(Val::Int(i64::from(*v))),
                None => Err(self.trap_at(fr.fid, TrapKind::Index, span)),
            },
            (_, Val::Vec(n, a) | Val::VecF(n, a)) => {
                match usize::try_from(i.as_int()).ok().filter(|k| *k < *n as usize) {
                    Some(k) => Ok(Val::F64(a[k])),
                    None => Err(self.trap_at(fr.fid, TrapKind::Index, span)),
                }
            }
            _ => Err(self.internal(fr.fid, span)),
        }
    }
}
