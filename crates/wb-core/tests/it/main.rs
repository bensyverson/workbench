//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

mod commit;
mod debugger;
mod demo;
mod dock;
mod dock_model;
mod frame_cost;
mod gpu_findings;
mod live;
mod live_controls;
mod live_devices;
mod live_gpu;
mod live_keys;
mod live_panel;
mod live_review;
mod live_seen;
mod panes;
mod remote;
mod rev61c_probes;
mod rev62a_probes;
mod rev62d_probes;
mod session;
mod session_bench;
mod session_debugger;
mod session_dock;
mod session_fuzz;
mod session_keys;
mod session_mark;
mod session_run;
mod session_stage3;
mod session_texts;
mod session_timeline;
mod session_views;
mod texts;
mod texts_review;
mod workbench_page;
