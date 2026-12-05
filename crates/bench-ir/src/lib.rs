//! Bench IR: a typed, structured tree of statements and expressions over numbered locals, one
//! function per monomorphic function, with every type in one interned table. See
//! `project/2026-12-04-bench-ir-design.md` and the README.

pub mod build;
pub mod interp;
pub mod ir;
pub mod lower;
pub mod print;
pub mod span;
pub mod types;
pub mod verify;

pub use build::FuncBuilder;
pub use ir::*;
pub use lower::{LowerError, lower, lower_in};
pub use print::{PrintOptions, print_program, print_program_with};
pub use span::SrcSpan;
pub use types::*;
pub use verify::{Finding, Node, PrimSigs, Rule, verify, verify_with};
