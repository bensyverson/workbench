//! Number arithmetic: exact integer semantics for each integer type, IEEE floats with `f32`
//! rounding, and the conversions. A function here returns the trap kind; the caller adds the span.

use crate::trap::TrapKind;
use bench_check::IntTy;
use bench_syntax::ast::BinaryOp;

pub fn bits(t: IntTy) -> u32 {
    match t {
        IntTy::Int | IntTy::U32 => 32,
        IntTy::U16 | IntTy::I16 => 16,
        IntTy::U8 => 8,
    }
}

pub fn fits(t: IntTy, v: i128) -> bool {
    v >= t.min() as i128 && v <= t.max() as i128
}

/// `v` reduced modulo 2^width and read as the type's signedness.
pub fn wrap(t: IntTy, v: i128) -> i64 {
    let w = bits(t);
    let m = v & ((1i128 << w) - 1);
    if t.signed() && m >= (1i128 << (w - 1)) {
        (m - (1i128 << w)) as i64
    } else {
        m as i64
    }
}

pub fn saturate(t: IntTy, v: i128) -> i64 {
    v.clamp(t.min() as i128, t.max() as i128) as i64
}

#[inline]
pub fn f32r(x: f64) -> f64 {
    x as f32 as f64
}

fn checked(t: IntTy, v: i128) -> Result<i64, TrapKind> {
    if fits(t, v) {
        Ok(v as i64)
    } else {
        Err(TrapKind::Overflow)
    }
}

/// An integer binary operation in type `t` (`[settle.int-edges]`, `[decide.shift]`).
#[inline]
pub fn int_binop(op: BinaryOp, t: IntTy, a: i64, b: i64) -> Result<i64, TrapKind> {
    let (x, y) = (a as i128, b as i128);
    match op {
        BinaryOp::Add => checked(t, x + y),
        BinaryOp::Sub => checked(t, x - y),
        BinaryOp::Mul => checked(t, x * y),
        BinaryOp::Div | BinaryOp::Rem if b == 0 => Err(TrapKind::DivisionByZero),
        BinaryOp::Div => checked(t, x / y),
        BinaryOp::Rem => checked(t, x % y),
        BinaryOp::AddWrap => Ok(wrap(t, x + y)),
        BinaryOp::SubWrap => Ok(wrap(t, x - y)),
        BinaryOp::MulWrap => Ok(wrap(t, x * y)),
        BinaryOp::AddSat => Ok(saturate(t, x + y)),
        BinaryOp::SubSat => Ok(saturate(t, x - y)),
        BinaryOp::BitAnd => Ok(a & b),
        BinaryOp::BitOr => Ok(a | b),
        BinaryOp::BitXor => Ok(a ^ b),
        BinaryOp::Shl => {
            let c = (b & (bits(t) as i64 - 1)) as u32;
            Ok(wrap(t, x << c))
        }
        BinaryOp::Shr => {
            let c = (b & (bits(t) as i64 - 1)) as u32;
            Ok(a >> c)
        }
        BinaryOp::Pow => int_pow(t, a, b),
        _ => Err(TrapKind::Overflow),
    }
}

fn int_pow(t: IntTy, base: i64, exp: i64) -> Result<i64, TrapKind> {
    if exp < 0 {
        return Err(TrapKind::NegativeExponent);
    }
    let mut result: i128 = 1;
    let mut b = base as i128;
    let mut e = exp;
    while e > 0 {
        if e & 1 == 1 {
            result *= b;
            if !fits(t, result) {
                return Err(TrapKind::Overflow);
            }
        }
        e >>= 1;
        if e > 0 {
            b *= b;
            // The top bit of `e` is still to come and multiplies this base in, so a base past
            // every integer type's range overflows (and keeps `b * b` inside i128).
            if !(-(1i128 << 62)..=(1i128 << 62)).contains(&b) {
                return Err(TrapKind::Overflow);
            }
        }
    }
    checked(t, result)
}

pub fn int_neg(t: IntTy, v: i64) -> Result<i64, TrapKind> {
    checked(t, -(v as i128))
}

pub fn int_not(t: IntTy, v: i64) -> i64 {
    if t.signed() { !v } else { v ^ ((1i64 << bits(t)) - 1) }
}

/// A float binary operation; an `f32` rounds its result.
#[inline]
pub fn float_binop(op: BinaryOp, f32_ty: bool, a: f64, b: f64) -> f64 {
    let r = match op {
        BinaryOp::Add => a + b,
        BinaryOp::Sub => a - b,
        BinaryOp::Mul => a * b,
        BinaryOp::Div => a / b,
        BinaryOp::Rem => a % b,
        BinaryOp::Pow => bench_math::pow(a, b),
        _ => f64::NAN,
    };
    if f32_ty { f32r(r) } else { r }
}

/// `int(<x>)`, `u8(<x>)` ... of a float: it must be whole and in range.
pub fn float_to_int(t: IntTy, x: f64) -> Result<i64, TrapKind> {
    if !x.is_finite() || x.fract() != 0.0 {
        return Err(TrapKind::Conversion);
    }
    if x < t.min() || x > t.max() {
        return Err(TrapKind::Conversion);
    }
    Ok(x as i64)
}

pub fn int_to_int(t: IntTy, v: i64) -> Result<i64, TrapKind> {
    if fits(t, v as i128) {
        Ok(v)
    } else {
        Err(TrapKind::Conversion)
    }
}

/// The UTF-16 code units that decode to a string, or `None` for a lone surrogate.
pub fn decode_units(units: &[u16]) -> Option<String> {
    char::decode_utf16(units.iter().copied())
        .collect::<Result<String, _>>()
        .ok()
}
