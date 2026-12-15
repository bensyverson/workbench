//! Expressions. Lowering reads each node's type and resolution from the checker's tables; an
//! implicit `T` to `T?` or list-max widening becomes an explicit `Wrap` or `Retype`; a use the
//! flow pass proved present becomes `Unwrap`; whatever cannot stand inside an expression (a
//! failing call, an `if` with statements in an arm) is hoisted ahead of it, earlier operands
//! spilled so the evaluation order the source wrote still holds.

use super::R;
use super::fx::Fx;
use crate::ir::*;
use crate::types::{FloatTy, Ty, TypeId};
use bench_check::{ExprInfo, Make, MakeKind, Prop, Res};
use bench_syntax::ast::{BinaryOp, ExprId as AExpr, ExprKind as K, StringPart, UnaryOp};
use wb_base::Span;

impl Fx<'_, '_> {
    /// An expression, opened (`Unwrap`) where flow proved an optional present.
    pub fn expr(&mut self, id: AExpr) -> R<ExprId> {
        if let Some((x, opened)) = self.receiver
            && x == id
        {
            self.receiver = None;
            return Ok(opened);
        }
        let sp = self.espan(id);
        self.at(sp);
        self.lw.check_stack(super::src_span(self.file, sp))?;
        let mut e = self.expr_inner(id)?;
        // A read of a typed name's value holds the kind's union; where the checker knows the
        // entry's type (`m[c]` with `c: Col<f64>` is an `f64?`) the value is unwrapped here.
        let held = self.ety(e);
        let is_nv = |fx: &Self, t: TypeId| match fx.kind(t) {
            Ty::Opt(i) => fx.is_nv(i),
            k => k.is_name_value(),
        };
        if is_nv(self, held) {
            let want = self.ty(self.info(id)?.ty, sp)?;
            if let Some(c) = self.nv_convert(e, want) {
                e = c;
            }
        }
        if self.narrowed(id)
            && let Ty::Opt(inner) = self.kind(self.ety(e))
        {
            self.at(sp);
            return Ok(self.e(inner, ExprKind::Unwrap(e)));
        }
        Ok(e)
    }

    /// An expression where a `to` is wanted.
    pub fn expr_as(&mut self, id: AExpr, to: TypeId) -> R<ExprId> {
        // The use's type, for an expression that produces none (a fail operand's placeholder).
        let prev = self.want_to.replace(to);
        let e = self.expr(id)?;
        self.want_to = prev;
        let sp = self.espan(id);
        self.at(sp);
        Ok(self.coerce(e, to))
    }

    /// Like [`Fx::expr_as`], but `None` when the expression ends the function (`fail(...)`),
    /// after emitting that failure.
    pub fn arm_value(&mut self, id: AExpr, to: TypeId) -> R<Option<ExprId>> {
        let mut x = id;
        while let K::Paren(i) = &self.cfile().parsed.ast[x].kind {
            x = *i;
        }
        if let K::Fail(inner) = &self.cfile().parsed.ast[x].kind {
            self.fail_stmt(x, *inner)?;
            return Ok(None);
        }
        // An arm of an `if` or `match` that chooses a function value: its value is a case of the
        // closure union (the union's type is the arm's expected type only there).
        if let Some(u) = self.fn_choice
            && self.lw.unions[u].ty == to
        {
            let fv = self.fnval_of(id)?;
            let fv = self.defunctionalize(fv, u)?;
            let sp = self.espan(id);
            self.at(sp);
            return Ok(Some(self.e(to, ExprKind::Local(fv.vals[0]))));
        }
        Ok(Some(self.expr_as(id, to)?))
    }

    pub fn fail_stmt(&mut self, at: AExpr, arg: AExpr) -> R<()> {
        let Some(ft) = self.fails else {
            return Err(self.internal(self.espan(at), "fail in a function that cannot fail"));
        };
        let v = self.expr_as(arg, ft)?;
        let sp = self.espan(at);
        self.at(sp);
        self.emit(StmtKind::Fail(v));
        Ok(())
    }

    fn expr_inner(&mut self, id: AExpr) -> R<ExprId> {
        let c = self.cfile();
        let info = self.info(id)?;
        let sp = self.espan(id);
        // `unit?` (a unit call in a `?.` chain) has no IR type; the chain lowers it as statements.
        let ck: &bench_check::Checked = self.c;
        let unit_chain = ck
            .types
            .optional_inner(info.ty)
            .is_some_and(|i| matches!(ck.types.kind(i), bench_check::TyKind::Unit));
        let ty = if unit_chain { None } else { self.ty(info.ty, sp).ok() };
        let node = &c.parsed.ast[id].kind;
        // An expression the checker gave no type because a fail stands inside it (an operand
        // the fail refused makes the expression's type unknown) carries no type into a position
        // that wants one: a unary's, a list's, a map's or a tuple's own type, a member's or an
        // index's object. Such a position refuses it by name, as the bare `fail(...)` refusal
        // does. A fail binary (Binary) lowers where its position serves it, a fail-made-unknown
        // local's read (Ident) where its use serves it, and a Paren recurses.
        if ty.is_none() && !matches!(node, K::Binary { .. } | K::Ident(_) | K::Paren(_)) && self.no_type_from_fail(id) {
            return Err(self.unsupported(sp, "`fail(...)` inside a larger expression"));
        }
        // The checker's resolutions that stand for a whole expression.
        match &info.res {
            Res::EnumMember { index, .. } => {
                let t = self.need(ty, sp)?;
                return Ok(self.e(t, ExprKind::Member(*index)));
            }
            Res::Make(m) => {
                let m = m.clone();
                return self.make(id, &m);
            }
            Res::Const(d) if d.file == self.c.core_file => {
                let t = self.need(ty, sp)?;
                let name = self.decl_name(*d);
                let v = match name {
                    "pi" => bench_math::PI,
                    "inf" => f64::INFINITY,
                    "nan" => f64::NAN,
                    _ => return Err(self.internal(sp, "a core constant lowering does not know")),
                };
                return Ok(self.e(t, ExprKind::Lit(Value::F64(v))));
            }
            Res::Const(d) => return self.constant(*d, sp),
            Res::Name => {
                let t = self.need(ty, sp)?;
                return self.name_literal(id, t, sp);
            }
            Res::NameFromText => {
                let t = self.need(ty, sp)?;
                return self.name_from_text(id, t, sp);
            }
            Res::Lambda(_) | Res::Func(_) | Res::CoreFn(_) => return self.fn_value(id, sp),
            _ => {}
        }
        match node {
            K::Bounds { .. } => Err(self.unsupported(sp, "`in:` bounds (Bench stage 2)")),
            K::Int { value, raw } => self.int_literal(*value, raw, self.need(ty, sp)?),
            K::Float { value, .. } => self.number(*value, self.need(ty, sp)?),
            K::Bool(b) => {
                let t = self.need(ty, sp)?;
                Ok(self.e(t, ExprKind::Lit(Value::Bool(*b))))
            }
            K::Char(Some(ch)) => {
                let t = self.need(ty, sp)?;
                Ok(self.e(t, ExprKind::Lit(Value::Char(*ch))))
            }
            K::Char(None) => Err(self.internal(sp, "a malformed character literal")),
            K::None => {
                let t = self.need(ty, sp)?;
                Ok(self.e(t, ExprKind::None))
            }
            K::String(parts) => self.string(parts, sp),
            K::Ident(_) => match &info.res {
                Res::Local(l) => {
                    // A function bound to the name (a `let`, a parameter) has no local of its
                    // own: read as a value, it is made into a case of its signature's union.
                    if self.fvals.contains_key(l) && !self.locals.contains_key(l) {
                        return self.fn_value(id, sp);
                    }
                    let l = self.local_ref(*l, sp)?;
                    let t = match ty {
                        Some(t) => t,
                        // An error-typed local (a fail operand made it unknown): its value
                        // never exists — the failure rose where the fail stood — so the read
                        // is the same unreachable placeholder, at the type the use wants when
                        // it is known, else the local's own.
                        None => {
                            let t = self.want_to.unwrap_or_else(|| self.fb.local_ty(l));
                            let opt = self.tys().opt(t);
                            let none = self.e(opt, ExprKind::None);
                            return Ok(self.e(t, ExprKind::Unwrap(none)));
                        }
                    };
                    Ok(self.e(t, ExprKind::Local(l)))
                }
                _ => Err(self.unsupported(sp, "a name that is not a local or constant")),
            },
            K::Paren(i) => self.expr(*i),
            K::List(xs) => self.list(id, xs, ty, sp),
            K::Map(entries) => self.map_lit(entries, ty, sp),
            K::Collection(_) => {
                let t = self.need(ty, sp)?;
                let v = match self.kind(t) {
                    Ty::List { .. } => Value::List(Vec::new()),
                    Ty::Map { .. } => Value::Map(Vec::new()),
                    Ty::Set { .. } => Value::Set(Vec::new()),
                    _ => return Err(self.internal(sp, "an empty collection of another type")),
                };
                Ok(self.e(t, ExprKind::Lit(v)))
            }
            K::Tuple(xs) => {
                let t = self.need(ty, sp)?;
                let Ty::Tuple(items) = self.kind(t) else {
                    return Err(self.internal(sp, "a tuple expression of another type"));
                };
                let xs: Vec<(AExpr, TypeId)> = xs.iter().copied().zip(items).collect();
                let es = self.in_order(&xs, |fx, (x, it)| fx.expr_as(x, it))?;
                self.at(sp);
                Ok(self.e(t, ExprKind::MakeTuple(es)))
            }
            K::Unary { op, operand } => self.unary(*op, *operand, self.need(ty, sp)?, sp),
            K::Try(inner) => self.try_expr(*inner, sp),
            K::Binary { op, left, right } => {
                let (op, left, right) = (*op, *left, *right);
                match op {
                    // &&, || and ?? are lazy: a fail in their right operand rises only when
                    // the branch does, through arm_value (?? already takes it there).
                    BinaryOp::And | BinaryOp::Or | BinaryOp::Coalesce => {
                        // A lazy binary the checker gave no type (a fail left an operand
                        // unknown, a `??`'s left among them) carries no type to its arms: the
                        // position refuses it by name, as the bare `fail(...)` does.
                        if ty.is_none() && self.no_type_from_fail(id) {
                            return Err(self.unsupported(sp, "`fail(...)` inside a larger expression"));
                        }
                        self.binary(op, left, right, self.need(ty, sp)?, sp)
                    }
                    // An eager binary with a fail operand: the failure rises where the fail
                    // stands, and the checker gives the expression no type when an arithmetic
                    // operand was refused, so need cannot type it.
                    _ if ty.is_none() || self.fail_operand(left) || self.fail_operand(right) => {
                        self.binary_fail(op, left, right, ty, sp)
                    }
                    _ => self.binary(op, left, right, self.need(ty, sp)?, sp),
                }
            }
            K::Is { operand, pattern } => self.is_expr(*operand, *pattern, sp),
            K::Member { object, name, optional } => self.member(id, *object, name, *optional, info, sp),
            K::Call { callee, .. } => {
                self.callee = Some(*callee);
                self.call_node = Some(id);
                self.call(info, sp)
            }
            K::Index { object, index, default } => {
                // An index where an integer is wanted refuses an expression whose type a
                // fail inside it left unknown: the placeholder carries no such type. A map
                // read's key is another thing: the key never runs (the failure rose where
                // the fail stands), so it lowers.
                let integer_index = !matches!(
                    &info.res,
                    Res::Index(bench_check::IndexKind::Map | bench_check::IndexKind::MapKnown)
                );
                if integer_index {
                    self.refuse_fail_position(*index)?;
                }
                self.index(id, *object, *index, *default, info, sp)
            }
            K::Fail(_) => Err(self.unsupported(sp, "`fail(...)` inside a larger expression")),
            K::IfExpr { cond, then, otherwise } => {
                self.refuse_fail_position(*cond)?;
                let t = self.need(ty, sp)?;
                let cond = self.expr(*cond)?;
                let (then, otherwise) = (*then, *otherwise);
                self.cond_value(cond, t, sp, |fx| fx.arm_value(then, t), |fx| fx.arm_value(otherwise, t))
            }
            K::MatchExpr { subject, arms } => {
                let t = self.need(ty, sp)?;
                self.match_expr(*subject, arms, id, t, sp)
            }
            K::Dot { .. } | K::AnonRecord(_) => Err(self.internal(sp, "a constructor with no resolution")),
            K::Lambda { .. } => Err(self.internal(sp, "a lambda the checker did not resolve")),
            K::Range { .. } => Err(self.internal(sp, "a range outside a `for`")),
        }
    }

    fn need(&self, ty: Option<TypeId>, sp: Span) -> R<TypeId> {
        ty.ok_or_else(|| self.internal(sp, "an expression with no lowerable type"))
    }

    /// An integer literal: a 64-bit one is read from its digits (an `f64` holds 53 bits).
    fn int_literal(&mut self, v: f64, raw: &str, t: TypeId) -> R<ExprId> {
        let inner = match self.kind(t) {
            Ty::Opt(i) => i,
            _ => t,
        };
        if let Ty::Int(it) = self.kind(inner)
            && it.bits() == 64
        {
            let held = bench_syntax::lexer::int_value(raw, v) as i64;
            let e = self.e(inner, ExprKind::Lit(Value::Int(held)));
            return Ok(if inner != t { self.e(t, ExprKind::Wrap(e)) } else { e });
        }
        self.number(v, t)
    }

    /// A number literal, typed by where it stands.
    fn number(&mut self, v: f64, t: TypeId) -> R<ExprId> {
        let (inner, wrap) = match self.kind(t) {
            Ty::Opt(i) => (i, true),
            _ => (t, false),
        };
        let val = match self.kind(inner) {
            Ty::Int(_) => Value::Int(v as i64),
            Ty::Float(FloatTy::F64) => Value::F64(v),
            Ty::Float(FloatTy::F32) => Value::F32(v as f32),
            _ => return Err(self.internal(Span::new(0, 0), "a number literal of a non-number type")),
        };
        let e = self.e(inner, ExprKind::Lit(val));
        Ok(if wrap { self.e(t, ExprKind::Wrap(e)) } else { e })
    }

    fn string(&mut self, parts: &[StringPart], sp: Span) -> R<ExprId> {
        let str_ = self.tys().str_();
        if parts.iter().all(|p| matches!(p, StringPart::Text { .. })) {
            let text: String = parts
                .iter()
                .map(|p| match p {
                    StringPart::Text { value, .. } => value.as_str(),
                    StringPart::Interp { .. } => "",
                })
                .collect();
            return Ok(self.e(str_, ExprKind::Lit(Value::Str(text))));
        }
        let items: Vec<&StringPart> = parts.iter().collect();
        let es = self.in_order(&items, |fx, p| match p {
            StringPart::Text { value, span } => {
                fx.at(*span);
                Ok(fx.e(str_, ExprKind::Lit(Value::Str(value.clone()))))
            }
            StringPart::Interp { expr, format, span } => {
                let v = fx.expr(*expr)?;
                fx.at(*span);
                Ok(match format {
                    None => fx.e(
                        str_,
                        ExprKind::Prim {
                            op: PrimOp::new("show"),
                            args: vec![v],
                        },
                    ),
                    Some(spec) => {
                        // The decimals' cell guard is reported at the expression, as bench-eval does.
                        let at = fx.espan(*expr);
                        fx.at(at);
                        let s = fx.e(str_, ExprKind::Lit(Value::Str(spec.clone())));
                        fx.e(
                            str_,
                            ExprKind::Prim {
                                op: PrimOp::new("format"),
                                args: vec![v, s],
                            },
                        )
                    }
                })
            }
        })?;
        self.at(sp);
        Ok(self.e(
            str_,
            ExprKind::Prim {
                op: PrimOp::new("concat"),
                args: es,
            },
        ))
    }

    fn list(&mut self, _id: AExpr, xs: &[AExpr], ty: Option<TypeId>, sp: Span) -> R<ExprId> {
        let t = self.need(ty, sp)?;
        // A list literal is whatever collection its place wants: a list, `Bytes`, or (empty) a
        // map or set.
        let elem = match self.kind(t) {
            Ty::List { elem, .. } => elem,
            Ty::Bytes => self.tys().int(crate::types::IntTy::U8),
            Ty::Map { .. } | Ty::Set { .. } if xs.is_empty() => {
                let v = if matches!(self.kind(t), Ty::Map { .. }) {
                    Value::Map(Vec::new())
                } else {
                    Value::Set(Vec::new())
                };
                return Ok(self.e(t, ExprKind::Lit(v)));
            }
            _ => return Err(self.internal(sp, "a list expression of another type")),
        };
        let es = self.in_order(xs, |fx, x| fx.expr_as(x, elem))?;
        self.at(sp);
        if self.kind(t) == Ty::Bytes {
            let l = self.tys().list(elem, None);
            let list = self.e(l, ExprKind::MakeList(es));
            return Ok(self.e(
                t,
                ExprKind::Prim {
                    op: PrimOp::new("Bytes"),
                    args: vec![list],
                },
            ));
        }
        Ok(self.e(t, ExprKind::MakeList(es)))
    }

    fn map_lit(&mut self, entries: &[(AExpr, AExpr)], ty: Option<TypeId>, sp: Span) -> R<ExprId> {
        let t = self.need(ty, sp)?;
        let Ty::Map { key, val, .. } = self.kind(t) else {
            return Err(self.internal(sp, "a map expression of another type"));
        };
        let flat: Vec<(AExpr, TypeId)> = entries.iter().flat_map(|(k, v)| [(*k, key), (*v, val)]).collect();
        let es = self.in_order(&flat, |fx, (x, ty)| fx.expr_as(x, ty))?;
        let pairs = es.chunks(2).map(|c| (c[0], c[1])).collect();
        self.at(sp);
        Ok(self.e(t, ExprKind::MakeMap(pairs)))
    }

    /// A record or union case made with labels: arguments are evaluated in the order written,
    /// then placed in declaration order; a field left out takes its default, or `none`.
    fn make(&mut self, id: AExpr, m: &Make) -> R<ExprId> {
        let sp = self.espan(id);
        let t = self.ty_of(id)?;
        let field_tys: Vec<TypeId> = match (self.kind(t), m.kind) {
            (Ty::Record { fields, .. }, MakeKind::Record(_)) => fields.iter().map(|f| f.ty).collect(),
            (Ty::Union { cases, .. }, MakeKind::Case(_, i)) => match cases.get(i as usize) {
                Some(c) => c.fields.iter().map(|f| f.ty).collect(),
                None => return Err(self.internal(sp, "a case index past the union")),
            },
            _ => return Err(self.internal(sp, "a constructor of the wrong type")),
        };
        let given: Vec<(u32, AExpr)> = m.fields.clone();
        let mut es = self.in_order(&given, |fx, (i, x)| {
            let want = field_tys.get(i as usize).copied();
            match want {
                Some(w) => fx.expr_as(x, w),
                None => Err(fx.internal(fx.espan(x), "a field index past the declaration")),
            }
        })?;
        // A record with a derived field reads its path from what the fields hold: each is bound
        // first, the given ones in the order written, then the defaults (bench-eval's order).
        let derived = match m.kind {
            MakeKind::Record(_) => self.derived_of(t),
            MakeKind::Case(..) => None,
        };
        // Fields written out of declaration order are bound too: the value is built in declaration
        // order, but `[lines.eval-order]` runs the arguments as written.
        if derived.is_some() || !given.windows(2).all(|w| w[0].0 < w[1].0) {
            for e in &mut es {
                if !self.is_simple(*e) && !matches!(self.fb.get_expr(*e).kind, ExprKind::Local(_)) {
                    *e = self.spill("t", *e);
                }
            }
        }
        let mut slots: Vec<Option<ExprId>> = vec![None; field_tys.len()];
        for ((i, _), e) in given.iter().zip(es) {
            slots[*i as usize] = Some(e);
        }
        let defaults = self.field_defaults(m, sp)?;
        let mut fields: Vec<Option<ExprId>> = Vec::new();
        for (i, slot) in slots.into_iter().enumerate() {
            let is_derived = derived
                .as_ref()
                .is_some_and(|d| d.iter().any(|(j, _)| *j as usize == i));
            match slot {
                _ if is_derived => fields.push(None),
                Some(e) => fields.push(Some(e)),
                None => {
                    let mut e = self.default_field(defaults.get(i).copied().flatten(), field_tys[i], sp)?;
                    if derived.is_some()
                        && !self.is_simple(e)
                        && !matches!(self.fb.get_expr(e).kind, ExprKind::Local(_))
                    {
                        e = self.spill("t", e);
                    }
                    fields.push(Some(e));
                }
            }
        }
        let fields = match &derived {
            Some(d) => self.fill_derived(d, fields)?,
            None => fields.into_iter().flatten().collect(),
        };
        self.at(sp);
        Ok(match m.kind {
            MakeKind::Record(_) => self.e(t, ExprKind::Make { fields }),
            MakeKind::Case(_, i) => self.e(t, ExprKind::MakeCase { case: i, fields }),
        })
    }

    fn field_defaults(&self, m: &Make, sp: Span) -> R<Vec<Option<(bench_check::DeclRef, AExpr)>>> {
        let c: &bench_check::Checked = self.c;
        let (decl, case) = match m.kind {
            MakeKind::Record(d) => (d, None),
            MakeKind::Case(d, i) => (d, Some(i)),
        };
        let fields = match (c.decl(decl), case) {
            (Some(bench_check::DeclInfo::Record { fields }), None) => fields,
            (Some(bench_check::DeclInfo::Union { cases }), Some(i)) => match cases.get(i as usize) {
                Some(cs) => &cs.fields,
                None => return Err(self.internal(sp, "a case index past the union")),
            },
            _ => return Err(self.internal(sp, "a constructor of a non-record")),
        };
        Ok(fields.iter().map(|f| f.default.map(|e| (decl, e))).collect())
    }

    /// A field's default (evaluated at each construction, in its declaring file) or `none`.
    fn default_field(&mut self, d: Option<(bench_check::DeclRef, AExpr)>, ty: TypeId, sp: Span) -> R<ExprId> {
        match d {
            // A kit record's default (`Report`'s `level = .error`, `tip = none`): the checker does
            // not check the core file's bodies, so these two forms are read from the tree, as
            // bench-eval reads them.
            Some((decl, e)) if decl.file == self.c.core_file => self.core_default(e, ty, sp),
            Some((decl, e)) => self.in_decl(decl, |fx| fx.expr_as(e, ty)),
            None => {
                self.at(sp);
                Ok(self.e(ty, ExprKind::None))
            }
        }
    }

    /// A constant: one IR const holding the value bench-eval computes once, so a use charges
    /// nothing and cannot trap (`[lines.constants]`).
    fn constant(&mut self, d: bench_check::DeclRef, sp: Span) -> R<ExprId> {
        let c: &bench_check::Checked = self.c;
        let Some(bench_check::DeclInfo::Const { ty }) = c.decl(d) else {
            return Err(self.internal(sp, "a constant with no type"));
        };
        let want = self.ty(*ty, sp)?;
        let id = self.lw.const_id(d, want, super::src_span(self.file, sp))?;
        self.at(sp);
        Ok(self.e(want, ExprKind::Const(id)))
    }

    fn unary(&mut self, op: UnaryOp, operand: AExpr, t: TypeId, sp: Span) -> R<ExprId> {
        let a = self.expr(operand)?;
        self.at(sp);
        match (op, self.kind(t)) {
            (UnaryOp::Not, _) => Ok(self.e(t, ExprKind::Not(a))),
            (UnaryOp::Neg, Ty::Int(ity)) => Ok(self.e(
                t,
                ExprKind::Int {
                    op: IntOp::Neg,
                    ity,
                    a,
                    b: None,
                },
            )),
            (UnaryOp::BitNot, Ty::Int(ity)) => Ok(self.e(
                t,
                ExprKind::Int {
                    op: IntOp::Not,
                    ity,
                    a,
                    b: None,
                },
            )),
            (UnaryOp::Neg, Ty::Float(fty)) => Ok(self.e(
                t,
                ExprKind::Float {
                    op: FloatOp::Neg,
                    fty,
                    a,
                    b: None,
                },
            )),
            (UnaryOp::Neg, Ty::Vec(vty)) => Ok(self.e(
                t,
                ExprKind::Vector {
                    op: VecOp::Neg,
                    vty,
                    args: vec![a],
                },
            )),
            _ => Err(self.internal(sp, "a unary operator on a type it does not take")),
        }
    }

    fn is_expr(&mut self, operand: AExpr, pattern: bench_syntax::ast::PatternId, sp: Span) -> R<ExprId> {
        let a = self.expr(operand)?;
        let bool_ = self.tys().bool_();
        self.at(sp);
        match self.cfile().pattern(pattern) {
            Some(bench_check::PatInfo::Case { index, binders, .. }) if binders.is_empty() => {
                Ok(self.e(bool_, ExprKind::IsCase(a, *index)))
            }
            Some(bench_check::PatInfo::EnumMember { index, .. }) => {
                let t = self.ety(a);
                let m = self.e(t, ExprKind::Member(*index));
                Ok(self.e(bool_, ExprKind::Eq(a, m)))
            }
            _ => Err(self.unsupported(sp, "`is` with binders")),
        }
    }

    /// `a ?? b`, `&&`, `||` and `if` expressions are lazy: when the lazy side needs statements
    /// the whole thing becomes an `If` that sets a result local; otherwise a `Select`.
    pub fn cond_value(
        &mut self,
        cond: ExprId,
        ty: TypeId,
        sp: Span,
        then: impl FnOnce(&mut Self) -> R<Option<ExprId>>,
        otherwise: impl FnOnce(&mut Self) -> R<Option<ExprId>>,
    ) -> R<ExprId> {
        let (a, sa) = self.capture(then)?;
        let (b, sb) = self.capture(otherwise)?;
        self.at(sp);
        if let (Some(a), Some(b)) = (a, b)
            && sa.is_empty()
            && sb.is_empty()
        {
            return Ok(self.e(ty, ExprKind::Select { cond, a, b }));
        }
        let res = self.local("r", ty);
        self.emit(StmtKind::Declare(res));
        let arm = |fx: &mut Self, mut stmts: Vec<StmtId>, v: Option<ExprId>| {
            fx.at(sp);
            if let Some(v) = v {
                stmts.push(fx.fb.stmt(StmtKind::Set(Place::local(res), v)));
            }
            fx.fb.block(stmts)
        };
        let then = arm(self, sa, a);
        let els = arm(self, sb, b);
        self.at(sp);
        self.emit(StmtKind::If { cond, then, els });
        Ok(self.e(ty, ExprKind::Local(res)))
    }

    fn binary(&mut self, op: BinaryOp, l: AExpr, r: AExpr, t: TypeId, sp: Span) -> R<ExprId> {
        use BinaryOp as B;
        match op {
            B::And | B::Or => {
                let a = self.expr(l)?;
                self.at(sp);
                let bool_ = self.ety(a);
                // a && b is `if a { b } else { false }`; a || b is `if a { true } else { b }`.
                let lit = |fx: &mut Self, v: bool| Ok(Some(fx.e(bool_, ExprKind::Lit(Value::Bool(v)))));
                let a = self.spill_if_needed(a);
                // The right operand takes arm_value: a fail there is the branch's failure.
                if op == B::And {
                    self.cond_value(a, t, sp, |fx| fx.arm_value(r, t), |fx| lit(fx, false))
                } else {
                    self.cond_value(a, t, sp, |fx| lit(fx, true), |fx| fx.arm_value(r, t))
                }
            }
            B::Coalesce => {
                let a = self.expr(l)?;
                let at = self.ety(a);
                let Ty::Opt(inner) = self.kind(at) else {
                    return Err(self.internal(sp, "`??` on a value that is not optional"));
                };
                let t_local = self.spill_local("t", a);
                self.at(sp);
                let read = self.e(at, ExprKind::Local(t_local));
                let none = self.is_none(read);
                let (r_is_opt, want) = (self.kind(t) == Ty::Opt(inner), t);
                self.cond_value(
                    none,
                    t,
                    sp,
                    |fx| fx.arm_value(r, want),
                    |fx| {
                        let l = fx.e(at, ExprKind::Local(t_local));
                        Ok(Some(if r_is_opt { l } else { fx.e(inner, ExprKind::Unwrap(l)) }))
                    },
                )
            }
            B::Eq | B::Ne | B::Lt | B::Le | B::Gt | B::Ge => {
                // A read of a local a fail left without a type lowers to an unreachable
                // placeholder at the use's type; where that is another type than the local's
                // own, the comparison would hold an operand of another type. The comparison
                // refuses the read by name, as the bare `fail(...)` does; the read at the
                // local's own type (no use known, or the use's type equal) lowers.
                for x in [l, r] {
                    if self.errlocal_clash(x) {
                        return Err(self.unsupported(self.espan(x), "`fail(...)` inside a larger expression"));
                    }
                }
                let es = self.in_order(&[l, r], |fx, x| fx.expr(x))?;
                self.at(sp);
                self.compare(op, es[0], es[1], t)
            }
            _ => {
                let es = self.in_order(&[l, r], |fx, x| fx.expr(x))?;
                self.at(sp);
                self.arith(op, es[0], es[1], t, sp)
            }
        }
    }

    /// Whether an operand of a binary is where a failure rises: a fail(...) (through parens),
    /// or a binary the checker gave no type — one whose own operand failed, so the failure is
    /// inside it.
    fn fail_operand(&self, id: AExpr) -> bool {
        let x = self.skip_parens(id);
        match &self.cfile().parsed.ast[x].kind {
            K::Fail(_) => true,
            // A binary the lowering cannot type: the checker gave it an error type, which is
            // what an operand refused by a fail makes of it (an operand already refused makes
            // the result unknown).
            K::Binary { .. } => self
                .info(x)
                .map(|i| {
                    matches!(
                        self.c.types.kind(i.ty),
                        bench_check::TyKind::Error | bench_check::TyKind::Never
                    )
                })
                .unwrap_or(false),
            _ => false,
        }
    }

    fn skip_parens(&self, mut id: AExpr) -> AExpr {
        while let K::Paren(i) = &self.cfile().parsed.ast[id].kind {
            id = *i;
        }
        id
    }

    /// Whether the checker gave an expression no type because a fail stands inside it (an
    /// operand the fail refused makes the expression's type unknown): it carries no type into
    /// a position that wants one.
    fn no_type_from_fail(&self, id: AExpr) -> bool {
        let x = self.skip_parens(id);
        self.info(x)
            .map(|i| {
                matches!(
                    self.c.types.kind(i.ty),
                    bench_check::TyKind::Error | bench_check::TyKind::Never
                )
            })
            .unwrap_or(false)
    }

    /// Refuses an expression whose type a fail inside it left unknown at a position that wants
    /// a type of its own — a condition, a match scrutinee, an index: the placeholder a fail
    /// binary lowers to carries no such type, so the position names the form instead, as the
    /// bare `fail(...)` refusal does.
    pub(super) fn refuse_fail_position(&self, id: AExpr) -> R<()> {
        if self.no_type_from_fail(id) {
            let sp = self.espan(id);
            Err(self.unsupported(sp, "`fail(...)` inside a larger expression"))
        } else {
            Ok(())
        }
    }

    /// Whether an operand of a comparison is a read of a local a fail left without a type, at a
    /// use whose type is another than the local's own: the read would lower to an unreachable
    /// placeholder of the use's type, and the comparison hold an operand of another type, so it
    /// refuses the read by name.
    fn errlocal_clash(&self, id: AExpr) -> bool {
        let x = self.skip_parens(id);
        let K::Ident(_) = &self.cfile().parsed.ast[x].kind else {
            return false;
        };
        let Ok(info) = self.info(x) else {
            return false;
        };
        if !matches!(
            self.c.types.kind(info.ty),
            bench_check::TyKind::Error | bench_check::TyKind::Never
        ) {
            return false;
        }
        let Res::Local(l) = &info.res else {
            return false;
        };
        let Ok(l) = self.local_ref(*l, self.espan(x)) else {
            return false;
        };
        let own = self.fb.local_ty(l);
        matches!(self.want_to, Some(w) if w != own)
    }

    /// An eager binary with a fail operand: the failure rises where the fail stands, after the
    /// operands before it ran (bench-eval runs the operands left to right); from the failure
    /// on, nothing runs and no value is produced. The value the context reads is an
    /// `unwrap(none)` — the run's internal-error shape, which the failure above makes
    /// unreachable (as the verifier knows: `Unwrap` of none is a state a run never reaches).
    /// The checker gives the expression no type when an arithmetic operand was refused, so
    /// the type is the checker's when it has one (a comparison is a bool), else the first
    /// typed operand's, else the function's failure type.
    fn binary_fail(&mut self, op: BinaryOp, l: AExpr, r: AExpr, ty: Option<TypeId>, sp: Span) -> R<ExprId> {
        let _ = op; // the operator never runs
        if self.fail_operand(l) {
            // The left operand fails: bench-eval raises there, so the right never runs.
            self.fail_expr(l, sp)?;
        } else {
            self.eval_side_effect(l, sp)?;
            self.fail_expr(r, sp)?;
        }
        let t = match ty {
            Some(t) => t,
            None => {
                // The use's own type when the use is known (expr_as set it), else the first
                // operand that ran before the failure, else the function's failure type.
                if let Some(to) = self.want_to {
                    to
                } else {
                    let mut t = None;
                    for x in [l, r] {
                        if self.fail_operand(x) {
                            continue;
                        }
                        if let Some(ck) = self.info(x).ok().map(|i| i.ty)
                            && let Ok(ir) = self.ty(ck, sp)
                        {
                            t = Some(ir);
                            break;
                        }
                    }
                    t.or(self.fails)
                        .ok_or_else(|| self.internal(sp, "a fail operand in a function that cannot fail"))?
                }
            }
        };
        let _ = sp;
        let opt = self.tys().opt(t);
        let none = self.e(opt, ExprKind::None);
        Ok(self.e(t, ExprKind::Unwrap(none)))
    }

    /// The failing operand of a binary: a fail(...) emits its failure; a binary with no checker
    /// type recurses (its own fail operand is where the failure rises); anything else — an
    /// expression the checker typed with a fail hidden inside — lowers as it stands, and its
    /// own refusal carries the error up.
    fn fail_expr(&mut self, id: AExpr, sp: Span) -> R<()> {
        let x = self.skip_parens(id);
        match &self.cfile().parsed.ast[x].kind {
            K::Fail(inner) => self.fail_stmt(x, *inner),
            K::Binary { op, left, right } => {
                let (op, left, right) = (*op, *left, *right);
                // The nested binary's own type is the error an operand refused makes; the
                // placeholder's type comes from its operands.
                self.binary_fail(op, left, right, None, self.espan(x)).map(|_| ())
            }
            _ => self.eval_side_effect(id, sp),
        }
    }

    /// Runs an operand for its side effects (a call's charge), unless it is a literal or a
    /// read, as a statement's expression does.
    fn eval_side_effect(&mut self, id: AExpr, sp: Span) -> R<()> {
        let e = self.expr(id)?;
        let pure = matches!(
            self.fb.get_expr(e).kind,
            ExprKind::None | ExprKind::Local(_) | ExprKind::Lit(_)
        );
        if !pure {
            self.at(sp);
            self.emit(StmtKind::Eval(e));
        }
        Ok(())
    }

    fn spill_if_needed(&mut self, e: ExprId) -> ExprId {
        if matches!(self.fb.get_expr(e).kind, ExprKind::Local(_) | ExprKind::Lit(_)) {
            e
        } else {
            self.spill("c", e)
        }
    }

    fn compare(&mut self, op: BinaryOp, a: ExprId, b: ExprId, t: TypeId) -> R<ExprId> {
        use BinaryOp as B;
        let (ta, tb) = (self.ety(a), self.ety(b));
        let none_of = |fx: &Self, x: ExprId| matches!(fx.fb.get_expr(x).kind, ExprKind::None);
        if matches!(op, B::Eq | B::Ne) && (none_of(self, a) || none_of(self, b)) {
            let other = if none_of(self, b) { a } else { b };
            let is = self.e(t, ExprKind::IsNone(other));
            return Ok(if op == B::Eq { is } else { self.e(t, ExprKind::Not(is)) });
        }
        // Values that differ only in a `max`, at any depth, compare as unbounded ones (`[decide.bytes-lists]`).
        let (a, b) = if matches!(op, B::Eq | B::Ne) && ta != tb {
            (self.unmaxed(a), self.unmaxed(b))
        } else {
            (a, b)
        };
        let (ta, tb) = (self.ety(a), self.ety(b));
        // A `T` against a `T?` compares as an optional.
        let (a, b) = match (self.kind(ta), self.kind(tb)) {
            (Ty::Opt(i), _) if i == tb => (a, self.coerce(b, ta)),
            (_, Ty::Opt(i)) if i == ta => (self.coerce(a, tb), b),
            _ => (a, b),
        };
        let cmp = match op {
            B::Eq => CmpOp::Eq,
            B::Ne => CmpOp::Ne,
            B::Lt => CmpOp::Lt,
            B::Le => CmpOp::Le,
            B::Gt => CmpOp::Gt,
            _ => CmpOp::Ge,
        };
        Ok(match op {
            B::Eq => self.e(t, ExprKind::Eq(a, b)),
            B::Ne => self.e(t, ExprKind::Ne(a, b)),
            _ => self.e(t, ExprKind::Cmp { op: cmp, a, b }),
        })
    }

    /// `e` retyped to its type with no `max` anywhere.
    fn unmaxed(&mut self, e: ExprId) -> ExprId {
        let t = self.ety(e);
        let to = self.tys().unbounded(t);
        if to == t { e } else { self.e(to, ExprKind::Retype(e)) }
    }

    pub(crate) fn arith(&mut self, op: BinaryOp, a: ExprId, b: ExprId, t: TypeId, sp: Span) -> R<ExprId> {
        use BinaryOp as B;
        let (ta, tb) = (self.ety(a), self.ety(b));
        match self.kind(t) {
            Ty::Int(ity) => {
                let iop = match op {
                    B::Add => IntOp::Add,
                    B::Sub => IntOp::Sub,
                    B::Mul => IntOp::Mul,
                    B::Div => IntOp::Div,
                    B::Rem => IntOp::Rem,
                    B::Pow => IntOp::Pow,
                    B::AddWrap => IntOp::AddW,
                    B::SubWrap => IntOp::SubW,
                    B::MulWrap => IntOp::MulW,
                    B::AddSat => IntOp::AddS,
                    B::SubSat => IntOp::SubS,
                    B::BitAnd => IntOp::And,
                    B::BitOr => IntOp::Or,
                    B::BitXor => IntOp::Xor,
                    B::Shl => IntOp::Shl,
                    B::Shr => IntOp::Shr,
                    _ => return Err(self.internal(sp, "an operator an integer does not take")),
                };
                Ok(self.e(
                    t,
                    ExprKind::Int {
                        op: iop,
                        ity,
                        a,
                        b: Some(b),
                    },
                ))
            }
            Ty::Float(fty) => {
                let fop = match op {
                    B::Add => FloatOp::Add,
                    B::Sub => FloatOp::Sub,
                    B::Mul => FloatOp::Mul,
                    B::Div => FloatOp::Div,
                    B::Rem => FloatOp::Rem,
                    // bench-math's `pow`, the one the core function of that name calls.
                    B::Pow => {
                        return Ok(self.e(
                            t,
                            ExprKind::Prim {
                                op: PrimOp::new("pow"),
                                args: vec![a, b],
                            },
                        ));
                    }
                    _ => return Err(self.unsupported(sp, "this operator on floats")),
                };
                Ok(self.e(
                    t,
                    ExprKind::Float {
                        op: fop,
                        fty,
                        a,
                        b: Some(b),
                    },
                ))
            }
            Ty::Vec(vty) => {
                let (vop, args) = match (op, self.kind(ta), self.kind(tb)) {
                    (B::Add, _, _) => (VecOp::Add, vec![a, b]),
                    (B::Sub, _, _) => (VecOp::Sub, vec![a, b]),
                    (B::Mul, Ty::Vec(_), Ty::Vec(_)) => (VecOp::Mul, vec![a, b]),
                    (B::Div, Ty::Vec(_), Ty::Vec(_)) => (VecOp::Div, vec![a, b]),
                    (B::Mul, Ty::Vec(_), _) => (VecOp::ScaleMul, vec![a, b]),
                    (B::Div, Ty::Vec(_), _) => (VecOp::ScaleDiv, vec![a, b]),
                    // Multiplication of floats is commutative to the bit; both are evaluated.
                    (B::Mul, _, Ty::Vec(_)) => (VecOp::ScaleMul, vec![b, a]),
                    _ => return Err(self.internal(sp, "a vector operator on types it does not take")),
                };
                Ok(self.e(t, ExprKind::Vector { op: vop, vty, args }))
            }
            Ty::Str | Ty::List { .. } | Ty::Bytes if op == B::Add => Ok(self.e(
                t,
                ExprKind::Prim {
                    op: PrimOp::new("add"),
                    args: vec![a, b],
                },
            )),
            _ => Err(self.unsupported(sp, "this operator on this type")),
        }
    }

    /// `try <call>`: the call's value, or the function fails with the call's failure.
    pub fn try_expr(&mut self, inner: AExpr, sp: Span) -> R<ExprId> {
        let call = self.expr(inner)?;
        if self.try_done == Some(call) {
            // A chain call that already put its failing call in a `TryCall`.
            self.try_done = None;
            return Ok(call);
        }
        let ty = self.ety(call);
        self.hoist_try(call, ty, sp)
    }

    /// Puts the failing `call` (of value type `ty`) in a `TryCall` that passes its failure up,
    /// and gives the value.
    pub fn hoist_try(&mut self, call: ExprId, ty: TypeId, sp: Span) -> R<ExprId> {
        let Some(ft) = self.fails else {
            return Err(self.internal(sp, "`try` in a function that cannot fail"));
        };
        self.at(sp);
        let err = self.local("err", ft);
        let unit = matches!(self.kind(ty), Ty::Unit);
        let ok = if unit { None } else { Some(self.local("ok", ty)) };
        // A write through an `inout` argument refreshes the derived fields it reaches, whether
        // the call gave a value or a failure.
        let places = self.pending_refresh.remove(&call).unwrap_or_default();
        let ok_stmts = self.refresh_stmts(&places, sp)?;
        let mut fail_stmts = self.refresh_stmts(&places, sp)?;
        let on_ok = self.fb.block(ok_stmts);
        let fail = {
            let ev = self.e(ft, ExprKind::Local(err));
            self.fb.stmt(StmtKind::Fail(ev))
        };
        fail_stmts.push(fail);
        let on_fail = self.fb.block(fail_stmts);
        self.emit(StmtKind::TryCall {
            call,
            ok,
            on_ok,
            err,
            on_fail,
        });
        match ok {
            Some(o) => Ok(self.e(ty, ExprKind::Local(o))),
            // A unit call has no value; the marker is never read (a change's is the same).
            None => Ok(self.e(ty, ExprKind::None)),
        }
    }

    /// `o.name`, `o?.name`: a field, tuple item, component or property of the object.
    fn member(
        &mut self,
        id: AExpr,
        object: AExpr,
        _name: &str,
        optional: bool,
        info: &ExprInfo,
        sp: Span,
    ) -> R<ExprId> {
        let t = self.ty(info.ty, sp)?;
        let obj = self.expr(object)?;
        self.at(sp);
        let short = optional || info.short;
        let _ = id;
        if matches!(info.res, Res::NameEntry) {
            return self.name_entry(obj, object, t, sp);
        }
        self.short_link(obj, short, t, sp, |fx, o| fx.member_of(o, info, t, short, sp))
    }

    fn member_of(&mut self, o: ExprId, info: &ExprInfo, t: TypeId, short: bool, sp: Span) -> R<ExprId> {
        self.at(sp);
        // On an opened object of a `?.` chain the part has its own type, not the chain's optional.
        let rec_ty = self.ety(o);
        let ot = self.kind(rec_ty);
        // A builder record omits its function fields: the declared index is mapped to its slot.
        let slot = |fx: &Self, i: u32| match fx.lw.slots.get(&rec_ty) {
            Some(slots) => slots.get(i as usize).copied().flatten(),
            None => Some(i),
        };
        let t = match (&info.res, ot) {
            (Res::Field(i), Ty::Record { fields, .. }) => match slot(self, *i) {
                Some(j) => fields.get(j as usize).map_or(t, |f| f.ty),
                None => return Err(self.unsupported(sp, "a builder's function-valued field read other than called")),
            },
            (Res::Property(Prop::Name), Ty::Record { fields, .. })
                if fields.last().is_some_and(|f| f.name == super::BUILDER_NAME_FIELD) =>
            {
                self.tys().str_()
            }
            (Res::TupleItem(i), Ty::Tuple(items)) => items.get(*i as usize).copied().unwrap_or(t),
            (Res::VecComponent(_), Ty::Vec(v)) => self.tys().float(v.of),
            // A property that is not itself optional: the chain's optional is the link's wrap.
            (Res::Property(p), _) if short && !matches!(p, Prop::First | Prop::Last) => match self.kind(t) {
                Ty::Opt(inner) => inner,
                _ => t,
            },
            _ => t,
        };
        Ok(match &info.res {
            Res::Field(i) => match slot(self, *i) {
                Some(j) => self.e(t, ExprKind::Field(o, j)),
                None => return Err(self.unsupported(sp, "a builder's function-valued field read other than called")),
            },
            // `p.name` (`[value.name]`) is the builder record's last field.
            Res::Property(Prop::Name) if matches!(&self.kind(rec_ty), Ty::Record { fields, .. } if fields.last().is_some_and(|f| f.name == super::BUILDER_NAME_FIELD)) =>
            {
                let Ty::Record { fields, .. } = self.kind(rec_ty) else {
                    return Err(self.internal(sp, "`.name` of a non-record"));
                };
                self.e(t, ExprKind::Field(o, fields.len() as u32 - 1))
            }
            Res::TupleItem(i) => self.e(t, ExprKind::Item(o, *i)),
            Res::VecComponent(i) => self.e(t, ExprKind::Comp(o, *i as u32)),
            Res::Property(p) => self.e(
                t,
                ExprKind::Prim {
                    op: PrimOp::new(prop_name(*p)),
                    args: vec![o],
                },
            ),
            _ => return Err(self.internal(sp, "a member the checker did not resolve")),
        })
    }

    /// A link of a `?.` chain: `none` when the object is, else `f` of the opened object. The
    /// result is optional (`t`); a link whose own result is already optional is not wrapped twice.
    pub fn short_link(
        &mut self,
        obj: ExprId,
        short: bool,
        t: TypeId,
        sp: Span,
        f: impl FnOnce(&mut Self, ExprId) -> R<ExprId>,
    ) -> R<ExprId> {
        if !short {
            return f(self, obj);
        }
        let ot = self.ety(obj);
        let Ty::Opt(inner) = self.kind(ot) else {
            return Err(self.internal(sp, "`?.` on a value that is not optional"));
        };
        let l = self.spill_local("o", obj);
        self.at(sp);
        let read = self.e(ot, ExprKind::Local(l));
        let is_none = self.is_none(read);
        self.cond_value(
            is_none,
            t,
            sp,
            |fx| Ok(Some(fx.e(t, ExprKind::None))),
            |fx| {
                let o = fx.e(ot, ExprKind::Local(l));
                let opened = fx.e(inner, ExprKind::Unwrap(o));
                let r = f(fx, opened)?;
                let rt = fx.ety(r);
                Ok(Some(if rt == t { r } else { fx.coerce(r, t) }))
            },
        )
    }

    fn index(
        &mut self,
        id: AExpr,
        object: AExpr,
        index: AExpr,
        default: Option<AExpr>,
        info: &ExprInfo,
        sp: Span,
    ) -> R<ExprId> {
        let t = self.ty(info.ty, sp)?;
        let Res::Index(kind) = info.res else {
            return Err(self.internal(sp, "an index the checker did not resolve"));
        };
        let _ = id;
        let obj = self.expr(object)?;
        let short = info.short;
        self.short_link(obj, short, t, sp, |fx, o| {
            let idx = fx.expr(index)?;
            fx.at(sp);
            // On an opened object of a `?.` chain the element has its own type.
            let ot = fx.kind(fx.ety(o));
            let rt = match (kind, &ot) {
                (bench_check::IndexKind::List, Ty::List { elem, .. }) => *elem,
                (bench_check::IndexKind::Bytes, _) => fx.tys().int(crate::types::IntTy::U8),
                (bench_check::IndexKind::Vec, Ty::Vec(v)) => fx.tys().float(v.of),
                (bench_check::IndexKind::MapKnown, Ty::Map { val, .. }) => *val,
                (bench_check::IndexKind::Map, Ty::Map { val, .. }) => {
                    if default.is_some() {
                        *val
                    } else {
                        fx.tys().opt(*val)
                    }
                }
                _ => t,
            };
            match kind {
                bench_check::IndexKind::Map => fx.map_read(o, idx, default, rt, sp),
                // A key the builder declares is always present (`[name.read]`), so the read is the
                // value itself: the primitive's untagged result is the value, even when that is
                // an optional holding `none`.
                bench_check::IndexKind::MapKnown => Ok(fx.e(
                    rt,
                    ExprKind::Prim {
                        op: PrimOp::new("get"),
                        args: vec![o, idx],
                    },
                )),
                _ => Ok(fx.e(rt, ExprKind::Index(o, idx))),
            }
        })
    }

    /// `m[k]` gives `V?`; `m[k, default: d]` gives `V` and evaluates `d` only when the key is
    /// missing (`[decide.map-default-lazy]`).
    fn map_read(&mut self, m: ExprId, k: ExprId, default: Option<AExpr>, t: TypeId, sp: Span) -> R<ExprId> {
        let mt = self.ety(m);
        let Ty::Map { key, val, .. } = self.kind(mt) else {
            return Err(self.internal(sp, "a map read of a non-map"));
        };
        // The checker wraps a `T` given to a `T?` key; the primitive takes the key as the map has it.
        let k = self.coerce(k, key);
        let opt_val = self.tys().opt(val);
        let got = self.e(
            opt_val,
            ExprKind::Prim {
                op: PrimOp::new("get"),
                args: vec![m, k],
            },
        );
        let Some(d) = default else {
            return Ok(got);
        };
        let gl = self.spill_local("g", got);
        self.at(sp);
        let read = self.e(opt_val, ExprKind::Local(gl));
        let none = self.is_none(read);
        self.cond_value(
            none,
            t,
            sp,
            |fx| fx.arm_value(d, val),
            |fx| {
                let opened = fx.e(opt_val, ExprKind::Local(gl));
                Ok(Some(fx.e(val, ExprKind::Unwrap(opened))))
            },
        )
    }
}

pub(crate) fn prop_name(p: Prop) -> &'static str {
    match p {
        Prop::Count => "count",
        Prop::First => "first",
        Prop::Last => "last",
        Prop::Keys => "keys",
        Prop::Values => "values",
        Prop::Items => "items",
        Prop::Chars => "chars",
        Prop::Units => "units",
        Prop::Utf8 => "utf8",
        Prop::Name => "name",
        Prop::Code => "code",
        Prop::IsSpace => "isSpace",
        Prop::IsDigit => "isDigit",
        Prop::IsNan => "isNan",
        Prop::IsFinite => "isFinite",
    }
}
