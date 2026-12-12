//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

mod agent;
mod bench_actions;
mod exports;
mod page_exports;
mod rev80_heal;
mod saved_tag;
mod size;
mod stamp;
mod texts;
