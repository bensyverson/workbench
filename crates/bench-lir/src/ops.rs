//! The scalar operations' meaning, on values held as bits (`i32` and `f32` in the low 32 bits),
//! shared by the interpreter and anything that folds constants.

use crate::lir::{BinKind, Const, ScalarTy, UnKind};

pub fn to_bits(c: Const) -> u64 {
    match c {
        Const::I32(v) => u64::from(v as u32),
        Const::I64(v) => v as u64,
        Const::F32(v) => u64::from(v.to_bits()),
        Const::F64(v) => v.to_bits(),
    }
}

pub fn from_bits(ty: ScalarTy, b: u64) -> Const {
    match ty {
        ScalarTy::I32 => Const::I32(b as u32 as i32),
        ScalarTy::I64 => Const::I64(b as i64),
        ScalarTy::F32 => Const::F32(f32::from_bits(b as u32)),
        ScalarTy::F64 => Const::F64(f64::from_bits(b)),
    }
}

fn b(v: bool) -> u64 {
    u64::from(v)
}

fn f32_of(x: u64) -> f32 {
    f32::from_bits(x as u32)
}

fn f64_of(x: u64) -> f64 {
    f64::from_bits(x)
}

fn fbits32(v: f32) -> u64 {
    u64::from(v.to_bits())
}

/// wasm's `min`/`max`: a NaN gives NaN; -0 is below +0.
fn wasm_min_max(a: f64, c: f64, min: bool) -> f64 {
    if a.is_nan() || c.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && c == 0.0 {
        let neg = if min {
            a.is_sign_negative() || c.is_sign_negative()
        } else {
            a.is_sign_negative() && c.is_sign_negative()
        };
        return if neg { -0.0 } else { 0.0 };
    }
    if min { a.min(c) } else { a.max(c) }
}

/// `a <k> c` at `ty`. An integer division the lowering did not guard is an `Err`.
pub fn bin(k: BinKind, ty: ScalarTy, a: u64, c: u64) -> Result<u64, String> {
    use BinKind::*;
    if !k.takes(ty) {
        return Err(format!("{k:?} does not take {}", ty.name()));
    }
    Ok(match ty {
        ScalarTy::I32 => {
            let (x, y) = (a as u32, c as u32);
            let (sx, sy) = (x as i32, y as i32);
            let n = |v: u32| u64::from(v);
            match k {
                Add => n(x.wrapping_add(y)),
                Sub => n(x.wrapping_sub(y)),
                Mul => n(x.wrapping_mul(y)),
                DivS | RemS if y == 0 || (sx == i32::MIN && sy == -1 && k == DivS) => {
                    return Err("an unguarded i32 division".into());
                }
                DivU | RemU if y == 0 => return Err("an unguarded i32 division".into()),
                DivS => n(sx.wrapping_div(sy) as u32),
                DivU => n(x / y),
                RemS => n(sx.wrapping_rem(sy) as u32),
                RemU => n(x % y),
                And => n(x & y),
                Or => n(x | y),
                Xor => n(x ^ y),
                Shl => n(x.wrapping_shl(y)),
                ShrS => n(sx.wrapping_shr(y) as u32),
                ShrU => n(x.wrapping_shr(y)),
                Rotl => n(x.rotate_left(y % 32)),
                Rotr => n(x.rotate_right(y % 32)),
                Eq => b(x == y),
                Ne => b(x != y),
                LtS => b(sx < sy),
                LtU => b(x < y),
                GtS => b(sx > sy),
                GtU => b(x > y),
                LeS => b(sx <= sy),
                LeU => b(x <= y),
                GeS => b(sx >= sy),
                GeU => b(x >= y),
                _ => return Err(format!("{k:?} on i32")),
            }
        }
        ScalarTy::I64 => {
            let (x, y) = (a, c);
            let (sx, sy) = (x as i64, y as i64);
            match k {
                Add => x.wrapping_add(y),
                Sub => x.wrapping_sub(y),
                Mul => x.wrapping_mul(y),
                DivS | RemS if y == 0 || (sx == i64::MIN && sy == -1 && k == DivS) => {
                    return Err("an unguarded i64 division".into());
                }
                DivU | RemU if y == 0 => return Err("an unguarded i64 division".into()),
                DivS => sx.wrapping_div(sy) as u64,
                DivU => x / y,
                RemS => sx.wrapping_rem(sy) as u64,
                RemU => x % y,
                And => x & y,
                Or => x | y,
                Xor => x ^ y,
                Shl => x.wrapping_shl(y as u32),
                ShrS => sx.wrapping_shr(y as u32) as u64,
                ShrU => x.wrapping_shr(y as u32),
                Rotl => x.rotate_left((y % 64) as u32),
                Rotr => x.rotate_right((y % 64) as u32),
                Eq => b(x == y),
                Ne => b(x != y),
                LtS => b(sx < sy),
                LtU => b(x < y),
                GtS => b(sx > sy),
                GtU => b(x > y),
                LeS => b(sx <= sy),
                LeU => b(x <= y),
                GeS => b(sx >= sy),
                GeU => b(x >= y),
                _ => return Err(format!("{k:?} on i64")),
            }
        }
        ScalarTy::F64 => {
            let (x, y) = (f64_of(a), f64_of(c));
            match k {
                Add => (x + y).to_bits(),
                Sub => (x - y).to_bits(),
                Mul => (x * y).to_bits(),
                Div => (x / y).to_bits(),
                Min => wasm_min_max(x, y, true).to_bits(),
                Max => wasm_min_max(x, y, false).to_bits(),
                Copysign => x.copysign(y).to_bits(),
                Eq => b(x == y),
                Ne => b(x != y),
                Lt => b(x < y),
                Gt => b(x > y),
                Le => b(x <= y),
                Ge => b(x >= y),
                _ => return Err(format!("{k:?} on f64")),
            }
        }
        ScalarTy::F32 => {
            let (x, y) = (f32_of(a), f32_of(c));
            match k {
                Add => fbits32(x + y),
                Sub => fbits32(x - y),
                Mul => fbits32(x * y),
                Div => fbits32(x / y),
                Min => fbits32(wasm_min_max(f64::from(x), f64::from(y), true) as f32),
                Max => fbits32(wasm_min_max(f64::from(x), f64::from(y), false) as f32),
                Copysign => fbits32(x.copysign(y)),
                Eq => b(x == y),
                Ne => b(x != y),
                Lt => b(x < y),
                Gt => b(x > y),
                Le => b(x <= y),
                Ge => b(x >= y),
                _ => return Err(format!("{k:?} on f32")),
            }
        }
    })
}

/// `<k> a` at `ty`.
pub fn un(k: UnKind, ty: ScalarTy, a: u64) -> Result<u64, String> {
    use UnKind::*;
    let int = matches!(k, Eqz | Clz | Ctz | Popcnt);
    if int != ty.is_int() {
        return Err(format!("{k:?} does not take {}", ty.name()));
    }
    Ok(match ty {
        ScalarTy::I32 => {
            let x = a as u32;
            u64::from(match k {
                Eqz => u32::from(x == 0),
                Clz => x.leading_zeros(),
                Ctz => x.trailing_zeros(),
                _ => x.count_ones(),
            })
        }
        ScalarTy::I64 => match k {
            Eqz => b(a == 0),
            Clz => u64::from(a.leading_zeros()),
            Ctz => u64::from(a.trailing_zeros()),
            _ => u64::from(a.count_ones()),
        },
        ScalarTy::F64 => {
            let x = f64_of(a);
            match k {
                Neg => -x,
                Abs => x.abs(),
                Sqrt => x.sqrt(),
                Floor => x.floor(),
                Ceil => x.ceil(),
                Trunc => x.trunc(),
                _ => x.round_ties_even(),
            }
            .to_bits()
        }
        ScalarTy::F32 => {
            let x = f32_of(a);
            fbits32(match k {
                Neg => -x,
                Abs => x.abs(),
                Sqrt => x.sqrt(),
                Floor => x.floor(),
                Ceil => x.ceil(),
                Trunc => x.trunc(),
                _ => x.round_ties_even(),
            })
        }
    })
}

/// A conversion's meaning (see [`crate::Op::Convert`]); `Err` for a pair it does not take.
pub fn convert(from: ScalarTy, to: ScalarTy, signed: bool, a: u64) -> Result<u64, String> {
    use ScalarTy::*;
    let int_to_float = |v: u64| -> f64 {
        match (from, signed) {
            (I32, true) => f64::from(a as u32 as i32),
            (I32, false) => f64::from(a as u32),
            (I64, true) => v as i64 as f64,
            _ => v as f64,
        }
    };
    Ok(match (from, to) {
        (I64, I32) => a & 0xffff_ffff,
        (I32, I64) if signed => a as u32 as i32 as i64 as u64,
        (I32, I64) => a & 0xffff_ffff,
        (F64 | F32, I32 | I64) => {
            let x = if from == F64 { f64_of(a) } else { f64::from(f32_of(a)) };
            match (to, signed) {
                (I32, true) => u64::from(x as i32 as u32),
                (I32, false) => u64::from(x as u32),
                (I64, true) => x as i64 as u64,
                _ => x as u64,
            }
        }
        (I32 | I64, F64) => int_to_float(a).to_bits(),
        (I32 | I64, F32) => match (from, signed) {
            (I32, true) => fbits32(a as u32 as i32 as f32),
            (I32, false) => fbits32(a as u32 as f32),
            (I64, true) => fbits32(a as i64 as f32),
            _ => fbits32(a as f32),
        },
        (F64, F32) => fbits32(f64_of(a) as f32),
        (F32, F64) => f64::from(f32_of(a)).to_bits(),
        _ => return Err(format!("no conversion {} to {}", from.name(), to.name())),
    })
}

/// The type a reinterpretation from `from` gives.
pub fn reinterpreted(from: ScalarTy) -> ScalarTy {
    match from {
        ScalarTy::I32 => ScalarTy::F32,
        ScalarTy::F32 => ScalarTy::I32,
        ScalarTy::I64 => ScalarTy::F64,
        ScalarTy::F64 => ScalarTy::I64,
    }
}

/// The type a unary operation gives.
pub fn un_result(k: UnKind, ty: ScalarTy) -> ScalarTy {
    if k == UnKind::Eqz { ScalarTy::I32 } else { ty }
}

/// The type a binary operation gives.
pub fn bin_result(k: BinKind, ty: ScalarTy) -> ScalarTy {
    if k.is_compare() { ScalarTy::I32 } else { ty }
}
