//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

mod audio;
mod commit;
mod frame;
mod gpu;
mod measure;
mod open;
mod page_tree;
mod page_words;
mod review61a;
mod review_event;
mod run;
mod seen;
mod view_ops;
