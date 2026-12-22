//! Operators: `[num.*]`, `[str.compare-join]`, `[list.type]`, `[vec.basics]`, `[absent.chain-fallback]`.

use crate::codes;
use crate::cx::Cx;
use crate::expr::Out;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

impl Cx<'_> {
    pub(crate) fn unary(&mut self, op: UnaryOp, operand: ExprId, span: Span, exp: Option<TyId>) -> Out {
        match op {
            UnaryOp::Not => {
                self.expect_bool(operand);
                Out::plain(BOOL)
            }
            UnaryOp::Neg | UnaryOp::BitNot => {
                let place = exp.filter(|t| self.sema.types.is_numeric(*t));
                let t = self.expr(operand, place);
                let t = self.open(operand, t);
                let k = self.kind(t).clone();
                let ok = matches!(
                    (op, &k),
                    (_, TyKind::Error | TyKind::Never)
                        | (
                            UnaryOp::Neg,
                            TyKind::Int(_) | TyKind::Float(_) | TyKind::Vec(_) | TyKind::VecF(_)
                        )
                        | (UnaryOp::BitNot, TyKind::Int(_))
                );
                if !ok {
                    self.bad_unary(span, op, t);
                    return Out::plain(ERROR);
                }
                Out::plain(t)
            }
        }
    }

    fn bad_unary(&mut self, span: Span, op: UnaryOp, t: TyId) {
        let shown = self.show(t);
        if matches!(self.kind(t), TyKind::Param(_)) {
            self.err(span, codes::OPAQUE, format!("`{}` does not work on the type parameter `{shown}`.", op.as_str()), "Inside a generic function a type parameter can only be moved and compared; take a function parameter for more.");
            return;
        }
        let what = if op == UnaryOp::BitNot {
            "integers"
        } else {
            "numbers and vectors"
        };
        self.err(
            span,
            codes::BAD_OPERAND,
            format!("`{}` takes {what}, found `{shown}`.", op.as_str()),
            "",
        );
    }

    pub(crate) fn binary(&mut self, op: BinaryOp, l: ExprId, r: ExprId, span: Span, exp: Option<TyId>) -> Out {
        match op {
            BinaryOp::And | BinaryOp::Or => {
                self.expect_bool(l);
                self.expect_bool(r);
                Out::plain(BOOL)
            }
            BinaryOp::Coalesce => self.coalesce(l, r, span, exp),
            BinaryOp::Eq | BinaryOp::Ne => self.equality(op, l, r, span),
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => self.ordering(op, l, r, span),
            _ => self.arithmetic(op, l, r, span, exp),
        }
    }

    fn coalesce(&mut self, l: ExprId, r: ExprId, span: Span, exp: Option<TyId>) -> Out {
        let lexp = exp.and_then(|t| self.sema.types.optional(t));
        let lt = self.expr(l, lexp);
        let Some(inner) = self.sema.types.optional_inner(lt) else {
            if lt != ERROR && lt != NEVER {
                let shown = self.show(lt);
                let lspan = self.span(l);
                self.err(
                    lspan,
                    codes::NOT_OPTIONAL,
                    format!("The left of `??` must be optional, found `{shown}`."),
                    "`??` gives a fallback for `none`; a value that is never `none` needs no fallback.",
                );
            }
            self.expr(r, None);
            return Out::plain(if lt == NEVER { NEVER } else { ERROR });
        };
        let _ = span;
        let rt = self.expr(r, Some(inner));
        if rt == lt {
            return Out::plain(lt);
        }
        if self.coerce(r, rt, inner) {
            Out::plain(inner)
        } else {
            Out::plain(ERROR)
        }
    }

    /// Both operands of a binary operator, with a literal taking the other side's type.
    /// `place` is the type the whole expression is wanted as, when it is the operands' type.
    /// `keep_optionals`: `==` takes an optional as it is (`[absent.optional]`), so it is not a use
    /// of the value that flow must find narrowed.
    fn operands(&mut self, l: ExprId, r: ExprId, place: Option<TyId>, keep_optionals: bool) -> (TyId, TyId) {
        let (ll, rl) = (self.is_literal_tree(l), self.is_literal_tree(r));
        let side = |cx: &mut Self, e: ExprId, want: Option<TyId>| {
            let t = cx.expr(e, want);
            if keep_optionals { t } else { cx.open(e, t) }
        };
        if ll && !rl {
            let rt = side(self, r, place);
            let want = self.literal_place(l, rt);
            let lt = self.expr(l, want);
            (lt, rt)
        } else {
            let lt = side(self, l, place);
            let want = if rl { self.literal_place(r, lt) } else { Some(lt) };
            let rt = side(self, r, want);
            (lt, rt)
        }
    }

    /// The type a literal operand is checked with, given the other operand's type. A plain
    /// literal that does not fit it stays its default (`-1 < <u32>`).
    fn literal_place(&mut self, lit: ExprId, other: TyId) -> Option<TyId> {
        let other = self.sema.types.optional_inner(other).unwrap_or(other);
        if matches!(self.kind(other), TyKind::VecF(_)) {
            return Some(F32);
        }
        if !self.sema.types.is_numeric(other) {
            return None;
        }
        if let Some(v) = self.simple_literal(lit)
            && let TyKind::Int(i) = self.kind(other).clone()
            && !(v >= i.min() as f64 && v <= i.max() as f64)
        {
            return None;
        }
        Some(other)
    }

    fn simple_literal(&self, e: ExprId) -> Option<f64> {
        match &self.ast()[e].kind {
            ExprKind::Int { value, .. } => Some(*value),
            ExprKind::Paren(i) => self.simple_literal(*i),
            ExprKind::Unary {
                op: UnaryOp::Neg,
                operand,
            } => self.simple_literal(*operand).map(|v| -v),
            _ => None,
        }
    }

    fn equality(&mut self, op: BinaryOp, l: ExprId, r: ExprId, span: Span) -> Out {
        let is_none = |cx: &Self, e: ExprId| matches!(cx.ast()[e].kind, ExprKind::None);
        if is_none(self, l) || is_none(self, r) {
            let (other, none) = if is_none(self, r) { (l, r) } else { (r, l) };
            let t = self.expr(other, None);
            if t != ERROR && t != NEVER && self.sema.types.optional_inner(t).is_none() {
                let shown = self.show(t);
                let sp = self.span(other);
                self.err(
                    sp,
                    codes::NONE_COMPARE,
                    format!("`{shown}` is never `none`, so this comparison means nothing."),
                    "Only an optional (`<T>?`) can be compared with `none`; remove the test.",
                );
            }
            self.expr(none, Some(t));
            return Out::plain(BOOL);
        }
        let (lt, rt) = self.operands(l, r, None, true);
        if lt == ERROR || rt == ERROR || lt == NEVER || rt == NEVER {
            return Out::plain(BOOL);
        }
        if self.number_mix(l, r, lt, rt, span) {
            return Out::plain(BOOL);
        }
        if !self.comparable(lt, rt) {
            let (a, b) = (self.show(lt), self.show(rt));
            self.err(
                span,
                codes::MISMATCH,
                format!("Cannot compare `{a}` with `{b}`."),
                "Both sides of `==` have one type.",
            );
        } else if let Some(kind) = self.mixed_name_value(lt)
            && !self.reads_by_one_name(l, r)
        {
            self.mixed_name_value_refused(span, op.as_str(), kind);
        } else if matches!(self.kind(lt), TyKind::Func { .. }) {
            self.err(
                span,
                codes::BAD_OPERAND,
                "Functions cannot be compared.".to_string(),
                "",
            );
        } else if self.is_builder(lt) || crate::typeres::holds_function_strict(self.src, self.sema, lt) {
            // `[settle.builder-equality]`
            self.err(
                span,
                codes::BAD_OPERAND,
                "A builder value, or a value holding a function, cannot be compared.".to_string(),
                "Compare the fields you mean.",
            );
        }
        Out::plain(BOOL)
    }

    fn is_builder(&self, t: TyId) -> bool {
        matches!(self.kind(t), TyKind::Record(d) if matches!(crate::sema::decl_of(self.src, *d), Decl::Builder { .. }))
    }

    fn comparable(&self, a: TyId, b: TyId) -> bool {
        let ty = &self.sema.types;
        if a == b || self.same_shape(a, b, true) {
            return true;
        }
        // A typed name is a name of its kind (`[typed.is-a-name]`).
        let kind_of = |t: TyId| match ty.kind(t) {
            TyKind::NameKind(d) | TyKind::TypedName(d, _) => Some(*d),
            _ => None,
        };
        if let (Some(x), Some(y)) = (kind_of(a), kind_of(b))
            && x == y
        {
            return true;
        }
        // an optional's inner type keeps its range (`f64 in <lo>...<hi>?`), and compares as its base
        if let Some(x) = ty.optional_inner(a) {
            let x = ty.decay(x);
            return self.comparable(x, b) || ty.optional_inner(b).is_some_and(|y| self.comparable(x, ty.decay(y)));
        }
        if let Some(y) = ty.optional_inner(b) {
            return self.comparable(a, ty.decay(y));
        }
        false
    }

    fn ordering(&mut self, op: BinaryOp, l: ExprId, r: ExprId, span: Span) -> Out {
        let (lt, rt) = self.operands(l, r, None, false);
        if [lt, rt].iter().any(|t| *t == ERROR || *t == NEVER) {
            return Out::plain(BOOL);
        }
        if self.number_mix(l, r, lt, rt, span) {
            return Out::plain(BOOL);
        }
        if lt == rt
            && let Some(kind) = self.mixed_name_value(lt)
            && !self.reads_by_one_name(l, r)
        {
            self.mixed_name_value_refused(span, op.as_str(), kind);
            return Out::plain(BOOL);
        }
        let ok = {
            let ty = &self.sema.types;
            (ty.is_numeric(lt) && lt == rt)
                || (lt == rt && (lt == STRING || lt == CHAR || matches!(ty.kind(lt), TyKind::NameValue(_))))
        } || (lt == rt && self.entry_param_orders(lt));
        if !ok {
            let (a, b) = (self.show(lt), self.show(rt));
            if matches!(self.kind(lt), TyKind::Param(_)) {
                self.err(span, codes::OPAQUE, format!("`{}` does not work on the type parameter `{a}`.", op.as_str()), "Inside a generic function a type parameter can only be moved and compared with `==`; take a function parameter such as `<less>: (T, T) -> bool`.");
            } else {
                self.err(
                    span,
                    codes::BAD_OPERAND,
                    format!(
                        "`{}` orders numbers, strings and Chars, found `{a}` and `{b}`.",
                        op.as_str()
                    ),
                    "",
                );
            }
        }
        Out::plain(BOOL)
    }

    /// `<T>` of a `<Name><T>` in a parameter's type orders when every type the kind lists does
    /// (`[typed.generic]`): numbers, `String`, `Char` and enums.
    fn entry_param_orders(&mut self, p: TyId) -> bool {
        if !matches!(self.kind(p), TyKind::Param(_)) {
            return false;
        }
        let params: Vec<TyId> = self
            .locals
            .iter()
            .filter(|l| {
                matches!(
                    l.kind,
                    crate::checked::LocalKind::Param | crate::checked::LocalKind::InoutParam
                )
            })
            .map(|l| l.ty)
            .collect();
        let Some(d) = params.iter().find_map(|t| self.sema.types.typed_name_of(*t, p)) else {
            return false;
        };
        let listed = self.listed_types(d);
        !listed.is_empty()
            && listed.iter().all(|t| {
                self.sema.types.is_numeric(*t)
                    || matches!(self.kind(*t), TyKind::String | TyKind::Char | TyKind::Enum(_))
            })
    }

    fn arithmetic(&mut self, op: BinaryOp, l: ExprId, r: ExprId, span: Span, exp: Option<TyId>) -> Out {
        let place = exp.filter(|t| self.sema.types.is_numeric(*t));
        if matches!(op, BinaryOp::Shl | BinaryOp::Shr) {
            let lt = self.expr(l, place);
            let lt = self.open(l, lt);
            let rt = self.expr(r, Some(INT));
            let rt = self.open(r, rt);
            if lt == ERROR || rt == ERROR {
                return Out::plain(lt);
            }
            if !self.sema.types.is_int(lt) || rt != INT {
                let (a, b) = (self.show(lt), self.show(rt));
                self.err(
                    span,
                    codes::BAD_OPERAND,
                    format!(
                        "`{}` shifts an integer by an `int`, found `{a}` and `{b}`.",
                        op.as_str()
                    ),
                    "",
                );
                return Out::plain(ERROR);
            }
            return Out::plain(lt);
        }
        let (lt, rt) = if op == BinaryOp::Pow {
            let lt = self.expr(l, place);
            let lt = self.open(l, lt);
            let want = if self.is_literal_tree(r) {
                self.literal_place(r, lt)
            } else {
                Some(lt)
            };
            let rt = self.expr(r, want);
            let rt = self.open(r, rt);
            (lt, rt)
        } else {
            self.operands(l, r, place, false)
        };
        // An operand already refused makes the result unknown, so what uses it is not refused again.
        if lt == ERROR || rt == ERROR || lt == NEVER || rt == NEVER {
            return Out::plain(ERROR);
        }
        let out = self.arith_type(op, lt, rt, span);
        if op == BinaryOp::Pow
            && self.sema.types.is_int(lt)
            && let Some(v) = self.simple_literal(r)
            && v < 0.0
        {
            let sp = self.span(r);
            self.err(
                sp,
                codes::NEG_EXPONENT,
                "An integer `**` with a negative exponent is refused.".to_string(),
                "Use a float base (`2.0 ** -1.0`), or `1 / 2 ** n` on floats.",
            );
        }
        Out::plain(out)
    }

    pub(crate) fn arith_type(&mut self, op: BinaryOp, lt: TyId, rt: TyId, span: Span) -> TyId {
        let lk = self.kind(lt).clone();
        let rk = self.kind(rt).clone();
        let int_only = matches!(
            op,
            BinaryOp::AddWrap
                | BinaryOp::SubWrap
                | BinaryOp::MulWrap
                | BinaryOp::AddSat
                | BinaryOp::SubSat
                | BinaryOp::BitAnd
                | BinaryOp::BitOr
                | BinaryOp::BitXor
        );
        match (&lk, &rk) {
            (TyKind::Int(_) | TyKind::Float(_), TyKind::Int(_) | TyKind::Float(_)) => {
                if lt != rt {
                    let (a, b) = (self.show(lt), self.show(rt));
                    self.err(
                        span,
                        codes::NUM_MIX,
                        format!(
                            "`{}` needs one number type on both sides, found `{a}` and `{b}`.",
                            op.as_str()
                        ),
                        &format!("Convert one side by naming a type: `{a}(<value>)` or `{b}(<value>)`."),
                    );
                    return ERROR;
                }
                if int_only && !self.sema.types.is_int(lt) {
                    let a = self.show(lt);
                    self.err(
                        span,
                        codes::BAD_OPERAND,
                        format!("`{}` works on integers, found `{a}`.", op.as_str()),
                        "",
                    );
                    return ERROR;
                }
                lt
            }
            (TyKind::Vec(_), TyKind::Vec(_)) if matches!(op, BinaryOp::Add | BinaryOp::Sub) && lt == rt => lt,
            (TyKind::Vec(_), TyKind::Float(FloatTy::F64)) if matches!(op, BinaryOp::Mul | BinaryOp::Div) => lt,
            (TyKind::Float(FloatTy::F64), TyKind::Vec(_)) if op == BinaryOp::Mul => rt,
            (TyKind::VecF(_), TyKind::VecF(_)) if matches!(op, BinaryOp::Add | BinaryOp::Sub) && lt == rt => lt,
            (TyKind::VecF(_), TyKind::Float(FloatTy::F32)) if matches!(op, BinaryOp::Mul | BinaryOp::Div) => lt,
            (TyKind::Float(FloatTy::F32), TyKind::VecF(_)) if op == BinaryOp::Mul => rt,
            (TyKind::String, TyKind::String) if op == BinaryOp::Add => STRING,
            (TyKind::Bytes, TyKind::Bytes) if op == BinaryOp::Add => BYTES,
            (TyKind::List { elem: a, max }, TyKind::List { elem: b, .. }) if op == BinaryOp::Add => {
                if a != b {
                    let (x, y) = (self.show(lt), self.show(rt));
                    self.err(
                        span,
                        codes::MISMATCH,
                        format!("Cannot join `{x}` with `{y}`."),
                        "Both lists hold one type.",
                    );
                    return ERROR;
                }
                self.sema.types.intern(TyKind::List { elem: *a, max: *max })
            }
            _ => {
                let (a, b) = (self.show(lt), self.show(rt));
                if matches!(lk, TyKind::Param(_)) || matches!(rk, TyKind::Param(_)) {
                    self.err(span, codes::OPAQUE, format!("`{}` does not work on a type parameter.", op.as_str()), "Inside a generic function a type parameter can only be moved and compared with `==`; take a function parameter for more, as `sorted` takes `<less>`.");
                } else {
                    self.err(
                        span,
                        codes::BAD_OPERAND,
                        format!("`{}` does not take `{a}` and `{b}`.", op.as_str()),
                        "",
                    );
                }
                ERROR
            }
        }
    }
}
