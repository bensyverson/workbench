//! C8KSPq: a 60 s drag on a package literal at display rate keeps a Version of the package files per distinct
//! value, each named by a rebuild in the run's log, so none can be dropped. A Version stores only the files that
//! differ from the files the run opened with, so the run's growth is a small fraction of a full copy per frame.
//! This test drives both drags — one on the camera
//! workbench's lens package file (the Grip's handle on `surface[0].radius`) and one of the same length on an
//! entry-file literal (the `sensor` slider's `param(...)` literal) — and reports how many Versions the run holds
//! and their total bytes at the end, and holds the bytes to a budget. Run in release, ignored by the suite (it
//! drives 3,600 frames twice; the prerelease suite runs it):
//! `CARGO_BUILD_JOBS=4 cargo test --release -p wb-core --test it a_long_drag_on_a_package_literal -- --ignored --nocapture`.

use super::session_bench_package_grip::{handle, open, pointer};
use super::session_bench_package_write::{CAMERA, LENSBENCH, files};
use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live_bench::LiveBench;
use wb_sweep::Sweep;

/// 60 s at the display rate (one frame, and with it one preview, per frame).
const FULL_FRAMES: usize = 3_600;
/// A sample of the drag: the budget below is per Version, so it holds at any length.
const SAMPLED_FRAMES: usize = 600;

/// Resident set size in KiB, from `ps` (as `tests/live_memory.rs` reads it).
fn rss_kib() -> u64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps");
    String::from_utf8_lossy(&out.stdout).trim().parse().expect("a number")
}

fn input(node: u32, value: &str) -> Event {
    Event {
        kind: event::INPUT,
        value: value.into(),
        ..pointer(event::INPUT, node, [0.0, 0.0])
    }
}

#[test]
#[ignore = "prerelease"]
fn a_long_drag_on_a_package_literal_keeps_a_small_version_each() {
    // A Grip's drag on a package literal: one distinct value per frame, 60 s at display rate (a sample: ten seconds).
    let frames = Sweep::new().count(SAMPLED_FRAMES, FULL_FRAMES);
    let mut b = open();
    let h = handle(&b.show());
    let (opened, opened_bytes) = b.versions_held();
    let before = rss_kib();
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    for i in 0..frames {
        b.event(&pointer(event::POINTER_MOVE, h, [500.0 + 60.0 * i as f32, 500.0]));
        b.frame(1.0 / 60.0);
    }
    let (count, bytes) = b.versions_held();
    let held = count - opened;
    let grew = rss_kib().saturating_sub(before);
    let record = b.record();
    eprintln!(
        "package literal: {frames} frames kept {held} new Versions ({bytes} bytes of their files' \
         text; the run opened holding {opened} for {opened_bytes} bytes; the process grew {grew} KiB; \
         the record names {} versions and carries {} rebuild inputs)",
        record.versions.len(),
        record.inputs.len()
    );

    // A drag of the same length on an entry-file literal keeps no Versions at all.
    let mut e = LiveBench::open("camera.bench", CAMERA, &files(LENSBENCH))
        .expect("composes")
        .expect("holds a workbench");
    e.show();
    let (row, _) = e.slider_nodes("sensor").expect("the sensor slider");
    let (e_opened, _) = e.versions_held();
    let e_before = rss_kib();
    for i in 0..frames {
        e.event(&input(row, &format!("{}", 60.0 + i as f64 / 40.0)));
        e.frame(1.0 / 60.0);
    }
    let (e_count, e_bytes) = e.versions_held();
    eprintln!(
        "entry-file literal: {frames} frames kept {} new Versions ({e_bytes} bytes; the process grew \
         {} KiB)",
        e_count - e_opened,
        rss_kib().saturating_sub(e_before)
    );

    assert_eq!(e_count, e_opened, "an entry-file drag keeps no Versions");
    // Every Version is named by a rebuild in the log, so each is kept; what is bounded is what each costs: the
    // files that differ from the opened ones, a tenth of a full copy at most.
    let budget = held * opened_bytes / 10;
    assert!(
        bytes - opened_bytes <= budget,
        "a 60 s drag on a package literal holds {held} Versions with {} bytes of file text over the opened files, \
         more than the {budget}-byte budget",
        bytes - opened_bytes
    );
}
