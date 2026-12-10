//! Number arithmetic: exact integer semantics for each integer type, IEEE floats with `f32`
//! rounding, and the conversions. A function here returns the trap kind; the caller adds the span.

use crate::trap::TrapKind;
use bench_check::IntTy;
use bench_syntax::ast::BinaryOp;

pub fn bits(t: IntTy) -> u32 {
    t.bits()
}

/// An integer's value as the language sees it. `Val::Int` holds an `i64`; a `u64` is held as its
/// bits, so reading it by type is how its high bit becomes a value rather than a sign.
#[inline]
pub fn read(t: IntTy, v: i64) -> i128 {
    if t == IntTy::U64 {
        i128::from(v as u64)
    } else {
        i128::from(v)
    }
}

/// The held form of a value that fits `t` (`u64`: its bits).
#[inline]
pub fn held(v: i128) -> i64 {
    v as i64
}

pub fn fits(t: IntTy, v: i128) -> bool {
    v >= t.min() && v <= t.max()
}

/// `v` reduced modulo 2^width and read as the type's signedness.
pub fn wrap(t: IntTy, v: i128) -> i64 {
    let w = bits(t);
    if w == 64 {
        return v as i64;
    }
    let m = v & ((1i128 << w) - 1);
    if t.signed() && m >= (1i128 << (w - 1)) {
        (m - (1i128 << w)) as i64
    } else {
        m as i64
    }
}

pub fn saturate(t: IntTy, v: i128) -> i64 {
    held(v.clamp(t.min(), t.max()))
}

#[inline]
pub fn f32r(x: f64) -> f64 {
    x as f32 as f64
}

fn checked(t: IntTy, v: i128) -> Result<i64, TrapKind> {
    if fits(t, v) {
        Ok(held(v))
    } else {
        Err(TrapKind::Overflow)
    }
}

/// An integer binary operation in type `t` (`[settle.int-edges]`, `[decide.shift]`).
#[inline]
pub fn int_binop(op: BinaryOp, t: IntTy, a: i64, b: i64) -> Result<i64, TrapKind> {
    let (x, y) = (read(t, a), read(t, b));
    match op {
        BinaryOp::Add => checked(t, x + y),
        BinaryOp::Sub => checked(t, x - y),
        BinaryOp::Mul => x.checked_mul(y).ok_or(TrapKind::Overflow).and_then(|v| checked(t, v)),
        BinaryOp::Div | BinaryOp::Rem if b == 0 => Err(TrapKind::DivisionByZero),
        BinaryOp::Div => checked(t, x / y),
        BinaryOp::Rem => checked(t, x % y),
        BinaryOp::AddWrap => Ok(wrap(t, x.wrapping_add(y))),
        BinaryOp::SubWrap => Ok(wrap(t, x.wrapping_sub(y))),
        BinaryOp::MulWrap => Ok(wrap(t, x.wrapping_mul(y))),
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
            Ok(held(x >> c))
        }
        BinaryOp::Pow => int_pow(t, a, b),
        _ => Err(TrapKind::Overflow),
    }
}

fn int_pow(t: IntTy, base: i64, exp: i64) -> Result<i64, TrapKind> {
    if t.signed() && exp < 0 {
        return Err(TrapKind::NegativeExponent);
    }
    let mut result: i128 = 1;
    let mut b = read(t, base);
    let mut e = read(t, exp);
    while e > 0 {
        if e & 1 == 1 {
            result = result.checked_mul(b).ok_or(TrapKind::Overflow)?;
            if !fits(t, result) {
                return Err(TrapKind::Overflow);
            }
        }
        e >>= 1;
        if e > 0 {
            // The top bit of `e` is still to come and multiplies this base in, so a base past
            // every integer type's range overflows (and keeps `b * b` inside i128).
            b = b.checked_mul(b).ok_or(TrapKind::Overflow)?;
            if !(-(1i128 << 64)..=(1i128 << 64)).contains(&b) {
                return Err(TrapKind::Overflow);
            }
        }
    }
    checked(t, result)
}

pub fn int_neg(t: IntTy, v: i64) -> Result<i64, TrapKind> {
    checked(t, -read(t, v))
}

pub fn int_abs(t: IntTy, v: i64) -> Result<i64, TrapKind> {
    checked(t, read(t, v).abs())
}

pub fn int_not(t: IntTy, v: i64) -> i64 {
    if t.signed() || bits(t) == 64 {
        !v
    } else {
        v ^ ((1i64 << bits(t)) - 1)
    }
}

/// `a < b` and the other orders, by type: a `u64` compares as unsigned.
#[inline]
pub fn int_cmp(t: IntTy, a: i64, b: i64) -> std::cmp::Ordering {
    if t == IntTy::U64 {
        (a as u64).cmp(&(b as u64))
    } else {
        a.cmp(&b)
    }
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

/// 2^53: a whole `f64` below it is the only integer it can stand for.
pub const F64_WHOLE_LIMIT: f64 = 9007199254740992.0;

/// `int(<x>)`, `u8(<x>)` ... of a float: it must be whole and in range.
pub fn float_to_int(t: IntTy, x: f64) -> Result<i64, TrapKind> {
    // 2^127 is far past every integer type; below it `x as i128` is exact for a whole `x`.
    if !x.is_finite() || x.fract() != 0.0 || x.abs() >= 1.7e38 {
        return Err(TrapKind::Conversion);
    }
    let v = x as i128;
    if fits(t, v) {
        Ok(held(v))
    } else {
        Err(TrapKind::Conversion)
    }
}

/// An integer of type `from`, held as `v`, converted to the integer type `t`.
pub fn int_to_int(from: IntTy, t: IntTy, v: i64) -> Result<i64, TrapKind> {
    let x = read(from, v);
    if fits(t, x) {
        Ok(held(x))
    } else {
        Err(TrapKind::Conversion)
    }
}

/// `f64(<n>)`: exact, or the `conversion` trap when the integer has no `f64` of its own.
pub fn int_to_f64(from: IntTy, v: i64) -> Result<f64, TrapKind> {
    let x = read(from, v);
    let f = x as f64;
    if f as i128 == x && f.abs() < 1.7e38 {
        Ok(f)
    } else {
        Err(TrapKind::Conversion)
    }
}

/// `f64RoundHalfEven(<n>)`: the nearest `f64`, a half going to the even neighbor.
pub fn int_to_f64_rounded(from: IntTy, v: i64) -> f64 {
    read(from, v) as f64
}

/// The UTF-16 code units that decode to a string, or `None` for a lone surrogate.
pub fn decode_units(units: &[u16]) -> Option<String> {
    char::decode_utf16(units.iter().copied())
        .collect::<Result<String, _>>()
        .ok()
}
