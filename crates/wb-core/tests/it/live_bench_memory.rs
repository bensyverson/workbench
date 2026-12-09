//! C8KSPq (rev68b, suspected): a 60 s drag on a package literal at display rate keeps a Version of the package
//! files per distinct value, content-hashed and never freed. This probe drives both drags — one on the camera
//! workbench's lens package file (the Grip's handle on `surface[0].radius`) and one of the same length on an
//! entry-file literal (the `sensor` slider's `param(...)` literal) — and reports how many Versions the run holds
//! and their total bytes at the end. Run in release, ignored by the suite (it drives 3,600 frames twice):
//! `CARGO_BUILD_JOBS=5 cargo test --release -p wb-core --test it red_probe_versions -- --ignored --nocapture`.

use super::session_bench_package_grip::{handle, open, pointer};
use super::session_bench_package_write::{CAMERA, LENSBENCH, files};
use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live_bench::LiveBench;

/// 60 s at the display rate (one frame, and with it one preview, per frame).
const FRAMES: usize = 3_600;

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
#[ignore = "red probe for C8KSPq: a 60 s drag on a package literal keeps a Version per distinct value, unbounded"]
fn red_probe_versions_bounded_under_a_sixty_second_drag() {
    // A Grip's drag on a package literal: one distinct value per frame, 60 s at display rate.
    let mut b = open();
    let h = handle(&b.show());
    let (opened, opened_bytes) = b.versions_held();
    let before = rss_kib();
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    for i in 0..FRAMES {
        b.event(&pointer(event::POINTER_MOVE, h, [500.0 + 60.0 * i as f32, 500.0]));
        b.frame(1.0 / 60.0);
    }
    let (count, bytes) = b.versions_held();
    let held = count - opened;
    let grew = rss_kib().saturating_sub(before);
    let record = b.record();
    eprintln!(
        "package literal: {FRAMES} frames kept {held} new Versions ({bytes} bytes of their files' \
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
    for i in 0..FRAMES {
        e.event(&input(row, &format!("{}", 60.0 + i as f64 / 40.0)));
        e.frame(1.0 / 60.0);
    }
    let (e_count, e_bytes) = e.versions_held();
    eprintln!(
        "entry-file literal: {FRAMES} frames kept {} new Versions ({e_bytes} bytes; the process grew \
         {} KiB)",
        e_count - e_opened,
        rss_kib().saturating_sub(e_before)
    );

    assert_eq!(e_count, e_opened, "an entry-file drag keeps no Versions");
    assert!(
        held <= 8,
        "a 60 s drag on a package literal holds {held} Versions ({bytes} bytes), unbounded"
    );
}
