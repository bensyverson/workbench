//! The C text of the LIR's scalar vocabulary: types, constants, memory accesses and the unary, binary and
//! conversion operations. The meaning of each is `bench_lir::ops`; the helpers they name are in
//! `c/runtime.c`. An `i32` is a `u32`, an `i64` a `u64`, so arithmetic wraps and a signed operation casts.

use bench_lir::lir::{BinKind, Const, Mem, ScalarTy, UnKind};

use crate::error::EmitError;

pub fn cty(t: ScalarTy) -> &'static str {
    match t {
        ScalarTy::I32 => "u32",
        ScalarTy::I64 => "u64",
        ScalarTy::F32 => "float",
        ScalarTy::F64 => "double",
    }
}

/// One letter per scalar type, to name a result struct (`R_sid` is a status, an `i32` and an `f64`).
pub fn letter(t: ScalarTy) -> char {
    match t {
        ScalarTy::I32 => 'i',
        ScalarTy::I64 => 'l',
        ScalarTy::F32 => 'f',
        ScalarTy::F64 => 'd',
    }
}

/// A finite float as a C hex literal (exact, and readable beside a decimal); `None` for a NaN or an
/// infinity, which the caller writes from bits.
fn hex_float(bits: u64, mant_bits: u32, exp_bits: u32) -> Option<String> {
    let sign = bits >> (mant_bits + exp_bits) != 0;
    let exp = ((bits >> mant_bits) & ((1 << exp_bits) - 1)) as i64;
    let mant = bits & ((1 << mant_bits) - 1);
    if exp == (1 << exp_bits) - 1 {
        return None;
    }
    let bias = (1i64 << (exp_bits - 1)) - 1;
    // Pad the mantissa to whole hex digits.
    let pad = (4 - mant_bits % 4) % 4;
    let digits = ((mant_bits + pad) / 4) as usize;
    let frac = format!("{:0digits$x}", mant << pad);
    let frac = frac.trim_end_matches('0');
    let s = if sign { "-" } else { "" };
    Some(match (exp, mant) {
        (0, 0) => format!("{s}0.0"),
        (0, _) => format!("{s}0x0.{frac}p{}", 1 - bias),
        _ if frac.is_empty() => format!("{s}0x1p{}", exp - bias),
        _ => format!("{s}0x1.{frac}p{}", exp - bias),
    })
}

pub fn konst(c: Const) -> String {
    match c {
        Const::I32(v) => format!("{}u", v as u32),
        Const::I64(v) => format!("UINT64_C({})", v as u64),
        Const::F64(v) => match hex_float(v.to_bits(), 52, 11) {
            Some(h) => h,
            None => format!("F64C(0x{:016x}ull)", v.to_bits()),
        },
        Const::F32(v) => match hex_float(u64::from(v.to_bits()), 23, 8) {
            Some(h) => format!("{h}f"),
            None => format!("F32C(0x{:08x}u)", v.to_bits()),
        },
    }
}

/// The address of an access: the operand plus its offset, as a `u64` so it cannot wrap.
pub fn address(a: &str, off: u32) -> String {
    if off == 0 {
        a.to_string()
    } else {
        format!("A({a}, {off}u)")
    }
}

pub fn load(m: Mem, addr: &str) -> String {
    let f = match m {
        Mem::I8S => "ld_s8",
        Mem::I8U => "ld_u8",
        Mem::I16S => "ld_s16",
        Mem::I16U => "ld_u16",
        Mem::I32 => "ld_i32",
        Mem::I64 => "ld_i64",
        Mem::F32 => "ld_f32",
        Mem::F64 => "ld_f64",
    };
    format!("{f}(x, {addr})")
}

pub fn store(m: Mem, addr: &str, v: &str) -> String {
    let f = match m {
        Mem::I8S | Mem::I8U => "st_8",
        Mem::I16S | Mem::I16U => "st_16",
        Mem::I32 => "st_i32",
        Mem::I64 => "st_i64",
        Mem::F32 => "st_f32",
        Mem::F64 => "st_f64",
    };
    format!("{f}(x, {addr}, {v});")
}

fn bad(what: String) -> EmitError {
    EmitError::Invalid(what)
}

pub fn un(k: UnKind, ty: ScalarTy, a: &str) -> Result<String, EmitError> {
    use UnKind::*;
    Ok(match (k, ty) {
        (Eqz, ScalarTy::I32 | ScalarTy::I64) => format!("(u32)({a} == 0)"),
        (Clz, ScalarTy::I32) => format!("clz32({a})"),
        (Clz, ScalarTy::I64) => format!("clz64({a})"),
        (Ctz, ScalarTy::I32) => format!("ctz32({a})"),
        (Ctz, ScalarTy::I64) => format!("ctz64({a})"),
        (Popcnt, ScalarTy::I32) => format!("popcnt32({a})"),
        (Popcnt, ScalarTy::I64) => format!("popcnt64({a})"),
        (Neg, ScalarTy::F64 | ScalarTy::F32) => format!("(-({a}))"),
        (Abs, ScalarTy::F64) => format!("fabs({a})"),
        (Abs, ScalarTy::F32) => format!("fabsf({a})"),
        (Sqrt, ScalarTy::F64) => format!("sqrt({a})"),
        (Sqrt, ScalarTy::F32) => format!("sqrtf({a})"),
        (Floor, ScalarTy::F64) => format!("floor({a})"),
        (Floor, ScalarTy::F32) => format!("floorf({a})"),
        (Ceil, ScalarTy::F64) => format!("ceil({a})"),
        (Ceil, ScalarTy::F32) => format!("ceilf({a})"),
        (Trunc, ScalarTy::F64) => format!("trunc({a})"),
        (Trunc, ScalarTy::F32) => format!("truncf({a})"),
        // round half to even: the default rounding mode, which nothing here changes
        (Nearest, ScalarTy::F64) => format!("nearbyint({a})"),
        (Nearest, ScalarTy::F32) => format!("nearbyintf({a})"),
        (k, t) => return Err(bad(format!("unary {k:?} at {}", t.name()))),
    })
}

pub fn bin(k: BinKind, ty: ScalarTy, a: &str, b: &str) -> Result<String, EmitError> {
    use BinKind::*;
    let (s, mask, tag) = match ty {
        ScalarTy::I32 => ("i32", 31, "32"),
        ScalarTy::I64 => ("i64", 63, "64"),
        ScalarTy::F32 | ScalarTy::F64 => {
            let f32_ = ty == ScalarTy::F32;
            return Ok(match k {
                Add => format!("({a} + {b})"),
                Sub => format!("({a} - {b})"),
                Mul => format!("({a} * {b})"),
                Div => format!("({a} / {b})"),
                Min => format!("wmin{}({a}, {b})", if f32_ { "32" } else { "64" }),
                Max => format!("wmax{}({a}, {b})", if f32_ { "32" } else { "64" }),
                Copysign => format!("copysign{}({a}, {b})", if f32_ { "f" } else { "" }),
                Eq => format!("(u32)({a} == {b})"),
                Ne => format!("(u32)({a} != {b})"),
                Lt => format!("(u32)({a} < {b})"),
                Gt => format!("(u32)({a} > {b})"),
                Le => format!("(u32)({a} <= {b})"),
                Ge => format!("(u32)({a} >= {b})"),
                k => return Err(bad(format!("binary {k:?} at {}", ty.name()))),
            });
        }
    };
    let u = cty(ty);
    Ok(match k {
        Add => format!("({a} + {b})"),
        Sub => format!("({a} - {b})"),
        Mul => format!("({a} * {b})"),
        DivS => format!("div_s{tag}(x, {a}, {b})"),
        DivU => format!("div_u{tag}(x, {a}, {b})"),
        RemS => format!("rem_s{tag}(x, {a}, {b})"),
        RemU => format!("rem_u{tag}(x, {a}, {b})"),
        And => format!("({a} & {b})"),
        Or => format!("({a} | {b})"),
        Xor => format!("({a} ^ {b})"),
        Shl => format!("({a} << ({b} & {mask}))"),
        ShrS => format!("({u})(({s}){a} >> ({b} & {mask}))"),
        ShrU => format!("({a} >> ({b} & {mask}))"),
        Rotl => format!("rotl{tag}({a}, {b})"),
        Rotr => format!("rotr{tag}({a}, {b})"),
        Eq => format!("(u32)({a} == {b})"),
        Ne => format!("(u32)({a} != {b})"),
        LtS => format!("(u32)(({s}){a} < ({s}){b})"),
        LtU => format!("(u32)({a} < {b})"),
        GtS => format!("(u32)(({s}){a} > ({s}){b})"),
        GtU => format!("(u32)({a} > {b})"),
        LeS => format!("(u32)(({s}){a} <= ({s}){b})"),
        LeU => format!("(u32)({a} <= {b})"),
        GeS => format!("(u32)(({s}){a} >= ({s}){b})"),
        GeU => format!("(u32)({a} >= {b})"),
        k => return Err(bad(format!("binary {k:?} at {}", ty.name()))),
    })
}

pub fn convert(from: ScalarTy, to: ScalarTy, signed: bool, a: &str) -> Result<String, EmitError> {
    use ScalarTy::*;
    Ok(match (from, to, signed) {
        (I64, I32, _) => format!("(u32){a}"),
        (I32, I64, true) => format!("(u64)(i64)(i32){a}"),
        (I32, I64, false) => format!("(u64){a}"),
        (F64, I32, true) => format!("f64_to_i32s({a})"),
        (F64, I32, false) => format!("f64_to_i32u({a})"),
        (F64, I64, true) => format!("f64_to_i64s({a})"),
        (F64, I64, false) => format!("f64_to_i64u({a})"),
        (F32, I32, true) => format!("f64_to_i32s((double){a})"),
        (F32, I32, false) => format!("f64_to_i32u((double){a})"),
        (F32, I64, true) => format!("f64_to_i64s((double){a})"),
        (F32, I64, false) => format!("f64_to_i64u((double){a})"),
        (I32, F64, true) => format!("(double)(i32){a}"),
        (I32, F64, false) | (I64, F64, false) => format!("(double){a}"),
        (I64, F64, true) => format!("(double)(i64){a}"),
        (I32, F32, true) => format!("(float)(i32){a}"),
        (I32, F32, false) | (I64, F32, false) => format!("(float){a}"),
        (I64, F32, true) => format!("(float)(i64){a}"),
        (F64, F32, _) => format!("(float){a}"),
        (F32, F64, _) => format!("(double){a}"),
        (f, t, _) => return Err(bad(format!("convert {} to {}", f.name(), t.name()))),
    })
}

/// The same bits as the other type of one width.
pub fn reinterpret(from: ScalarTy, a: &str) -> String {
    match from {
        ScalarTy::I32 => format!("f32_of_bits({a})"),
        ScalarTy::F32 => format!("bits_of_f32({a})"),
        ScalarTy::I64 => format!("f64_of_bits({a})"),
        ScalarTy::F64 => format!("bits_of_f64({a})"),
    }
}
