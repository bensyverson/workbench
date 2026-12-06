//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

#[macro_use]
#[path = "../common/mod.rs"]
mod common;
mod composed;
mod coverage;
mod frames;
mod package_frames;
mod page;
mod ports;
mod review55e_probes;
mod review56f_probes;
mod rules;
mod sites;
mod wires;
mod workbenches;
