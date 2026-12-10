//! A top-level param is a slider on a single Program's page, as on a workbench's (`[param.slider]`, leaf 9qVy8A): a
//! generated `params` view beside the others, one row for each `let <name> = param(...)`, whose drag writes the literal
//! into the text and whose release is the one edit. A fixture of its own: a counter-less Program with two params (one
//! a log slider with a unit and a doc), and one with none.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use view { Node, View, el, text }

record State { v: f64 }
pub builder Dev { n: f64 in -2...4 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev) { st.v = gain.value }
}

/// Gain
/// How loud.
let gain = param(0.5, in: 0.0...2.0, unit: "x")
let cutoff = param(1000.0, in: 20.0...20000.0, curve: .log)
pub let dev = Dev().n(0.5)

pub ui Dev {
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("gain {gain.value:.2} cutoff {cutoff.value:.0}")]) }
}
"#;

fn ev(node: u32, kind: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: vec![],
    }
}

fn open(text: &str) -> Live {
    Live::open("dev.bench", text).expect("opens").expect("has views")
}

fn params_view(live: &Live) -> usize {
    live.views().iter().position(|v| v.params).expect("a params view")
}

/// The ids of the elements made with `attr` set to `value`, in order.
fn nodes_with(patches: &[Patch], attr: &str, value: &str) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value: v } if name == attr && v == value => Some(*id),
            _ => None,
        })
        .collect()
}

fn count(l: &Live) -> String {
    format!("{:?}", l.status())
}

#[test]
fn a_drag_of_a_param_whose_literal_cannot_be_written_counts_one_input_at_its_release() {
    let src = SOURCE.replace("param(0.5, in", "param(0.25 + 0.25, in");
    let mut live = open(&src);
    let drawn = live.show(params_view(&live));
    let gain = nodes_with(&drawn, "data-slider", "gain")[0];
    for v in ["0.6", "0.9", "1.2", "1.5"] {
        live.event(&ev(gain, event::INPUT, v));
        live.tick();
    }
    assert!(
        count(&live).contains("count: 0"),
        "moves are previews: {}",
        count(&live)
    );
    live.event(&ev(gain, event::CHANGE_VALUE, "1.5"));
    assert!(count(&live).contains("count: 1"), "the release: {}", count(&live));
}

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

fn pointer(kind: u32, node: u32, at: [f32; 2]) -> Event {
    let mut e = ev(node, kind, "");
    e.x = at[0];
    e.y = at[1];
    e.box_w = 1000.0;
    e.box_h = 1000.0;
    e
}

#[test]
fn the_relay_log_of_a_grip_drag_agrees_with_the_record_on_each_entrys_phase() {
    use wb_abi::RunJob;
    use wb_abi::schema::job_kind;
    use wb_core::session_run::SessionRun;
    let mut s = SessionRun::new();
    let job = RunJob {
        job: 1,
        name: "lens.bench".into(),
        text: LENS.into(),
        step: 1,
        kind: job_kind::TEXT,
        ..RunJob::default()
    };
    s.take(&job, None);
    let shown = s.live_mut().expect("live").show(0);
    let h = shown
        .iter()
        .find_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN => Some(*id),
            _ => None,
        })
        .expect("a handle");
    let mut all: Vec<wb_abi::LogEntry> = Vec::new();
    let mut tail = |s: &mut SessionRun| {
        if let Some(t) = s.take_log_tail() {
            all.truncate(t.cut_to as usize);
            all.extend(t.entries);
        }
    };
    tail(&mut s);
    s.live_mut()
        .unwrap()
        .event(&pointer(event::POINTER_DOWN, h, [400.0, 500.0]));
    s.live_mut()
        .unwrap()
        .event(&pointer(event::POINTER_MOVE, h, [500.0, 500.0]));
    s.live_mut().unwrap().tick();
    tail(&mut s);
    s.live_mut()
        .unwrap()
        .event(&pointer(event::POINTER_UP, h, [500.0, 500.0]));
    tail(&mut s);
    let record: Vec<bool> = s
        .live()
        .unwrap()
        .log_from(0)
        .iter()
        .map(|i| i.phase == wb_run::Phase::Preview)
        .collect();
    let relay: Vec<bool> = all.iter().skip(1).map(|e| e.value.contains("preview")).collect();
    assert_eq!(relay, record, "the editor core's copy and the run's say the same");
    assert!(
        count(s.live().unwrap()).contains("count: 1"),
        "{}",
        count(s.live().unwrap())
    );
}

#[test]
fn a_typed_edit_of_a_package_file_under_an_unchanged_entry_text_is_one_input() {
    use super::lens_bench_fixture::{WORKBENCH, run_files};
    use wb_core::live_bench::LiveBench;
    let files = run_files();
    let edited: Vec<wb_abi::RunFile> = files
        .iter()
        .map(|f| {
            let mut f = f.clone();
            if f.path == "lensbench/section.bench" {
                f.bytes = f
                    .text()
                    .expect("a module")
                    .replace("mm diagonal", "millimeters diagonal")
                    .into_bytes();
            }
            f
        })
        .collect();
    let mut b = LiveBench::open("lens-bench.bench", WORKBENCH, &files)
        .expect("opens")
        .expect("a bench");
    b.retext_files(WORKBENCH, &edited).expect("taken");
    assert!(format!("{:?}", b.status()).contains("count: 1"), "{:?}", b.status());
}
