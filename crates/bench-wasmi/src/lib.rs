//! The native host's compiled engine: [`bench_wasm::engine::Backend`] over wasmi, so `wb` and the
//! Rust tests run compiled Bench (lowered by bench-lir, encoded by bench-wasm) as the page does in V8.
//! The core stays native; only the module runs in wasmi, which is about 8 to 15 times the tree
//! walker on numeric code ([the measurement](../../project/2026-12-09-native-wasm-runtime-measured.md)).
//!
//! The backend is one wasmi [`Store`] whose data ([`Host`]) holds everything the module's imports
//! reach: the one linear memory (the module imports it, as in the page), the function table, the
//! chunk allocator and the session regions. A host function gets the store back as a `Caller`, so
//! there is no shared cell, no `Rc` and no `unsafe`: wasmi's `Send + Sync` bound on host functions
//! is met because they capture nothing.

mod arena;
mod backend;
mod imports;

pub use backend::{Be, Host, Limits, WasmiBackend};

use bench_wasm::engine::Compiler;

/// A compiled-code engine over wasmi with the default limits: what a native host's
/// `Host::compiler` holds.
pub fn compiler() -> Compiler {
    Compiler::new(Box::new(WasmiBackend::new(Limits::default())))
}

/// As [`compiler`], with the limits given.
pub fn compiler_with(limits: Limits) -> Compiler {
    Compiler::new(Box::new(WasmiBackend::new(limits)))
}
