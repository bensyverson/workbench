//! How LIR types, literals and expressions are written in GLSL ES 3.00. Every compound expression
//! is parenthesized, so precedence is never at risk; a statement's own expression drops its outer
//! pair.

use super::prelude::Preludes;
use crate::lir::*;

/// A scalar's or vector's GLSL type. An aggregate is named by [`type_name`], which knows the module.
pub fn glsl_type(t: GType) -> String {
    match t {
        GType::F32 => "float".into(),
        GType::I32 => "int".into(),
        GType::U32 => "uint".into(),
        GType::Bool => "bool".into(),
        GType::Vec(n) => format!("vec{n}"),
        GType::Struct(_) | GType::Array(_) => "?".into(),
        // the internal format is the page's: a float or 8-bit texture is a `sampler2D` in GLSL ES 3.00 and an
        // unsigned-integer one a `usampler2D`
        GType::Texture(TexFormat::Rgba32UI) => "usampler2D".into(),
        GType::Texture(_) => "sampler2D".into(),
    }
}

/// Any type's GLSL name: a struct is its declared name, an array is its element's (an array is only a field, declared
/// with [`declare`], or built with its constructor).
pub fn type_name(m: &Module, t: GType) -> String {
    match t {
        GType::Struct(s) => m.structs.get(s.0 as usize).map_or("?".into(), |d| d.name.clone()),
        GType::Array(a) => m.arrays.get(a.0 as usize).map_or("?".into(), |d| type_name(m, d.elem)),
        _ => glsl_type(t),
    }
}

/// `<type> <name>`, with an array's length after the name.
pub fn declare(m: &Module, t: GType, name: &str) -> String {
    match t {
        GType::Array(a) => format!(
            "{} {name}[{}]",
            type_name(m, t),
            m.arrays.get(a.0 as usize).map_or(0, |d| d.len)
        ),
        _ => format!("{} {name}", type_name(m, t)),
    }
}

/// The zero of a type as an expression.
pub fn zero(m: &Module, t: GType) -> String {
    match t {
        GType::F32 => "0.0".into(),
        GType::I32 => "0".into(),
        GType::U32 => "0u".into(),
        GType::Bool => "false".into(),
        GType::Vec(n) => format!("vec{n}({})", vec!["0.0"; n as usize].join(", ")),
        GType::Struct(s) => match m.structs.get(s.0 as usize) {
            Some(d) => {
                let fields: Vec<String> = d.fields.iter().map(|f| zero(m, f.ty)).collect();
                format!("{}({})", d.name, fields.join(", "))
            }
            None => "?".into(),
        },
        GType::Array(a) => match m.arrays.get(a.0 as usize) {
            Some(d) => {
                let items = vec![zero(m, d.elem); d.len as usize];
                format!("{}[{}]({})", type_name(m, d.elem), d.len, items.join(", "))
            }
            None => "?".into(),
        },
        // a texture is never zeroed: it is read, not made
        GType::Texture(_) => "?".into(),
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
            ExprKind::Field(a, i) => {
                let name = match a.ty {
                    GType::Struct(s) => self
                        .m
                        .structs
                        .get(s.0 as usize)
                        .and_then(|d| d.fields.get(*i as usize))
                        .map_or("?".to_string(), |f| f.name.clone()),
                    _ => "?".to_string(),
                };
                format!("{}.{name}", self.expr(a))
            }
            ExprKind::Index(a, i) => format!("{}[{}]", self.expr(a), self.top(i)),
            ExprKind::MakeStruct(items) => {
                let items: Vec<String> = items.iter().map(|a| self.top(a)).collect();
                format!("{}({})", type_name(self.m, e.ty), items.join(", "))
            }
            ExprKind::MakeArray(items) => {
                let items: Vec<String> = items.iter().map(|a| self.top(a)).collect();
                format!("{}[{}]({})", type_name(self.m, e.ty), items.len(), items.join(", "))
            }
            ExprKind::Zero => zero(self.m, e.ty),
            // the coordinates are the lowering's `ivec2`: its two components, held in the vector node
            ExprKind::TexelFetch(t, c) => {
                let t = self.expr(t);
                match &c.kind {
                    ExprKind::Vector(items) if items.len() == 2 => {
                        let (x, y) = (self.top(&items[0]), self.top(&items[1]));
                        format!("texelFetch({t}, ivec2({x}, {y}), 0)")
                    }
                    _ => "?".into(),
                }
            }
            ExprKind::DataWord(t, i) => {
                self.preludes.need_word();
                let (t, i) = (self.expr(t), self.top(i));
                format!("wb_word({t}, {i})")
            }
            ExprKind::Bits(a) => {
                let a = self.top(a);
                match e.ty {
                    GType::F32 => format!("uintBitsToFloat({a})"),
                    _ => format!("int({a})"),
                }
            }
            ExprKind::TextureSize(t) => format!("textureSize({}, 0)", self.expr(t)),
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
            Builtin::Asin => guarded(self, "wb_asin"),
            Builtin::Acos => guarded(self, "wb_acos"),
            Builtin::Cbrt => guarded(self, "wb_cbrt"),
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
