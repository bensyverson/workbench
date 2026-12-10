//! The linear memory a Program's run needs at least, read off its lowering with nothing run: the
//! region a resident session holds once it has opened ([`crate::session`]). That is the null guard
//! and the run block, the constants image, the session's chunk (the state's home and spare, `p`'s
//! home, every hook's args and result areas) and, when writing `p` allocates (a Program's value
//! holds its name, a `String`), the allocator's first chunk. A target's hard memory limit refuses a
//! Program that could never start there (`bench_ir::profile::check_memory`). What a run takes
//! beyond it depends on the run: a list that grows takes more chunks.

use crate::lir;
use crate::prelude::CHUNK_BYTES;
use crate::region::{DATA_BASE, MIN_CHUNK};
use crate::session::{OpenError, session_bytes};
use bench_ir::Program;

/// The bytes of each part, each as the region lays it out (16-aligned, a chunk at least
/// [`MIN_CHUNK`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Footprint {
    /// The null guard and the run block: [`DATA_BASE`].
    pub run_block: u32,
    /// The constants image (strings, tables).
    pub constants: u32,
    /// The session's chunk: the homes and the hooks' areas.
    pub state: u32,
    /// The allocator's first chunk, when writing the Program's value allocates; else 0.
    pub heap: u32,
}

impl Footprint {
    pub fn total(&self) -> u64 {
        u64::from(self.run_block) + u64::from(self.constants) + u64::from(self.state) + u64::from(self.heap)
    }
}

/// The footprint of a session over `ir`'s `hooks`, lowered as `lir` (`lower::lower(ir, hooks)`).
pub fn footprint(ir: &Program, lir: &lir::Program, hooks: &[&str]) -> Result<Footprint, OpenError> {
    let (session, p_allocates) = session_bytes(ir, hooks)?;
    let chunk = |min: u32| min.max(MIN_CHUNK).next_multiple_of(16);
    Ok(Footprint {
        run_block: DATA_BASE,
        constants: (lir.data.len() as u32).next_multiple_of(16),
        state: chunk(session),
        heap: if p_allocates { chunk(CHUNK_BYTES as u32) } else { 0 },
    })
}
