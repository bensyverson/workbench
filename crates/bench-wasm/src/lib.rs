//! Encodes a verified `bench_lir::Program` as wasm module bytes, by hand (no crates, no engine):
//! near one-to-one with the LIR, whose lowering already decided everything. See the README and
//! [the design](../../../project/2026-12-05-bench-wasm-design.md), sections 1, 3 and 5.

mod code;
mod emit;
pub mod engine;
mod module;
mod opcodes;

pub mod leb;

use bench_lir::verify::Finding;
use bench_lir::{FuncId, Program};

/// The module name of every import the encoder declares.
pub const ENV: &str = "env";
/// The core's linear memory, imported (the module has none of its own).
pub const MEMORY: &str = "memory";
/// An immutable `i32` global holding the run block's address.
pub const BLOCK: &str = "block";

/// Why a program was not encoded.
#[derive(Clone, Debug, PartialEq)]
pub enum EncodeError {
    /// The verifier found something: a kit bug, never the author's.
    Unverified(Vec<Finding>),
    /// An entry that is not a function of the program.
    BadEntry(FuncId),
    /// Two entries with one name.
    DuplicateExport(String),
    /// A program that passed the verifier but that the encoder cannot express (a bug here).
    Malformed(String),
}

/// The module's bytes. Imports, in order: the core's `memory`, the `block` global, then each of
/// the program's imports under its own module and name. Exports: one per entry, named by the
/// function, in `entries` order. No memory, table, data, element or start section.
pub fn encode(prog: &Program, entries: &[FuncId]) -> Result<Vec<u8>, EncodeError> {
    module::encode(prog, entries)
}
