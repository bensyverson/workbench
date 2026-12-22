//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

#[macro_use]
#[path = "../legs/mod.rs"]
mod leg_files;
#[macro_use]
#[path = "../seeded/mod.rs"]
mod seeded;
#[macro_use]
#[path = "../common/mod.rs"]
mod common;
#[macro_use]
#[path = "../parity/mod.rs"]
mod parity;
#[path = "../lowering_fixtures/mod.rs"]
mod lowering_fixtures;
#[macro_use]
#[path = "../composed/mod.rs"]
mod composed;
mod audio;
mod blob_cap;
mod blobs_read;
mod build_keys;
mod c_child;
mod composed_audio;
mod composed_display;
mod composed_rebuild;
mod composed_timeline;
mod debug_hooks;
mod dogfood_legs;
mod driver;
mod each_port_log;
mod engines;
mod first_state;
mod hash_every;
mod held_texts;
mod host_ask;
mod host_file;
mod host_keep;
mod host_offers;
mod host_persist;
mod host_pictures;
mod host_save;
mod input_phase;
mod js_defects_timeline;
mod keep_data_kind;
mod lens_shape;
mod lowering_forms;
mod modules_run;
mod package_reload;
mod param_fields;
mod param_ranges;
mod params_record;
mod part_reads;
mod ports_each;
mod rebuild;
mod rebuild_crossing;
mod rebuild_landing;
mod rebuild_state;
mod replay;
mod replay_judged;
mod rev61c_probes;
mod rev64b_dbg_probes;
mod rev65r_probes;
mod rev69run_probes;
mod rev69run_wb;
mod rev82b_part_keys;
mod rev94c_probes;
mod rev_s_crossing_probes;
mod revc81_text_probes;
mod revc84_part_key_fuzz;
mod review53d_edges;
mod review53d_probes;
mod review54a_probes;
mod review55d_probes;
mod review56c_probes;
mod review59b_probes;
mod review60c_probes;
mod review60e_probes;
mod review64_audio;
mod review64_probes;
mod review64b_audio;
mod review_params;
mod review_probes;
mod run;
mod seams;
mod seconds;
mod slow_example;
mod state_path;
mod target;
mod text80_record_bytes;
mod timeline;
mod wall_clock;
mod workbench;
