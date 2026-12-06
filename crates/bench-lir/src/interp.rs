//! The LIR interpreter's public types: what compiled code means, run natively over a
//! [`crate::Region`] by [`crate::Machine`].

use bench_rt::{Counts, Trap};

use crate::lir::*;

/// The import name the machine serves itself: a new chunk for the region.
pub const RT_CHUNK: &str = "rt_chunk";

/// The most frames a call may stack. Past it the run traps `depth` at the `Enter` site last
/// passed, however large the depth budget: the ceiling is the engine's, so the count may differ
/// from bench-eval's. Uncounted recursion (no `Enter` yet) is an internal error.
pub const MAX_FRAMES: usize = 1 << 18;

/// The most local-variable words all frames may hold together (256 MiB), so a few huge frames
/// cannot take gigabytes outside the region limit; past it, the same depth trap as `MAX_FRAMES`.
pub const MAX_STACK_WORDS: usize = 1 << 25;

/// The host's functions behind a program's imports (bench-math's and the like). `rt_chunk` is
/// the machine's own and never reaches this, and neither does `rt_prim`: the machine serves it
/// with the host's [`Imports::bridge`], since a bridged call needs the region and a nested call of
/// the program's `rt_alloc`.
pub trait Imports {
    fn call(&mut self, import: &Import, args: &[Const]) -> Result<Vec<Const>, String>;
    /// The running program's primitive bridge, if the host has one: without it a call of
    /// `rt_prim` is an internal error.
    fn bridge(&self) -> Option<&crate::bridge::Bridge> {
        None
    }
}

/// A host with no imports: any call of one is an internal error.
pub struct NoImports;

impl Imports for NoImports {
    fn call(&mut self, import: &Import, _: &[Const]) -> Result<Vec<Const>, String> {
        Err(format!("no import {}.{}", import.module, import.name))
    }
}

/// How a call ended, when it did not trap.
#[derive(Clone, Debug, PartialEq)]
pub enum Returned {
    Value(Vec<Const>),
    Failed(Vec<Const>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum LirError {
    /// A Bench trap, from the site table.
    Trap(Trap),
    /// A bug in the program or the lowering (a bad id, an unguarded division, an access outside
    /// memory, a missing import), never a Bench trap.
    Internal(String),
}

/// One run's result and counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub result: Result<Returned, LirError>,
    pub counts: Counts,
}
