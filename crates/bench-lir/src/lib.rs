//! The memory LIR under bench-wasm ([the design](../../project/2026-12-05-bench-wasm-design.md),
//! sections 1 to 3): scalar code in structured control over one linear memory, the layout function
//! every consumer shares, the run block, the region, the runtime prelude written in LIR, a
//! verifier, a deterministic printer and an interpreter that reports bench-rt's `Trap` and
//! `Counts`. See the README.

pub mod bridge;
pub mod codec;
pub mod footprint;
pub mod inline_rc;
pub mod interp;
pub mod layout;
pub mod lir;
pub mod lower;
pub mod machine;
pub mod native_session;
pub mod ops;
pub mod pass;
pub mod prelude;
pub mod print;
pub mod reader;
pub mod region;
pub mod reuse_locals;
pub mod run_block;
pub mod session;
pub mod unique_loops;
pub mod verify;

pub use interp::{Imports, LirError, MAX_FRAMES, NoImports, RT_CHUNK, Returned, Run};
pub use machine::Machine;
pub use native_session::LirSession;
pub use prelude::{PreludeError, add_prelude};
pub use region::Region;

pub use layout::{
    LayoutError, MAX_TYPE_DEPTH, Shape, align_up, box_contents, heap_table, is_boxed, layout, pointers_of,
};
pub use lir::*;
