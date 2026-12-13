//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

mod declared;
mod edges;
mod golden;
mod invariants;
mod measure;
mod picture;
mod png_rgba;
