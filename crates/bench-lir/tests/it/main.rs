//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

#[macro_use]
#[path = "../../../bench-ir/tests/live_params_common/mod.rs"]
mod live_params_common;
#[macro_use]
#[path = "../../../bench-ir/tests/package_common/mod.rs"]
mod package_common;
#[macro_use]
#[path = "../../../bench-eval/tests/ports_common/mod.rs"]
mod ports_common;
#[macro_use]
#[path = "../../../bench-ir/tests/progen/mod.rs"]
mod progen;
#[macro_use]
#[path = "../../../bench-ir/tests/run_common/mod.rs"]
mod run_common;
#[macro_use]
#[path = "../common/mod.rs"]
mod common;
#[macro_use]
#[path = "../lir_common/mod.rs"]
mod lir_common;
#[macro_use]
#[path = "../../../bench-rt/tests/common/mod.rs"]
mod rt_common;
mod beat;
mod borrow58;
mod bytes_packed;
mod float_text;
mod footprint;
mod fuzz87;
mod heap;
mod hex_parity;
mod int64;
mod interp;
mod layout;
mod lir_packages;
mod lirfix56_codec;
mod lower_boxed;
mod lower_clamp;
mod lower_corpus;
mod lower_data_base;
mod lower_edges;
mod lower_equal;
mod lower_fail_operands;
mod lower_hash;
mod lower_heap;
mod lower_list_changes;
mod lower_maps;
mod lower_params;
mod lower_ported;
mod lower_ports;
mod lower_range_convert;
mod lower_seeds;
mod lower_slice;
mod lower_strings;
mod pass_runner;
mod print;
mod rebase;
mod red_probe_c7efc460;
mod reuse_locals;
mod rev58f_probe;
mod rev59_probes;
mod rev59d_counts;
mod rev59d_probes;
mod rev60b_probes;
mod rev86_findings;
mod rev89c_repeat;
mod review53c_probes;
mod review54b_probes;
mod review54c_probes;
mod review55a_args;
mod review55a_probes;
mod review55c_probes;
mod review56d_probes;
mod review56e_probes;
mod review57b_eqmemo;
mod review57b_memo_key;
mod review57b_shared;
mod review57c_slice;
mod review57d_bench;
mod review57d_fuzz;
mod run_block;
mod session;
mod show_cost;
mod unique_loops;
mod verify_rules;
