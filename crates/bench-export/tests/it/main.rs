//! One integration-test binary for the crate: each file beside this one is a module (add `mod <name>;`).

#[macro_use]
#[path = "../../../bench-ir/tests/live_params_common/mod.rs"]
mod live_params_common;
#[macro_use]
#[path = "../../../bench-ir/tests/package_common/mod.rs"]
mod package_common;
#[macro_use]
#[path = "../../../bench-rt/tests/common/mod.rs"]
mod rt_common;
mod adjust;
mod cc;
#[path = "../../../bench-c/tests/cc_cache/mod.rs"]
mod cc_cache;
mod compose;
mod fixtures;
mod hash_edges;
mod hash_parity;
mod hash_probe;
mod header;
mod host;
mod json_edges;
mod json_parity;
mod json_reasons;
mod json_ties;
mod memory;
mod oracle_memo;
mod parity;
mod pictures;
mod picwire;
mod platform_cli;
mod ports;
mod qrev_params;
mod record;
mod record_pictures;
mod record_saves;
mod rev_cli_probes;
mod rev_compose_probes;
mod rev_host_probes;
mod rev_probes;
mod rev_record_probes;
mod rev_run_probes;
mod rev_s2_param_probes;
mod rev_s_adjust_probes;
mod rev_save_diff;
mod session;
mod sha;
