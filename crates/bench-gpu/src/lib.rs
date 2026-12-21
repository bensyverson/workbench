//! The GPU path: a GPU LIR of typed expression trees, lowering to it from Bench IR, a verifier and
//! a GLSL ES 3.00 fragment emitter with a line map and a uniform table. See the README.
//!
//! ```text
//! bench_ir::Program ──lower──▶ Module (verified) ──emit──▶ Glsl { source, lines, uniforms }
//! ```
//!
//! No I/O and no crate beyond the workspace's; it builds for `wasm32-unknown-unknown`.

pub mod compare;
pub mod cost;
pub mod glsl;
pub mod lir;
pub mod lower;
pub mod names;
pub mod refuse;
pub mod role;
pub mod trace;
pub mod verify;

pub use cost::{Cost, HeavyLoop, estimate};
pub use glsl::{FRAME, Glsl, LineOrigin, OUTPUT, RESOLUTION, emit, emit_framed, emit_role};
pub use lir::*;
pub use lower::{Entry, Failure, HOST_UNIFORM_ROWS, MAX_UNIFORMS, lower, lower_role};
pub use refuse::{Code, NotLowered};
pub use role::{ACC, PASS, PASSES, Role, emit_mean};
pub use trace::{
    MAX_STEPS, PixelTrace, Step, color_of, pixel_at, pixel_input, pixel_val, trace_pixel, trace_pixel_capped,
};
pub use verify::{Finding, Rule, verify};

/// Lowers and emits in one call.
pub fn compile(prog: &bench_ir::Program, entry: Entry) -> Result<(Module, Glsl), Failure> {
    let module = lower(prog, entry)?;
    let glsl = emit(&module);
    Ok((module, glsl))
}

/// Lowers and emits with the pixel's input in a frame ([`emit_framed`]).
pub fn compile_framed(prog: &bench_ir::Program, entry: Entry) -> Result<(Module, Glsl), Failure> {
    let module = lower(prog, entry)?;
    let glsl = emit_framed(&module);
    Ok((module, glsl))
}

/// Lowers and emits one of an accumulating surface's programs ([`Role`]).
pub fn compile_role(prog: &bench_ir::Program, entry: Entry, role: Role) -> Result<(Module, Glsl), Failure> {
    let module = lower_role(prog, entry, role)?;
    let glsl = emit_role(&module, role);
    Ok((module, glsl))
}
