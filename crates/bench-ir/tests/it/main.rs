//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

#[macro_use]
#[path = "../package_common/mod.rs"]
mod package_common;
#[macro_use]
#[path = "../../../bench-eval/tests/ports_common/mod.rs"]
mod ports_common;
#[macro_use]
#[path = "../common/mod.rs"]
mod common;
#[macro_use]
#[path = "../live_params_common/mod.rs"]
mod live_params_common;
#[macro_use]
#[path = "../progen/mod.rs"]
mod progen;
#[macro_use]
#[path = "../run_common/mod.rs"]
mod run_common;
mod builder_constants;
mod decide_gpu;
mod derived_fields;
mod entry_defaults;
mod every_node;
mod fail_operands;
mod file_constants;
mod gpu_slots;
mod interp;
mod interp_corpus;
mod live_params;
mod lower;
mod lower_hof;
mod lower_hof_rest;
mod lower_review49;
mod needs_gpu;
mod package_closures;
mod package_forms;
mod package_name_type;
mod package_typed_names;
mod parity_findings;
mod parity_gen;
mod parity_packages;
mod parity_ports;
mod parity_seeds;
mod profiles;
mod rev64_msgs_probes;
mod rev86_findings;
mod review50_ho_probes;
mod review50_interp_probes;
mod review50_probes;
mod review51_probes;
mod review51b_derived_probe;
mod review51b_probes;
mod review51c_probes;
mod review52_probes;
mod review53b_probes;
mod review53e_probes;
mod review60f_sites;
mod review60f_traps;
mod review_probes;
mod rng_next;
mod roots_parity;
mod shape;
mod space_parity;
mod types;
mod verify_negatives;
mod verify_rules;
