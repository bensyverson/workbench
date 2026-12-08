//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

#[macro_use]
#[path = "../common/mod.rs"]
mod common;
mod ast;
mod depth;
mod format;
mod format_probes;
mod frames;
mod fuzz;
mod golden;
mod gpu_word;
mod keyword_labels;
mod messages;
mod modules;
mod prerelease;
mod rev49mod_probes;
mod review51b_probes;
mod review_probes;
mod review_probes_mix;
mod review_probes_nodes;
mod review_probes_offsets;
mod review_probes_soup;
mod review_probes_spans;
mod review_probes_spec;
mod tokens;
mod ui_block;
mod use_forms;
