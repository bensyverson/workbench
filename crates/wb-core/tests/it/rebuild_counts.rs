//! What an open, a gesture's preview, its release and an edit check, build and evaluate on Lens Bench's page (leaf
//! `joJ8zm`): each counted on this thread (`bench_check::checks_on_this_thread`, `bench_eval::builds_on_this_thread`,
//! `wb_run::init_evaluations`), so the page does each once where once is enough.

use super::lens_bench_fixture::{WORKBENCH, run_files};
use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live_bench::LiveBench;

/// Checks, builds and `init` evaluations, as counted so far on this thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Counts {
    checks: usize,
    builds: usize,
    inits: u64,
}

fn now() -> Counts {
    Counts {
        checks: bench_check::checks_on_this_thread(),
        builds: bench_eval::builds_on_this_thread(),
        inits: wb_run::init_evaluations(),
    }
}

/// What `f` checked, built and evaluated.
fn counted<T>(f: impl FnOnce() -> T) -> (T, Counts) {
    let before = now();
    let out = f();
    let after = now();
    (
        out,
        Counts {
            checks: after.checks - before.checks,
            builds: after.builds - before.builds,
            inits: after.inits - before.inits,
        },
    )
}

fn input(kind: u32, node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 5.0,
        y: 5.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: vec![],
    }
}

fn pointer(kind: u32, node: u32, at: [f32; 2]) -> Event {
    Event {
        x: at[0],
        y: at[1],
        box_w: 1000.0,
        box_h: 1000.0,
        ..input(kind, node, "")
    }
}

/// The nodes made with `type` set to `range`: the sliders, in the form's order.
fn ranges(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .collect()
}

/// The cross-section's handles: the dots that listen for a press.
fn handles(patches: &[Patch]) -> Vec<u32> {
    let dots: Vec<u32> = patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag, .. } | Patch::CreateBefore { id, tag, .. } if tag == "circle" => Some(*id),
            _ => None,
        })
        .collect();
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN && dots.contains(id) => Some(*id),
            _ => None,
        })
        .collect()
}

fn open() -> (LiveBench, Counts) {
    let files = run_files();
    counted(|| {
        LiveBench::open("lens-bench.bench", WORKBENCH, &files)
            .expect("composes")
            .expect("holds a workbench")
    })
}

/// Prints each operation's counts: `cargo test -p wb-core --test it rebuild_counts_print -- --ignored --nocapture`.
#[test]
#[ignore = "measurement: run with --ignored --nocapture"]
fn rebuild_counts_print() {
    let (mut b, opened) = open();
    eprintln!("open: {opened:?}");
    let shown = b.show();
    let sliders = ranges(&shown);
    let hs = handles(&shown);
    // the f-number slider: a param literal of the entry
    let (_, frame) = counted(|| b.event(&input(event::INPUT, sliders[0], "4")));
    eprintln!("slider fnumber preview frame: {frame:?}");
    let (_, frame) = counted(|| b.event(&input(event::INPUT, sliders[0], "5")));
    eprintln!("slider fnumber preview frame 2: {frame:?}");
    let (_, release) = counted(|| b.event(&input(event::CHANGE_VALUE, sliders[0], "5")));
    eprintln!("slider fnumber release: {release:?}");
    // a radius handle: a literal of the design's chain
    let h = hs[0];
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    let (_, frame) = counted(|| {
        b.event(&pointer(event::POINTER_MOVE, h, [520.0, 500.0]));
        b.frame(0.016)
    });
    eprintln!("grip preview frame: {frame:?}");
    let (_, frame) = counted(|| {
        b.event(&pointer(event::POINTER_MOVE, h, [540.0, 500.0]));
        b.frame(0.016)
    });
    eprintln!("grip preview frame 2: {frame:?}");
    let (_, release) = counted(|| b.event(&pointer(event::POINTER_UP, h, [540.0, 500.0])));
    eprintln!("grip release: {release:?}");
    let text = b.in_force().replace(".eye(0.5)", ".eye(0.6)");
    let (_, retext) = counted(|| b.retext(&text).expect("takes the edit"));
    eprintln!("retext (stage literal): {retext:?}");
    let text = b.in_force().replace("radius: 321.0", "radius: 322.0");
    let (_, retext) = counted(|| b.retext(&text).expect("takes the edit"));
    eprintln!("retext (design literal): {retext:?}");
}

/// A grip's drag of `REBUILD_COUNTS_FRAMES` frames (default 40), for `sample <pid>` to read; prints its pid and the ms a frame.
#[test]
#[ignore = "measurement: run with --ignored --nocapture"]
fn rebuild_counts_drag_loop() {
    let frames: usize = std::env::var("REBUILD_COUNTS_FRAMES")
        .ok()
        .and_then(|f| f.parse().ok())
        .unwrap_or(40);
    let (mut b, _) = open();
    let hs = handles(&b.show());
    let h = hs[0];
    eprintln!("pid {}", std::process::id());
    std::thread::sleep(std::time::Duration::from_secs(2));
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    let t = std::time::Instant::now();
    for i in 0..frames {
        let x = 500.0 + (i % 20) as f32;
        b.event(&pointer(event::POINTER_MOVE, h, [x, 500.0]));
        b.frame(0.016);
    }
    eprintln!("{:.1} ms a frame", t.elapsed().as_secs_f64() * 1e3 / frames as f64);
}

/// An open checks the workbench file once to compose it and once for all its parts (they share the check, and the
/// views' cache takes theirs), and evaluates each part's `init` once.
#[test]
fn opening_lens_bench_checks_the_text_once_to_compose_and_once_for_its_parts() {
    let (b, opened) = open();
    drop(b);
    assert_eq!(opened.checks, 2, "{opened:?}");
    assert_eq!(opened.inits, 2, "{opened:?}");
}

/// An edit taken in place (`LiveBench::retext`) is composed, which evaluates the parts' `init` for their frames'
/// extents; the parts' rebuilds take those states instead of evaluating `init` again.
#[test]
fn a_retext_of_lens_bench_evaluates_each_part_s_init_once() {
    let (mut b, _) = open();
    let text = b.in_force().replace("radius: 321.0", "radius: 322.0");
    let (_, retext) = counted(|| b.retext(&text).expect("takes the edit"));
    assert_eq!(b.in_force(), text);
    assert_eq!(retext.inits, 2, "{retext:?}");
    assert_eq!(retext.checks, 2, "{retext:?}");
    // a refused edit still evaluates what refuses it: a design with no stop is refused by the design's own check
    let broken = b.in_force().replace(", stop: true", "");
    assert!(b.retext(&broken).is_err(), "a lens with no stop is refused");
    assert_eq!(b.in_force(), text, "and nothing moved");
}

/// A Grip's preview of a design literal builds the design alone (Ben's ruling, 2026-12-09): the stage's chain reads
/// nothing the drag writes, so it keeps its build and state, and only the design and the views' cache build.
#[test]
fn a_grip_preview_of_the_design_builds_the_design_alone() {
    let (mut b, _) = open();
    let h = handles(&b.show())[0];
    b.event(&pointer(event::POINTER_DOWN, h, [500.0, 500.0]));
    let (_, frame) = counted(|| {
        b.event(&pointer(event::POINTER_MOVE, h, [520.0, 500.0]));
        b.frame(0.016)
    });
    assert_eq!((frame.builds, frame.inits), (2, 1), "{frame:?}");
}
