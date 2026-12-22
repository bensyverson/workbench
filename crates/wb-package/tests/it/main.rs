//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

#[path = "../common/origin_pkg.rs"]
mod common;

mod bundle;
mod check;
mod examples_current;
mod golden;
mod hash;
mod manifest;
mod notices;
mod origin;
mod paths;
mod rev49_probes;
mod zip;
