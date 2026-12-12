//! Number ranges (MODULES.md "Number ranges"): the type `f64 in <lo>...<hi>`, what fits a ranged
//! place, `.clamped()` and the conversion written with an alias.
//!
//! An expression's type is always its base (`[settle.range-arithmetic]`); the few expressions
//! that still have a range (a name or field that holds one, a literal checked into one,
//! `.clamped()`, a conversion) keep it in `Cx::static_range`, and `coerce` reads it there.

use crate::checked::*;
use crate::codes;
use crate::cx::Cx;
use crate::expr::Out;
use crate::scope::Lookup;
use crate::sema::{Sema, decl_of};
use crate::source::Sources;
use crate::ty::*;
use bench_syntax::ast::*;
use wb_base::Span;

/// A number written as a literal, a negated literal or a constant whose value is one
/// (`[settle.range-bounds]`).
pub(crate) fn const_num(src: &Sources, file: FileId, e: ExprId, depth: u32) -> Option<f64> {
    if depth > 8 {
        return None;
    }
    let ast = &src.files[file.0 as usize].parsed.ast;
    match &ast[e].kind {
        ExprKind::Int { value, .. } | ExprKind::Float { value, .. } => Some(*value),
        ExprKind::Paren(inner) => const_num(src, file, *inner, depth + 1),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } => const_num(src, file, *operand, depth + 1).map(|v| -v),
        ExprKind::Ident(name) => {
            let Lookup::One(d) = src.scopes[file.0 as usize].lookup(name) else {
                return None;
            };
            match decl_of(src, d) {
                Decl::Const { value, .. } => const_num(src, d.file, *value, depth + 1),
                _ => None,
            }
        }
        _ => None,
    }
}

/// `<base> in <lo>...<hi>` written in `file`: the base is `f64` or `int`, the bounds are
/// literals or constants of the base type, finite, ordered, and whole for `int`.
pub(crate) fn resolve_ranged(
    src: &Sources,
    sema: &mut Sema,
    file: FileId,
    base: TyId,
    lo: ExprId,
    hi: ExprId,
    span: Span,
) -> TyId {
    if base == ERROR {
        return ERROR;
    }
    let whole = base == INT;
    let (l, h) = (const_num(src, file, lo, 0), const_num(src, file, hi, 0));
    let (Some(l), Some(h)) = (l, h) else {
        sema.err(
            file,
            codes::RANGE_BOUNDS,
            span,
            "A range's bounds are number literals, negated literals or constants.".to_string(),
            "Write the numbers, or name them with `let TOP: f64 = 2.5`.",
        );
        return ERROR;
    };
    let (imin, imax) = (IntTy::Int.min() as f64, IntTy::Int.max() as f64);
    let problem = if !l.is_finite() || !h.is_finite() {
        Some("A range's bounds are finite.")
    } else if whole && (l < imin || h > imax || l.fract() != 0.0 || h.fract() != 0.0) {
        Some("An `int` range takes whole-number bounds that fit an `int`.")
    } else if whole && (l.fract() != 0.0 || h.fract() != 0.0) {
        Some("An `int` range takes whole-number bounds.")
    } else if l > h {
        Some("A range's lower bound is at most its upper bound.")
    } else if base == F32 && (l as f32 as f64 != l || h as f32 as f64 != h) {
        Some("An `f32` range takes bounds an `f32` holds exactly.")
    } else {
        None
    };
    if let Some(m) = problem {
        sema.err(
            file,
            codes::RANGE_BOUNDS,
            span,
            m.to_string(),
            "Write `f64 in <lo>...<hi>` with `<lo>` no more than `<hi>`.",
        );
        return ERROR;
    }
    sema.types.range(base, l, h)
}

/// The range `t` is, or an optional of.
fn range_in(cx: &Cx, t: TyId) -> Option<(TyId, f64, f64)> {
    let ty = &cx.sema.types;
    ty.range_of(t)
        .or_else(|| ty.optional_inner(t).and_then(|i| ty.range_of(i)))
}

impl Cx<'_> {
    /// The range an expression still has (`Cx::static_range`), looked through parentheses.
    pub(crate) fn range_of_expr(&self, e: ExprId) -> Option<TyId> {
        if let ExprKind::Paren(inner) = &self.ast()[e].kind {
            return self.range_of_expr(*inner);
        }
        self.static_range.get(&e).copied()
    }

    /// Records the range an expression has beside its base type.
    pub(crate) fn note_range(&mut self, e: ExprId, range: TyId) {
        self.static_range.insert(e, range);
    }

    /// A number literal written for a ranged place is checked where it is written
    /// (`[range.literal]`). Gives the literal's type (the base) and records its range.
    pub(crate) fn range_literal(&mut self, e: ExprId, value: f64, raw: &str, exp: Option<TyId>) -> Option<TyId> {
        let place = exp?;
        let (base, lo, hi) = range_in(self, place)?;
        let place = self.sema.types.optional_inner(place).unwrap_or(place);
        let float_lit = matches!(self.ast()[e].kind, ExprKind::Float { .. });
        let span = self.span(e);
        if float_lit && base == INT {
            self.err(
                span,
                codes::LITERAL_RANGE,
                format!("The float literal `{raw}` does not fit an integer place."),
                "A float literal fits only `f64` and `f32`; write a whole number.",
            );
            // Refused once, here: the place's range check must not refuse the same literal again.
            self.note_range(e, place);
            return Some(INT);
        }
        if value.is_nan() || value < lo || value > hi {
            let shown = self.show(place);
            let message = format!("`{raw}` is outside `{shown}`.");
            let tip = "Write a value inside the range; a literal out of range is refused, never a trap.";
            if value.is_nan() {
                self.err(span, codes::LITERAL_RANGE, message, tip);
            } else {
                // The nearest value the range holds.
                let near = if value < lo { lo } else { hi };
                let text = if base == INT || near.fract() != 0.0 {
                    format!("{near}")
                } else {
                    format!("{near:.1}")
                };
                self.err_edits(
                    span,
                    codes::LITERAL_RANGE,
                    message,
                    &format!("{tip} The nearest is `{text}`."),
                    vec![wb_base::Edit { range: span, text }],
                    wb_base::Applicability::Suggested,
                );
            }
        }
        self.note_range(e, place);
        Some(base)
    }

    /// `<x>.clamped()`: a number held to the range of the place it goes to (`[range.into]`).
    pub(crate) fn clamped_call(&mut self, callee: ExprId, object: ExprId, span: Span, exp: Option<TyId>) -> Out {
        let t = self.expr(object, None);
        let t = self.sema.types.decay(t);
        self.record(callee, t, Res::None);
        if t == ERROR {
            return Out::plain(ERROR);
        }
        let place = exp.and_then(|p| {
            let (b, ..) = range_in(self, p)?;
            Some((p, b))
        });
        let Some((place, base)) = place else {
            self.err(
                span,
                codes::CLAMPED_PLACE,
                "`.clamped()` needs a place with a range.".to_string(),
                "Use it where a `f64 in <lo>...<hi>` or `int in <lo>...<hi>` is expected; elsewhere there is nothing to clamp to. \
                 For a computed value, give its `let` the range: `let <x>: f64 in <lo>...<hi> = (<value>).clamped()`.",
            );
            return Out::plain(t);
        };
        let range = self.sema.types.optional_inner(place).unwrap_or(place);
        // the operand is the range's own type: a clamp converts nothing (`[range.into]`), so a `u32`, `u8`
        // or an `f64` into an `f32` range is converted first, where the person can see it
        if t != base {
            self.mismatch(self.span(object), base, t);
            return Out::plain(base);
        }
        let (_, lo, hi) = self.sema.types.range_of(range).expect("a range");
        Out::new(
            range,
            self.range_call(
                CallTarget::Clamp {
                    int: base == INT,
                    lo,
                    hi,
                },
                object,
            ),
        )
    }

    fn range_call(&self, target: CallTarget, arg: ExprId) -> Res {
        Res::Call(Box::new(CallInfo {
            target,
            args: vec![CallArg {
                expr: arg,
                inout: false,
            }],
            ufcs: false,
            type_args: Vec::new(),
            fails: Fails::No,
        }))
    }

    /// `<Alias>(<x>)(<x>)` for an alias of a ranged type: the conversion, which traps `conversion`
    /// when the value is out of range (`[decide.range-conversion]`).
    pub(crate) fn range_conversion(&mut self, range: TyId, args: &[Arg], span: Span) -> Out {
        let Some((base, ..)) = self.sema.types.range_of(range) else {
            return Out::plain(ERROR);
        };
        if args.len() != 1 || args[0].label.is_some() {
            self.loose_args(args);
            self.err(
                span,
                codes::ARITY,
                "A conversion into a range takes one number.".to_string(),
                "Write `<Alias>(<x>)`.",
            );
            return Out::plain(base);
        }
        let t = self.expr(args[0].value, None);
        let t = self.sema.types.decay(t);
        if t != ERROR && !self.sema.types.is_numeric(t) {
            self.mismatch(self.span(args[0].value), base, t);
        }
        let (_, lo, hi) = self.sema.types.range_of(range).expect("a range");
        Out::new(
            range,
            self.range_call(
                CallTarget::RangeConvert {
                    int: base == INT,
                    f32: base == F32,
                    lo,
                    hi,
                },
                args[0].value,
            ),
        )
    }

    /// Whether a value of type `from` (the expression `e`) fits the ranged place `place`:
    /// a literal in range, or something whose own range lies inside it (`[decide.range-literals]`).
    /// Reports the refusal and gives `false` otherwise.
    pub(crate) fn range_fits(&mut self, e: ExprId, from: TyId, place: TyId) -> bool {
        let (base, lo, hi) = self.sema.types.range_of(place).expect("a ranged place");
        if from == ERROR {
            return true;
        }
        let from_base = self.sema.types.decay(from);
        if from_base != base {
            let span = self.span(e);
            self.mismatch(span, base, from_base);
            return false;
        }
        if let Some(r) = self.range_of_expr(e)
            && let Some((_, l, h)) = self.sema.types.range_of(r)
            && l >= lo
            && h <= hi
        {
            return true;
        }
        let span = self.span(e);
        let shown = self.show(place);
        self.err(
            span,
            codes::RANGE_PLACE,
            format!("A plain number does not fit `{shown}`."),
            &format!(
                "Write `<x>.clamped()` here, or give a computed value the range where it is made, \
                 `let <x>: {shown} = (<value>).clamped()`: either holds it to the range. To trap `conversion` when \
                 out of range instead, convert it with an alias, `type Unit = f64 in 0...1` then `Unit(<x>)`."
            ),
        );
        false
    }
}
