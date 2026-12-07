//! The GPU path: a GPU LIR of typed expression trees, lowering to it from Bench IR, a verifier and
//! a GLSL ES 3.00 fragment emitter with a line map and a uniform table. See the README.
//!
//! ```text
//! bench_ir::Program ──lower──▶ Module (verified) ──emit──▶ Glsl { source, lines, uniforms }
//! ```
//!
//! No I/O and no crate beyond the workspace's; it builds for `wasm32-unknown-unknown`.

pub mod glsl;
pub mod lir;
pub mod lower;
pub mod names;
pub mod refuse;
pub mod verify;

pub use glsl::{Glsl, LineOrigin, emit};
pub use lir::*;
pub use lower::{Entry, Failure, MAX_UNIFORMS, lower};
pub use refuse::{Code, NotLowered};
pub use verify::{Finding, Rule, verify};

/// Lowers and emits in one call.
pub fn compile(prog: &bench_ir::Program, entry: Entry) -> Result<(Module, Glsl), Failure> {
    let module = lower(prog, entry)?;
    let glsl = emit(&module);
    Ok((module, glsl))
}
