//! Encodes a verified `bench_lir::Program` as wasm module bytes, by hand (no crates, no engine):
//! near one-to-one with the LIR, whose lowering already decided everything. See the README and
//! [the design](../../../project/2026-12-05-bench-wasm-design.md), sections 1, 3 and 5.

pub mod cache;
mod code;
mod emit;
pub mod engine;
pub mod meter;
mod module;
mod opcodes;
pub mod session;

pub mod leb;

use bench_lir::verify::Finding;
use bench_lir::{FuncId, Program};

/// The module name of every import the encoder declares.
pub const ENV: &str = "env";
/// The core's linear memory, imported (the module has none of its own).
pub const MEMORY: &str = "memory";
/// An immutable `i32` global holding the run block's address.
pub const BLOCK: &str = "block";
/// The heartbeat, `() -> ()`: a tick calls it every `bench_rt::BEAT_STEPS` steps, so the page hears that a long run is
/// working (the core exports it; project/2026-12-07-slow-workbench-design.md).
pub const RT_BEAT: &str = "rt_beat";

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

/// The module's bytes. Imports, in order: the core's `memory`, the `block` global, each of
/// the program's imports under its own module and name, then [`RT_BEAT`] when it ticks. Exports: one per entry, named by the
/// function, in `entries` order. No memory, table, data, element or start section.
pub fn encode(prog: &Program, entries: &[FuncId]) -> Result<Vec<u8>, EncodeError> {
    module::encode(prog, entries, Strip::NONE, Names::Omit)
}

/// Which names the module's name section carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Names {
    /// No name section: the bytes the goldens pin.
    Omit,
    /// Function names, so a profile says `parseExpr#12` instead of `wasm-function[412]`.
    Functions,
}

/// What a measurement leaves out of the emitted code, to price it (`scripts/interp-speed`). A
/// stripped module no longer traps where the original would, so it is for timing a program that
/// does not trap: never a product mode (compiled code counts exactly in the IDE).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Strip {
    /// The traps of checked arithmetic: overflow, division by zero, conversion, negative exponent.
    pub checks: bool,
    /// The budget: steps, call depth, cells (`Tick`, `Enter`, `Leave`, `Charge`, `Reserve`, `Hold`, `Settle`).
    pub charges: bool,
}

impl Strip {
    pub const NONE: Strip = Strip {
        checks: false,
        charges: false,
    };
    pub const CHECKS: Strip = Strip {
        checks: true,
        charges: false,
    };
    pub const CHARGES: Strip = Strip {
        checks: false,
        charges: true,
    };
    pub const BOTH: Strip = Strip {
        checks: true,
        charges: true,
    };

    /// A trap kind that [`Strip::checks`] drops: the arithmetic ones, not an index or a capacity.
    pub(crate) fn is_arithmetic(kind: bench_rt::TrapKind) -> bool {
        use bench_rt::TrapKind::*;
        matches!(kind, Overflow | DivisionByZero | Conversion | NegativeExponent)
    }
}

/// [`encode`] with `strip` left out of the code. See [`Strip`].
pub fn encode_with(prog: &Program, entries: &[FuncId], strip: Strip) -> Result<Vec<u8>, EncodeError> {
    module::encode(prog, entries, strip, Names::Omit)
}

/// [`encode_with`] plus a name section (function names, after the code), so a profiler or a
/// stack trace says `parseExpr` where it would say `wasm-function[412]`. The compiled engine
/// emits this; the bare encoders stay free of it, since their bytes are what the goldens pin.
pub fn encode_named(prog: &Program, entries: &[FuncId], strip: Strip) -> Result<Vec<u8>, EncodeError> {
    module::encode(prog, entries, strip, Names::Functions)
}
