#![allow(dead_code)]

pub mod cases;
pub mod decode;

use bench_lir::*;
use bench_wasm::encode;
use decode::{Body, Module};

pub use ScalarTy::{F32, F64, I32, I64};

pub fn single(f: Func) -> Program {
    let mut p = Program::default();
    p.add_func(f);
    p
}

pub fn encode_ok(p: &Program, entries: &[FuncId]) -> Vec<u8> {
    match encode(p, entries) {
        Ok(b) => b,
        Err(e) => panic!("encode failed: {e:?}"),
    }
}

pub fn decoded(p: &Program) -> Module {
    decode::decode(&encode_ok(p, &[]))
}

/// The `i`th function's body of the program, encoded with no entries.
pub fn body(p: &Program, i: usize) -> Body {
    decoded(p).bodies.remove(i)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
}

pub fn l(i: u32) -> Operand {
    Operand::Local(LocalId(i))
}
