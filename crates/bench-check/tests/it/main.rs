//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

#[macro_use]
#[path = "../../../bench-syntax/tests/common/mutate.rs"]
mod mutate;
#[macro_use]
#[path = "../common/mod.rs"]
mod common;
mod advice;
mod advice_match;
mod audio_out;
mod calls;
mod cascade;
mod checker_messages;
mod control_int;
mod control_optional;
mod corpus;
mod coverage;
mod coverage_modules;
mod coverage_views;
mod diag69_messages;
mod fix;
mod fix_review;
mod fixits;
mod flow;
mod fuzz;
mod gpu_ranges;
mod gpu_type;
mod image_node;
mod mod50c_rulings;
mod modules_builders;
mod modules_case_max;
mod modules_cases;
mod modules_check;
mod modules_data;
mod modules_docs_pass;
mod modules_flow;
mod modules_frames;
mod modules_language;
mod modules_legs;
mod modules_names;
mod modules_numbers;
mod modules_params;
mod modules_parts;
mod modules_ports;
mod modules_programs;
mod modules_steps;
mod modules_time;
mod modules_typed;
mod modules_values;
mod modules_workbench;
mod names;
mod numbers;
mod package_data;
mod quarry;
mod rev49mod_probes;
mod rev58a_probes;
mod rev59_probes;
mod rev61c_probes;
mod rev64_msgs_probes;
mod rev67a_probes;
mod rev68c_probes;
mod rev71_probes;
mod rev72a_probes;
mod review47_flow_probes;
mod review47_probes;
mod review50_probes;
mod review50b_probes;
mod review51_probes;
mod review51b_probes;
mod review51c_probes;
mod review52_probes;
mod review53e_probes;
mod review55b_probes;
mod review_probes;
mod rulings;
mod state_reads;
mod surface_node;
mod tree;
mod use_forms;
mod values;
mod views_actions;
mod views_decls;
mod views_paths;
mod wide_data;
