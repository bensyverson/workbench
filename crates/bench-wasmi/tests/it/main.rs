//! The native compiled engine held to the tree walker: the check cdylib's own cases, sessions and
//! parity scenarios (`crates/bench-wasm-check/src`, included by path so one comparer serves V8 and
//! wasmi) run here over this crate's backend, the CLI verbs run with it as the host's compiler, and
//! the backend's own limits, allocator and failure paths are tested directly.
#![allow(
    dead_code,
    unused_imports,
    unused_variables,
    reason = "the shared files serve a wasm host too"
)]

use bench_wasm::engine::Compiler;

/// What the shared check files ask for: a compiler over the engine under test.
pub fn new_compiler() -> Compiler {
    bench_wasmi::compiler()
}

#[path = "../../../bench-wasm-check/src/case.rs"]
mod case;
#[path = "../../../bench-wasm-check/src/live_program.rs"]
mod live_program;
#[path = "../../../wb-core/tests/live_script/mod.rs"]
mod live_script;
#[path = "../../../wb-run/tests/lowering_fixtures/mod.rs"]
mod lowering_fixtures;
#[path = "../../../wb-run/tests/parity/mod.rs"]
mod parity;
#[path = "../../../bench-wasm-check/src/run_parity.rs"]
mod run_parity;
#[path = "../../../wb-run/tests/seeded/mod.rs"]
mod seeded;
#[path = "../../../bench-wasm-check/src/session.rs"]
mod session;

mod backend;
mod blob_reads;
mod bytes;
mod cases;
mod cli;
mod common;
mod int64;
mod lowering_forms;
mod parity_runs;
mod ported;
mod review_probes;
mod review_probes2;
mod session_memory;
mod sessions;
mod workbenches;
