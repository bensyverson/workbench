//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

mod at;
mod book;
mod build;
mod bundle;
mod bundle_core;
mod bundle_loader;
mod bytes_file;
mod cli;
mod core_stamp;
mod csv_package;
mod data;
mod date_package;
mod fix;
mod format;
mod gpu;
mod gpu_check;
mod guide;
mod help;
mod host_uses;
mod json_package;
mod kit_packages;
mod package_hash;
mod packages;
mod page_only_errors;
mod play;
mod play_input;
mod png_package;
mod preview;
mod release_paths;
mod render_check;
mod rev60a_probes;
mod review51c_probes;
mod review52_probes;
mod review53d_play;
mod review56f_probes;
mod run;
mod run_book;
mod run_image;
mod run_layouts;
mod stages;
mod target_profiles;
mod trace;
mod warnings;
mod workbench;
