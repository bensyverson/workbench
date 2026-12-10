//! IS9AOD part 2, I7QMlM: what a 60 s drag holds. Every rebuild a drag logs names the whole entry text, and the
//! workbench's log, each part's log and the plans all carried a copy (about 5.8 per rebuild: 937 MiB of growth for a
//! package-literal drag and 606 MiB for an entry-literal one on a 40 KiB entry, release, M5 Pro); a text is now held once
//! and a changed one as a patch. The budget: a minute's drag on a 100 KiB entry file grows the process under 100 MiB,
//! for each kind of drag. Run in release, ignored by the suite (prerelease):
//! `CARGO_BUILD_JOBS=4 cargo test --release -p wb-core --test it mem80_drag_growth -- --ignored --nocapture`.
//!
//! One drag a process (a freed drag's memory would be reused by the next and hide its growth), so the budget runs each
//! drag in a child of this test binary; to read one drag by hand, set the mode:
//! `MEM80_MODE=package|entry MEM80_KIB=<pad in KiB>` on the same command.

use super::session_bench_package_grip::{handle, lens, pointer, workbench};
use super::session_bench_package_write::{CAMERA, LENSBENCH, files};
use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live_bench::LiveBench;
use wb_sweep::Sweep;

const FULL_FRAMES: usize = 3_600;
/// A quarter of a minute is a sample: the growth is linear in the frames, so the budget scales with them.
const SAMPLED_FRAMES: usize = 900;
/// The entry text's padding for the budget: a shipped workbench's entry file is 75 to 120 KB.
const PADDED_KIB: usize = 100;
/// What a minute's drag may grow the process by.
const BUDGET_KIB: u64 = 100 * 1024;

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

fn package_drag(kib: usize, frames: usize) -> (u64, usize, usize) {
    let text = format!("{}{}", workbench(), pad(kib));
    let mut b = LiveBench::open("camera.bench", &text, &files(&lens()))
        .expect("composes")
        .expect("holds a workbench");
    let h = handle(&b.show());
    let before = rss_kib();
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    for i in 0..frames {
        b.event(&pointer(event::POINTER_MOVE, h, [500.0 + 60.0 * i as f32, 500.0]));
        b.frame(1.0 / 60.0);
    }
    // measured before `record()`, which makes the page's save of every Version's files whole (a copy by design)
    let grew = rss_kib().saturating_sub(before);
    let r = b.record();
    let rebuilds = r.inputs.iter().filter(|i| i.kind == wb_run::InputKind::Rebuild).count();
    hold();
    (grew, rebuilds, text.len())
}

fn entry_drag(kib: usize, frames: usize) -> (u64, usize) {
    let text = format!("{CAMERA}{}", pad(kib));
    let mut e = LiveBench::open("camera.bench", &text, &files(LENSBENCH))
        .expect("composes")
        .expect("holds a workbench");
    e.show();
    let (row, _) = e.slider_nodes("sensor").expect("the sensor slider");
    let before = rss_kib();
    for i in 0..frames {
        e.event(&Event {
            kind: event::INPUT,
            value: format!("{}", 60.0 + i as f64 / 40.0),
            ..pointer(event::INPUT, row, [0.0, 0.0])
        });
        e.frame(1.0 / 60.0);
    }
    let grew = rss_kib().saturating_sub(before);
    let rebuilds = e
        .record()
        .inputs
        .iter()
        .filter(|i| i.kind == wb_run::InputKind::Rebuild)
        .count();
    hold();
    (grew, rebuilds)
}

/// The growth a child process measured for one drag (`MEM80_MODE`), and the rebuilds it logged, by reading its report.
fn child_growth(mode: &str, frames: usize) -> (u64, usize) {
    let out = std::process::Command::new(std::env::current_exe().expect("this binary"))
        .args([
            "mem80_drag_growth::mem80_drag_growth",
            "--exact",
            "--ignored",
            "--nocapture",
        ])
        .env("MEM80_MODE", mode)
        .env("MEM80_KIB", PADDED_KIB.to_string())
        .env("MEM80_FRAMES", frames.to_string())
        .output()
        .expect("runs the drag");
    let report = String::from_utf8_lossy(&out.stderr).into_owned();
    let words: Vec<&str> = report.split_whitespace().collect();
    let at = words
        .iter()
        .position(|w| *w == "grew")
        .unwrap_or_else(|| panic!("no report: {report}"));
    let grew = words[at + 1].parse().unwrap_or_else(|_| panic!("no figure: {report}"));
    let over = words
        .iter()
        .position(|w| *w == "over")
        .unwrap_or_else(|| panic!("no rebuild count: {report}"));
    let rebuilds = words[over + 1]
        .parse()
        .unwrap_or_else(|_| panic!("no rebuild count: {report}"));
    (grew, rebuilds)
}

/// One drag, as `MEM80_MODE` names it, over `MEM80_KIB` of padding; or, with no mode, the budget.
#[test]
#[ignore = "prerelease"]
fn mem80_drag_growth() {
    let kib: usize = std::env::var("MEM80_KIB")
        .ok()
        .and_then(|k| k.parse().ok())
        .unwrap_or(0);
    let env_frames: usize = std::env::var("MEM80_FRAMES")
        .ok()
        .and_then(|k| k.parse().ok())
        .unwrap_or(FULL_FRAMES);
    match std::env::var("MEM80_MODE").as_deref() {
        Ok("entry") => {
            let (grew, rebuilds) = entry_drag(kib, env_frames);
            eprintln!("entry drag, {kib} KiB pad: grew {grew} KiB over {rebuilds} logged rebuilds");
        }
        Ok("package") => {
            let (grew, rebuilds, len) = package_drag(kib, env_frames);
            eprintln!("package drag, entry text {len} bytes: grew {grew} KiB over {rebuilds} logged rebuilds");
        }
        _ => {
            // A sample is a quarter of the minute against a quarter of the budget; the two drags run side by side, each in
            // its own process.
            let frames = Sweep::new().count(SAMPLED_FRAMES, FULL_FRAMES);
            let budget = BUDGET_KIB * frames as u64 / FULL_FRAMES as u64;
            let grown: Vec<(&str, (u64, usize))> = std::thread::scope(|scope| {
                let each: Vec<_> = ["package", "entry"]
                    .map(|mode| scope.spawn(move || (mode, child_growth(mode, frames))))
                    .into();
                each.into_iter().map(|t| t.join().expect("a drag")).collect()
            });
            for (mode, (grew, rebuilds)) in grown {
                eprintln!("{mode} drag on a {PADDED_KIB} KiB pad: grew {grew} KiB over {rebuilds} logged rebuilds");
                // a drag that logs few rebuilds would meet the budget without holding what the budget is about
                assert!(rebuilds >= frames / 2, "the {mode} drag logged {rebuilds} rebuilds");
                assert!(
                    grew < budget,
                    "a {mode} drag of {frames} frames on a ~100 KB entry grew the process by {} MiB, over the {} MiB budget",
                    grew / 1024,
                    budget / 1024
                );
            }
        }
    }
}
