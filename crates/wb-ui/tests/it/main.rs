//! One integration-test binary for the crate: each file beside this one is a module, so the
//! tests run as parallel threads and link once. To add a test file: put it here and add
//! `mod <name>;` below (a file left in `tests/` still runs, as its own binary).

mod accumulate;
mod click_point;
#[path = "../common/mod.rs"]
mod common;
mod controls;
mod controls_auto;
mod controls_curve;
mod controls_forms;
mod controls_grid;
mod controls_int;
mod controls_to;
mod diff;
mod drag;
mod files;
mod golden;
mod grips;
mod hold_gesture;
mod image;
mod image_probe;
mod js_defects_controls;
mod js_defects_render_check;
mod land;
mod lower;
mod measure;
mod panel;
mod read;
mod render_check;
mod render_check_bound;
mod render_check_transform;
mod rev60a_probes;
mod rev61c_probes;
mod rev69_ui_probes;
mod rev79b_bind_probes;
mod rev80_w009;
mod revc81_downs;
mod review_diff;
mod select;
mod send_native;
mod surface;
mod surface_accumulate;
mod surface_aggregates;
mod surface_data;
mod surface_picture;
mod table;
mod view;
