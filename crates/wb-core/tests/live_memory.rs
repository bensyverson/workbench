//! A long Grip drag keeps a bounded number of checked texts (issue AwBTjS, from rev59c): each preview frame checks and
//! builds a new text, and what no holder needs any more is freed. In its own binary because it reads the process's
//! resident size, which the parallel tests of the `it` binary would move.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const LENS: &str = include_str!("../../../examples/lens-bench-live/lens.bench");

fn handles(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN => Some(*id),
            _ => None,
        })
        .collect()
}

fn pointer(kind: u32, node: u32, x: f32) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x,
        y: 500.0,
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![],
    }
}

/// Resident set size in KiB, from `ps`.
fn rss_kib() -> u64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps");
    String::from_utf8_lossy(&out.stdout).trim().parse().expect("a number")
}

/// Each frame of the drag previews a new text. Before the fix every frame kept about 2.6 MB (three checked texts: the
/// run's, the cache's, and the base checked again) until the `Live` dropped: 200 frames grew the process by ~530 MB, so a
/// leak of even one checked text a frame (~0.9 MB) would pass the bound below thirtyfold. What still grows with the frames
/// is the run's record: its log holds each preview's whole text (~15 KB here) and each rebuild's build event its
/// declaration diff (~20 KB), about 11 MB over these 300 frames.
#[test]
fn a_long_drag_does_not_keep_what_every_frame_checked() {
    let mut live = Live::open("lens.bench", LENS).expect("opens").expect("has views");
    let hs = handles(&live.show(0));
    live.event(&pointer(event::POINTER_DOWN, hs[0], 100.0));
    for i in 0..20 {
        live.event(&pointer(event::POINTER_MOVE, hs[0], 100.0 + i as f32));
        live.tick();
    }
    let before = rss_kib();
    let mut last = live.in_force();
    let mut previews = 0;
    for i in 20..320 {
        live.event(&pointer(event::POINTER_MOVE, hs[0], 100.0 + i as f32 * 3.0));
        live.tick();
        let now = live.in_force();
        if now != last {
            previews += 1;
            last = now;
        }
    }
    let grew = rss_kib().saturating_sub(before);
    eprintln!("300 frames ({previews} new previews) grew the process by {grew} KiB");
    assert!(previews > 200, "the drag previewed a new text most frames: {previews}");
    assert!(grew < 24_000, "300 frames kept {grew} KiB");
}
