//! Compiled Bench inside wasm, held to bench-eval, for `node --test` (`tests/parity.test.mjs`).
//! The test hands over one JSON request per case (`check_case`): the source, an entry, its
//! arguments, the budget and options. This module checks it, lowers it, runs bench-eval (the
//! reference, never the IR interpreter) and the compiled engine on the budget and with each of
//! steps, depth and cells cut one short, compares everything (value or failure, trap kind, place and
//! function, steps, depth and cells) and answers one line: `ok ...` or `DIFF ...`. JavaScript only
//! instantiates the modules; the comparing is Rust's. Natively this crate is empty.
#![allow(unsafe_code, reason = "raw wasm exports in `host`")]

// Natively this crate is empty: the engine's host is the page's wasm.
#[cfg(not(target_arch = "wasm32"))]
use {
    bench_check as _, bench_eval as _, bench_ir as _, bench_lir as _, bench_rt as _, bench_syntax as _,
    bench_wasm as _, wb_abi as _, wb_base as _, wb_commands as _, wb_core as _, wb_run as _, wb_wasm as _,
};

// The cases' logic is shared with the native tests of `bench-wasmi` by path (each gives it a `new_compiler`).
#[cfg(target_arch = "wasm32")]
mod case;
#[cfg(target_arch = "wasm32")]
mod host;
#[cfg(target_arch = "wasm32")]
mod live_program;
#[cfg(target_arch = "wasm32")]
#[path = "../../wb-core/tests/live_script/mod.rs"]
mod live_script;
#[cfg(target_arch = "wasm32")]
mod memory;
#[cfg(target_arch = "wasm32")]
#[path = "../../wb-run/tests/parity/mod.rs"]
mod parity;
#[cfg(target_arch = "wasm32")]
mod run_parity;
#[cfg(target_arch = "wasm32")]
#[path = "../../wb-run/tests/seeded/mod.rs"]
mod seeded;
#[cfg(target_arch = "wasm32")]
mod session;
#[cfg(target_arch = "wasm32")]
pub use host::*;

/// The compiler every check case runs on: the page's, here in the core's own wasm.
#[cfg(target_arch = "wasm32")]
fn new_compiler() -> bench_wasm::engine::Compiler {
    host::WasmBackend::compiler()
}
