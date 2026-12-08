//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

#[macro_use]
#[path = "../common/mod.rs"]
mod common;
mod beat;
mod encodings;
mod names;
mod param_values;
mod reader;
mod rev48rt_probes;
mod rev56b_probes;
mod values;
