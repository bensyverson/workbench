//! Wasm's opcodes and value types, and the maps from LIR kinds to them.

use bench_lir::{BinKind, Mem, ScalarTy, UnKind};

pub const I32: u8 = 0x7f;
pub const I64: u8 = 0x7e;
pub const F32: u8 = 0x7d;
pub const F64: u8 = 0x7c;

pub const UNREACHABLE: u8 = 0x00;
pub const BLOCK: u8 = 0x02;
pub const LOOP: u8 = 0x03;
pub const IF: u8 = 0x04;
pub const ELSE: u8 = 0x05;
pub const END: u8 = 0x0b;
pub const BR: u8 = 0x0c;
pub const BR_IF: u8 = 0x0d;
pub const BR_TABLE: u8 = 0x0e;
pub const RETURN: u8 = 0x0f;
pub const CALL: u8 = 0x10;
pub const SELECT: u8 = 0x1b;
pub const LOCAL_GET: u8 = 0x20;
pub const LOCAL_SET: u8 = 0x21;
pub const GLOBAL_GET: u8 = 0x23;
pub const I32_CONST: u8 = 0x41;
pub const I64_CONST: u8 = 0x42;
pub const F32_CONST: u8 = 0x43;
pub const F64_CONST: u8 = 0x44;
/// The empty block type.
pub const VOID: u8 = 0x40;
/// The prefix of the non-trapping float-to-int, `memory.copy` and `memory.fill` instructions.
pub const PREFIX: u8 = 0xfc;
pub const MEMORY_COPY: u8 = 0x0a;
pub const MEMORY_FILL: u8 = 0x0b;

pub const I32_EQ: u8 = 0x46;
pub const I32_GT_S: u8 = 0x4a;
pub const I32_GT_U: u8 = 0x4b;
pub const I32_GE_S: u8 = 0x4e;
pub const I32_GE_U: u8 = 0x4f;
pub const I64_EQZ: u8 = 0x50;
pub const I64_AND: u8 = 0x83;
pub const I64_GT_U: u8 = 0x56;
pub const I32_ADD: u8 = 0x6a;
pub const I32_SUB: u8 = 0x6b;
pub const I64_ADD: u8 = 0x7c;
pub const I64_SUB: u8 = 0x7d;
pub const I32_WRAP_I64: u8 = 0xa7;
pub const I64_EXTEND_I32_U: u8 = 0xad;

pub fn val_type(t: ScalarTy) -> u8 {
    match t {
        ScalarTy::I32 => I32,
        ScalarTy::I64 => I64,
        ScalarTy::F32 => F32,
        ScalarTy::F64 => F64,
    }
}

/// The instruction for `Un(kind, ty)`, or `None` for a pair the LIR does not allow.
pub fn un_op(kind: UnKind, ty: ScalarTy) -> Option<u8> {
    use ScalarTy::*;
    use UnKind::*;
    Some(match (ty, kind) {
        (I32, Eqz) => 0x45,
        (I64, Eqz) => 0x50,
        (I32, Clz) => 0x67,
        (I32, Ctz) => 0x68,
        (I32, Popcnt) => 0x69,
        (I64, Clz) => 0x79,
        (I64, Ctz) => 0x7a,
        (I64, Popcnt) => 0x7b,
        (F32, Abs) => 0x8b,
        (F32, Neg) => 0x8c,
        (F32, Ceil) => 0x8d,
        (F32, Floor) => 0x8e,
        (F32, Trunc) => 0x8f,
        (F32, Nearest) => 0x90,
        (F32, Sqrt) => 0x91,
        (F64, Abs) => 0x99,
        (F64, Neg) => 0x9a,
        (F64, Ceil) => 0x9b,
        (F64, Floor) => 0x9c,
        (F64, Trunc) => 0x9d,
        (F64, Nearest) => 0x9e,
        (F64, Sqrt) => 0x9f,
        _ => return None,
    })
}

/// The instruction for `Bin(kind, ty)`, or `None` for a pair the LIR does not allow.
pub fn bin_op(kind: BinKind, ty: ScalarTy) -> Option<u8> {
    use BinKind::*;
    use ScalarTy::*;
    // Integer arithmetic and bit operations run in the same order at both widths, 0x6a and 0x7c.
    let int_arith = |base: u8| {
        let i = match kind {
            Add => 0,
            Sub => 1,
            Mul => 2,
            DivS => 3,
            DivU => 4,
            RemS => 5,
            RemU => 6,
            And => 7,
            Or => 8,
            Xor => 9,
            Shl => 10,
            ShrS => 11,
            ShrU => 12,
            Rotl => 13,
            Rotr => 14,
            _ => return None,
        };
        Some(base + i)
    };
    // Integer comparisons: 0x46 at 32 bits, 0x51 at 64.
    let int_cmp = |base: u8| {
        let i = match kind {
            Eq => 0,
            Ne => 1,
            LtS => 2,
            LtU => 3,
            GtS => 4,
            GtU => 5,
            LeS => 6,
            LeU => 7,
            GeS => 8,
            GeU => 9,
            _ => return None,
        };
        Some(base + i)
    };
    // Float arithmetic: 0x92 at 32 bits, 0xa0 at 64; comparisons 0x5b and 0x61.
    let float_arith = |base: u8| {
        let i = match kind {
            Add => 0,
            Sub => 1,
            Mul => 2,
            Div => 3,
            Min => 4,
            Max => 5,
            Copysign => 6,
            _ => return None,
        };
        Some(base + i)
    };
    let float_cmp = |base: u8| {
        let i = match kind {
            Eq => 0,
            Ne => 1,
            Lt => 2,
            Gt => 3,
            Le => 4,
            Ge => 5,
            _ => return None,
        };
        Some(base + i)
    };
    match ty {
        I32 => int_arith(0x6a).or_else(|| int_cmp(0x46)),
        I64 => int_arith(0x7c).or_else(|| int_cmp(0x51)),
        F32 => float_arith(0x92).or_else(|| float_cmp(0x5b)),
        F64 => float_arith(0xa0).or_else(|| float_cmp(0x61)),
    }
}

/// The bytes of a conversion between scalar types (`signed` picks the signed source or result),
/// or `None` for a pair the LIR does not allow. Float to integer is the saturating form.
pub fn convert_op(from: ScalarTy, to: ScalarTy, signed: bool) -> Option<Vec<u8>> {
    use ScalarTy::*;
    let pick = |s: u8, u: u8| if signed { s } else { u };
    Some(match (from, to) {
        (I64, I32) => vec![0xa7],
        (I32, I64) => vec![pick(0xac, 0xad)],
        (F32, I32) => vec![PREFIX, pick(0, 1)],
        (F64, I32) => vec![PREFIX, pick(2, 3)],
        (F32, I64) => vec![PREFIX, pick(4, 5)],
        (F64, I64) => vec![PREFIX, pick(6, 7)],
        (I32, F32) => vec![pick(0xb2, 0xb3)],
        (I64, F32) => vec![pick(0xb4, 0xb5)],
        (F64, F32) => vec![0xb6],
        (I32, F64) => vec![pick(0xb7, 0xb8)],
        (I64, F64) => vec![pick(0xb9, 0xba)],
        (F32, F64) => vec![0xbb],
        _ => return None,
    })
}

/// `Reinterpret`'s instruction, from the source type.
pub fn reinterpret_op(from: ScalarTy) -> u8 {
    match from {
        ScalarTy::F32 => 0xbc,
        ScalarTy::F64 => 0xbd,
        ScalarTy::I32 => 0xbe,
        ScalarTy::I64 => 0xbf,
    }
}

/// A load's opcode.
pub fn load_op(mem: Mem) -> u8 {
    match mem {
        Mem::I32 => 0x28,
        Mem::I64 => 0x29,
        Mem::F32 => 0x2a,
        Mem::F64 => 0x2b,
        Mem::I8S => 0x2c,
        Mem::I8U => 0x2d,
        Mem::I16S => 0x2e,
        Mem::I16U => 0x2f,
    }
}

/// A store's opcode (the 8- and 16-bit stores write the low bits, signed or not).
pub fn store_op(mem: Mem) -> u8 {
    match mem {
        Mem::I32 => 0x36,
        Mem::I64 => 0x37,
        Mem::F32 => 0x38,
        Mem::F64 => 0x39,
        Mem::I8S | Mem::I8U => 0x3a,
        Mem::I16S | Mem::I16U => 0x3b,
    }
}

/// The base-2 logarithm of an access's natural alignment, the memarg's hint.
pub fn align_log2(mem: Mem) -> u8 {
    match mem.bytes() {
        1 => 0,
        2 => 1,
        4 => 2,
        _ => 3,
    }
}
