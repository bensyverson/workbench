//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

#[macro_use]
#[path = "../../../bench-eval/tests/ports_common/mod.rs"]
mod ports_common;
#[macro_use]
#[path = "../../../bench-ir/tests/run_common/mod.rs"]
mod run_common;
#[macro_use]
#[path = "../common/mod.rs"]
mod common;
mod cache_shape;
mod fixture;
mod lowered_corpus;
mod names;
mod node_goldens;
mod optics_module;
mod parity_cases;
mod rev68a_probes;
mod strip;
mod structure;
