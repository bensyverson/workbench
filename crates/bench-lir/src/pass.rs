//! The pass runner: a pass is a name and a function over a [`Program`], a pipeline is a list of
//! them, and every backend sees the program the pipeline leaves ([`default_pipeline`], applied by
//! [`crate::lower::lower_at`]). A pass changes how a program runs, never what it does: bench-eval
//! is the oracle, and the parity tests run it again after each pass (`run_checked` is the hook), so
//! a failure names its pass.
//!
//! Passes are plain function pointers, so a pipeline is data and a test can build its own,
//! including a deliberately wrong pass to prove the gate catches one. Timing is the caller's: this
//! library also builds for wasm, where there is no clock; [`size`] gives the other half of a
//! per-pass report.

use crate::lir::*;

/// One pass: its name (what a failure reports) and what it does to the whole program.
#[derive(Clone, Copy)]
pub struct Pass {
    pub name: &'static str,
    pub run: fn(&mut Program),
}

/// Hoists the uniqueness test of a list out of a loop that cannot share it: one test per entry of
/// the loop, not one per write ([`crate::unique_loops`]).
pub const UNIQUE_LOOPS: Pass = Pass {
    name: "unique-loops",
    run: crate::unique_loops::unique_loops,
};

/// Writes the fast paths of `Dup`, `Drop` and `Unique` in place ([`crate::inline_rc`]).
pub const INLINE_RC: Pass = Pass {
    name: "inline-rc",
    run: crate::inline_rc::inline_rc,
};

/// Gives locals with disjoint live ranges one slot ([`crate::reuse_locals`]).
pub const REUSE_LOCALS: Pass = Pass {
    name: "reuse-locals",
    run: crate::reuse_locals::reuse_locals,
};

/// The passes every lowering runs, in order.
pub fn default_pipeline() -> Vec<Pass> {
    vec![UNIQUE_LOOPS, INLINE_RC, REUSE_LOCALS]
}

/// Runs the passes in order.
pub fn run(p: &mut Program, pipeline: &[Pass]) {
    for pass in pipeline {
        (pass.run)(p);
    }
}

/// A checked run stopped at `pass` (the `index`th of the pipeline) because the check refused what it
/// left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassFailed<E> {
    pub pass: &'static str,
    pub index: usize,
    pub error: E,
}

/// Runs the passes in order and calls `check` on the program after each; the first refusal stops
/// the run, with the program as that pass left it, and names the pass.
pub fn run_checked<E>(
    p: &mut Program,
    pipeline: &[Pass],
    mut check: impl FnMut(&Pass, &Program) -> Result<(), E>,
) -> Result<(), PassFailed<E>> {
    for (index, pass) in pipeline.iter().enumerate() {
        (pass.run)(p);
        check(pass, p).map_err(|error| PassFailed {
            pass: pass.name,
            index,
            error,
        })?;
    }
    Ok(())
}

/// What a program weighs: for a per-pass report beside its time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub funcs: usize,
    /// Locals of every function, parameters included.
    pub locals: usize,
    pub stmts: usize,
    /// The most locals of any one function: the widest frame.
    pub widest: usize,
}

pub fn size(p: &Program) -> Size {
    Size {
        funcs: p.funcs.len(),
        locals: p.funcs.iter().map(|f| f.locals.len()).sum(),
        stmts: p
            .funcs
            .iter()
            .map(|f| f.blocks.iter().map(Vec::len).sum::<usize>())
            .sum(),
        widest: p.funcs.iter().map(|f| f.locals.len()).max().unwrap_or(0),
    }
}
