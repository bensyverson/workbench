//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

#[macro_use]
#[path = "../build_common/mod.rs"]
mod build_common;
#[macro_use]
#[path = "../common/mod.rs"]
mod common;
#[macro_use]
#[path = "../ports_common/mod.rs"]
mod ports_common;
mod actions;
mod budget;
mod budgets;
mod build_count;
mod chance;
mod coverage;
mod deep;
mod engine;
mod file_data;
mod file_data_legs;
mod files;
mod flow;
mod held;
mod host_fns;
mod json;
mod lists;
mod march;
mod modules_build;
mod modules_ranges;
mod name_text;
mod numbers;
mod out_path;
mod param_range;
mod param_refs;
mod ports;
mod rev48_probes;
mod rev48rt_probes;
mod rev58a_probes;
mod rev59_probes;
mod rev60a_probes;
mod rev64_msgs_probes;
mod rev65al_probes;
mod rev66a_probes;
mod rev67b_wprobes;
mod rev68b_probes;
mod review47_probes;
mod review50_bt_probes;
mod review51_probes;
mod review51b_probes;
mod review51c_probes;
mod review52_probes;
mod review60c_probes;
mod roots;
mod space;
mod stack;
mod stack_reuse;
mod strings;
mod ui_page;
mod vectors_f32;
mod views_decls;
mod views_paths;
mod walker_paths;
mod workbench_build;
mod writeback_kinds;
mod writeback_none;
mod writeback_points_in_record;
