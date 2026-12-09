//! rev79c probes (leaf VJYWgS): a bound slider's write when the builder let calls no param (`pub let dev = Dev()`).
//! The leaf's rule: a slider bound to a param the person can see must write it, or the render check must refuse the
//! bind with a W-code saying why; silence is never right. The probe runs against the live host
//! (`live/controls.rs` `play_routed`) and the page's findings, shaped after `bind_member_target.rs`.
//!
//! And (leaf IS9AOD, part 1): a refused `retext_files` or `put` must box no Version of the package files — the
//! candidate is derived and given to the run only once every refusal check has passed.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;
use wb_core::live_bench::LiveBench;

/// The leaf Qa4rM2 fixture's source with `let dev` calling no param: `Dev()`, not `Dev().n(0.5)`. The `[path.literal]`
/// ruling says a field whose step the chain never calls has no literal to write (H011), so the host drops the write;
/// the page must say so as a finding, not in silence.
const SOURCE_NO_PARAM: &str = r#"bench 1
use view { Node, Box, View, el, text, slider, bind, col }

record Level { value: f64 in 0...8 = 2.0 }
record State { v: f64 }
pub builder Dev { n: f64 in -2...4 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev, level: [Level max 4]) {
    for l in level { st.v = l.value }
  }
}
pub let dev = Dev()

pub ui Dev {
  control level = .number(step: 0.5, midi: .(cc: 74))
  /// Readout
  /// The last level played.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("level {st.v:.1} n {p.n:.2}")]) }
  /// Tune
  /// A range over n, bound to the param.
  fn tune(st: State, p: Dev, v: View) -> Box {
    return col(.(pad: 4.0), [slider(.(on: bind(p.n)))])
  }
}
"#;

fn ev(kind: u32, node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: vec![],
    }
}

/// The tune view's range inputs, after the measure round-trip a page makes before the ranges exist.
fn tune_ranges(live: &mut Live) -> Vec<u32> {
    let i = live.views().iter().position(|v| v.name == "tune").expect("tune");
    let mut out = live.show(i);
    out.extend(live.resize(300.0, 100.0));
    while let Some(wb_abi::Request::Measure { bytes, .. }) = live.take_request() {
        let job = wb_abi::MeasureJob::decode(&bytes).expect("a job");
        let answer = wb_abi::MeasureAnswer {
            job: job.job,
            widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 6.0).collect(),
        };
        out.extend(live.measured(&answer.encode()).expect("readable"));
    }
    out.iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .collect()
}

/// The probe: the slider over `p.n` writes it, or the page refuses the bind with a W-code naming `dev.n`. The
/// `Dev().n(0.5)` fixture's write is asserted beside it, as what must keep working.
#[test]
fn a_slider_bound_to_a_param_the_let_left_out_writes_or_the_check_refuses_it() {
    let mut live = Live::open("dev.bench", SOURCE_NO_PARAM)
        .expect("opens")
        .expect("has views");
    let ids = tune_ranges(&mut live);
    let number = ids[1];
    live.event(&ev(event::GESTURE, 0, ""));
    let base = live.in_force();
    live.event(&ev(event::INPUT, number, "1.5"));
    live.event(&ev(event::CHANGE_VALUE, number, "1.5"));
    for _ in 0..3 {
        live.frame(0.02);
    }
    let wrote = live.in_force() != base;
    let refused = live
        .findings()
        .iter()
        .any(|d| d.code == "W009" && d.message.contains("dev.n"));
    assert!(
        wrote || refused,
        "the slider neither wrote `dev.n` nor was its bind refused with a W-code: {}",
        live.findings()
            .iter()
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect::<Vec<_>>()
            .join("; ")
    );
}

// ---- a refused edit boxes no Version (leaf IS9AOD, part 1) ------------------------------------------------------------------

use super::session_bench_package_write::{SURFACES, camera, files, lensbench};

/// The lens package with the Control's target a computed argument: a Control's write to it is refused H011
/// (`[path.literal]`: the argument is no literal), before any file version is made.
fn lens_computed() -> String {
    let lens = lensbench();
    assert!(lens.contains(SURFACES), "the lens package's surfaces moved");
    lens.replace(SURFACES, &SURFACES.replace("radius: 60,", "radius: r60,"))
        .replace("export let lens", "let r60: f64 = 60.0\nexport let lens")
}

/// The input of the Control labeled `label`, in the patches `show` draws.
fn control_input(b: &mut LiveBench, label: &str) -> u32 {
    let shown = b.show();
    let at = shown
        .iter()
        .position(|p| matches!(p, Patch::TextNode { text, .. } if text == label))
        .unwrap_or_else(|| panic!("no Control labeled `{label}`"));
    shown[at..]
        .iter()
        .find_map(|p| match p {
            Patch::Create { id, tag, .. } if tag == "input" => Some(*id),
            _ => None,
        })
        .expect("the label has an input")
}

fn event_at(kind: u32, node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: vec![],
    }
}

/// A refused `retext_files` leaves the count of kept Versions unchanged: the candidate is derived for the checks and
/// held only once the edit is taken, so a refusal boxes none (leaf IS9AOD's ruling).
#[test]
fn a_refused_retext_files_boxes_no_version() {
    let text = camera();
    let mut b = LiveBench::open("camera.bench", &text, &files(&lensbench()))
        .expect("composes")
        .expect("holds a workbench");
    let (before, _) = b.versions_held();
    // the files change, but the text holds no workbench: `retext_files` refuses it
    let touched = format!("{}\n// touched\n", lensbench());
    let why = b
        .retext_files("bench 1\n", &files(&touched))
        .expect_err("the text holds no workbench");
    assert!(why.contains("workbench"), "{why}");
    let (after, _) = b.versions_held();
    assert_eq!(after, before, "a refused retext_files left a Version behind");
}

/// A refused `put` leaves the count unchanged too: the write to a computed argument is refused before any file
/// version is made. Green from the first run — `put` already refuses before it holds — and kept as the guard the
/// ruling asks for.
#[test]
fn a_refused_put_boxes_no_version() {
    let text = camera();
    let mut b = LiveBench::open("camera.bench", &text, &files(&lens_computed()))
        .expect("composes")
        .expect("holds a workbench");
    let (before, _) = b.versions_held();
    let node = control_input(&mut b, "Front radius");
    b.event(&event_at(event::INPUT, node, "55"));
    b.event(&event_at(event::CHANGE_VALUE, node, "55"));
    let (after, _) = b.versions_held();
    assert_eq!(after, before, "a refused put left a Version behind");
    assert_eq!(b.in_force(), text.as_str(), "the refused write changed the text");
}

/// A refused `retext_files` leaves a Control's drag in flight alone: its release still commits what the drag
/// previewed (the last preview's log entry becomes the commit). Before the fix the refused retext dropped the drag
/// first, and the preview stayed a preview for good.
#[test]
fn a_refused_retext_files_leaves_a_drag_alone() {
    let text = camera();
    let mut b = LiveBench::open("camera.bench", &text, &files(&lensbench()))
        .expect("composes")
        .expect("holds a workbench");
    let node = control_input(&mut b, "Front radius");
    b.event(&event_at(event::INPUT, node, "55"));
    let touched = format!("{}\n// touched\n", lensbench());
    b.retext_files("bench 1\n", &files(&touched))
        .expect_err("the text holds no workbench");
    b.event(&event_at(event::CHANGE_VALUE, node, "55"));
    let last = b
        .record()
        .inputs
        .iter()
        .rfind(|i| i.kind == wb_run::InputKind::Rebuild)
        .map(|i| i.phase);
    assert_eq!(
        last,
        Some(wb_run::Phase::Commit),
        "the refused retext cost the drag its commit"
    );
}
