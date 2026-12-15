//! One integration-test binary for the crate: each file beside this one is a module. To add a test file:
//! put it here and add `mod <name>;` below.

#[macro_use]
#[path = "../../../bench-ir/tests/run_common/mod.rs"]
mod run_common;
mod cache_key_probes;
mod cc;
#[path = "../cc_cache/mod.rs"]
mod cc_cache;
mod clamp;
mod corpus;
mod forms;
mod golden;
mod harness;
mod math;
mod memory;
mod memory_wasm;
mod ops;
mod ported;
mod probes;
mod strip_review;
