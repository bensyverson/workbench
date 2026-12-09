//! IS9AOD part 2: what a 60 s package-literal drag holds that an entry-file drag does not. Each rebuild's input
//! carries the entry text, and the workbench and each part log their own copy; this drives the same drag over
//! entry texts padded by 0, 20 and 40 KB, so the growth that scales with the text is told from the rest. Run in release, ignored by the suite, one drag a
//! process: `MEM80_MODE=package MEM80_KIB=20 CARGO_BUILD_JOBS=4 cargo test --release -p wb-core --test it mem80_drag_growth -- --ignored --nocapture`.

use super::session_bench_package_grip::{handle, lens, pointer, workbench};
use super::session_bench_package_write::{CAMERA, LENSBENCH, files};
use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live_bench::LiveBench;

const FRAMES: usize = 3_600;

fn rss_kib() -> u64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .expect("ps");
    String::from_utf8_lossy(&out.stdout).trim().parse().expect("a number")
}

/// `MEM80_HOLD=<seconds>` keeps the process (and the run) alive after the drag so `heap <pid>` can read its live
/// allocations.
fn hold() {
    let secs: u64 = std::env::var("MEM80_HOLD")
        .ok()
        .and_then(|k| k.parse().ok())
        .unwrap_or(0);
    if secs > 0 {
        eprintln!("holding pid {}", std::process::id());
        std::thread::sleep(std::time::Duration::from_secs(secs));
    }
}

fn pad(kib: usize) -> String {
    let mut s = String::from("\n");
    for _ in 0..kib * 1024 / 64 {
        s.push_str("// padding padding padding padding padding padding padding pad\n");
    }
    s
}

fn package_drag(kib: usize) -> (u64, usize, usize) {
    let text = format!("{}{}", workbench(), pad(kib));
    let mut b = LiveBench::open("camera.bench", &text, &files(&lens()))
        .expect("composes")
        .expect("holds a workbench");
    let h = handle(&b.show());
    let before = rss_kib();
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    for i in 0..FRAMES {
        b.event(&pointer(event::POINTER_MOVE, h, [500.0 + 60.0 * i as f32, 500.0]));
        b.frame(1.0 / 60.0);
    }
    let r = b.record();
    let rebuilds = r.inputs.iter().filter(|i| i.kind == wb_run::InputKind::Rebuild).count();
    let grew = rss_kib().saturating_sub(before);
    hold();
    (grew, rebuilds, text.len())
}

fn entry_drag(kib: usize) -> (u64, usize) {
    let text = format!("{CAMERA}{}", pad(kib));
    let mut e = LiveBench::open("camera.bench", &text, &files(LENSBENCH))
        .expect("composes")
        .expect("holds a workbench");
    e.show();
    let (row, _) = e.slider_nodes("sensor").expect("the sensor slider");
    let before = rss_kib();
    for i in 0..FRAMES {
        e.event(&Event {
            kind: event::INPUT,
            value: format!("{}", 60.0 + i as f64 / 40.0),
            ..pointer(event::INPUT, row, [0.0, 0.0])
        });
        e.frame(1.0 / 60.0);
    }
    let rebuilds = e
        .record()
        .inputs
        .iter()
        .filter(|i| i.kind == wb_run::InputKind::Rebuild)
        .count();
    let grew = rss_kib().saturating_sub(before);
    hold();
    (grew, rebuilds)
}

/// One drag per process (a freed drag's memory would be reused by the next and hide its growth):
/// `MEM80_MODE=package|entry MEM80_KIB=<pad in KiB>`.
#[test]
#[ignore = "prerelease"]
fn mem80_drag_growth() {
    let kib: usize = std::env::var("MEM80_KIB")
        .ok()
        .and_then(|k| k.parse().ok())
        .unwrap_or(0);
    match std::env::var("MEM80_MODE").as_deref() {
        Ok("entry") => {
            let (grew, rebuilds) = entry_drag(kib);
            eprintln!("entry drag, {kib} KiB pad: grew {grew} KiB over {rebuilds} logged rebuilds");
        }
        _ => {
            let (grew, rebuilds, len) = package_drag(kib);
            eprintln!("package drag, entry text {len} bytes: grew {grew} KiB over {rebuilds} logged rebuilds");
        }
    }
}
