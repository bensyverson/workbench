//! How LIR types, literals and expressions are written in GLSL ES 3.00. Every compound expression
//! is parenthesized, so precedence is never at risk; a statement's own expression drops its outer
//! pair.

use super::prelude::Preludes;
use crate::lir::*;

pub fn glsl_type(t: GType) -> String {
    match t {
        GType::F32 => "float".into(),
        GType::I32 => "int".into(),
        GType::U32 => "uint".into(),
        GType::Bool => "bool".into(),
        GType::Vec(n) => format!("vec{n}"),
    }
}

const INF_BITS: &str = "uintBitsToFloat(0x7f800000u)";
const NAN_BITS: &str = "uintBitsToFloat(0x7fc00000u)";

/// An `f32` as a GLSL literal: the fewest digits that read back as the same `f32`, always with a
/// point or an exponent; a negative one in parentheses; the non-finite ones from their bits.
pub fn glsl_float(v: f32) -> String {
    if v.is_nan() {
        return NAN_BITS.into();
    }
    if v.is_infinite() {
        return if v > 0.0 {
            INF_BITS.into()
        } else {
            format!("(-{INF_BITS})")
        };
    }
    let text = format!("{v:?}");
    if v.is_sign_negative() {
        format!("({text})")
    } else {
        text
    }
}

fn swizzle_name(i: u8) -> char {
    ['x', 'y', 'z', 'w'].get(i as usize).copied().unwrap_or('x')
}

pub struct Printer<'a> {
    pub m: &'a Module,
    pub f: &'a Func,
    pub preludes: &'a mut Preludes,
}

impl Printer<'_> {
    /// An expression as the right-hand side of a statement: an operator or condition drops its
    /// outer pair of parentheses.
    pub fn top(&mut self, e: &Expr) -> String {
        let s = self.expr(e);
        match e.kind {
            ExprKind::Unary(..) | ExprKind::Binary(..) | ExprKind::Select(..) => s[1..s.len() - 1].to_string(),
            _ => s,
        }
    }

    pub fn expr(&mut self, e: &Expr) -> String {
        match &e.kind {
            ExprKind::F32(v) => glsl_float(*v),
            ExprKind::I32(v) if *v == i32::MIN => "(-2147483647 - 1)".into(),
            ExprKind::I32(v) if *v < 0 => format!("({v})"),
            ExprKind::I32(v) => v.to_string(),
            ExprKind::U32(v) => format!("{v}u"),
            ExprKind::Bool(b) => b.to_string(),
            ExprKind::Var(v) => self
                .f
                .vars
                .get(v.0 as usize)
                .map_or_else(|| "?".into(), |v| v.name.clone()),
            ExprKind::Uniform(u) => self
                .m
                .uniforms
                .get(u.0 as usize)
                .map_or_else(|| "?".into(), |u| u.name.clone()),
            ExprKind::Unary(op, a) => {
                let a = self.expr(a);
                let sym = match op {
                    UnOp::Neg => "-",
                    UnOp::Not => "!",
                    UnOp::BitNot => "~",
                };
                format!("({sym}{a})")
            }
            ExprKind::Binary(op, a, b) => {
                let (x, y) = (self.expr(a), self.expr(b));
                match op {
                    // GLSL leaves a count past the width undefined; Bench masks it (`[decide.shift]`).
                    BinOp::Shl => format!("({x} << ({y} & 31))"),
                    BinOp::Shr => format!("({x} >> ({y} & 31))"),
                    _ => format!("({x} {} {y})", binary_symbol(*op)),
                }
            }
            ExprKind::Select(c, a, b) => {
                let (c, a, b) = (self.expr(c), self.expr(a), self.expr(b));
                format!("({c} ? {a} : {b})")
            }
            ExprKind::Convert(a) | ExprKind::ToInt(a) => format!("{}({})", glsl_type(e.ty), self.top(a)),
            ExprKind::Call(b, args) => self.call(*b, args),
            ExprKind::Helper(i, args) => {
                let name = self.m.funcs.get(*i).map_or("?".to_string(), |g| g.name.clone());
                let args: Vec<String> = args.iter().map(|a| self.top(a)).collect();
                format!("{name}({})", args.join(", "))
            }
            ExprKind::Vector(items) => {
                let items: Vec<String> = items.iter().map(|a| self.top(a)).collect();
                format!("{}({})", glsl_type(e.ty), items.join(", "))
            }
            ExprKind::Swizzle(a, i) => format!("{}.{}", self.expr(a), swizzle_name(*i)),
        }
    }

    fn call(&mut self, b: Builtin, args: &[Expr]) -> String {
        let texts: Vec<String> = args.iter().map(|a| self.top(a)).collect();
        let join = texts.join(", ");
        let ty = args.first().map(|a| a.ty);
        let guarded = |this: &mut Self, name: &'static str| {
            this.preludes.need(name, b, ty);
            format!("{name}({join})")
        };
        match b {
            Builtin::Pow => guarded(self, "wb_pow"),
            Builtin::Sqrt => guarded(self, "wb_sqrt"),
            Builtin::Log => guarded(self, "wb_log"),
            Builtin::Atan2 => guarded(self, "wb_atan2"),
            Builtin::RoundHalfUp => guarded(self, "wb_round_half_up"),
            Builtin::RoundHalfAway => guarded(self, "wb_round_half_away"),
            Builtin::Mix => guarded(self, "wb_mix"),
            Builtin::Normalize => guarded(self, "wb_normalize"),
            Builtin::RoundHalfEven => format!("roundEven({join})"),
            Builtin::Hypot => format!("length(vec{}({join}))", texts.len()),
            Builtin::Abs => format!("abs({join})"),
            Builtin::Floor => format!("floor({join})"),
            Builtin::Ceil => format!("ceil({join})"),
            Builtin::Trunc => format!("trunc({join})"),
            Builtin::Exp => format!("exp({join})"),
            Builtin::Sin => format!("sin({join})"),
            Builtin::Cos => format!("cos({join})"),
            Builtin::Tan => format!("tan({join})"),
            Builtin::Sign => format!("sign({join})"),
            Builtin::Min => format!("min({join})"),
            Builtin::Max => format!("max({join})"),
            Builtin::Dot => format!("dot({join})"),
            Builtin::Length => format!("length({join})"),
            Builtin::Cross => format!("cross({join})"),
        }
    }
}

fn binary_symbol(op: BinOp) -> &'static str {
    match op {
        BinOp::Add | BinOp::AddW => "+",
        BinOp::Sub | BinOp::SubW => "-",
        BinOp::Mul | BinOp::MulW => "*",
        BinOp::Div | BinOp::DivI => "/",
        BinOp::RemI => "%",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
    }
}
