//! A param wire (`[wb.param-wire]`, one part's value output feeding another's param) plays into the parts' runs as a
//! param input, as a played slider does; the workbench page draws the part's view from the `live_host` Cache, which
//! must read the run's set params too, so the view shows the wired value and not the build's.

use wb_abi::{Patch, RunFile};
use wb_core::live_bench::LiveBench;

const PUMP: &str = r#"bench 1
export builder Pump {}

record State {
  out level: f64,
}

pub language Pump {
  fn clock(p: Pump) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Pump) -> State { return State(level: 0.0) }
  fn step(st: inout State, p: Pump) { st.level += 0.5 }
}
"#;

const DIAL: &str = r#"bench 1
use view { Node, View, el, text }

export builder Dial {
  amount: Param<f64>,
}

record State {
  out reading: f64,
  ticks: int = 0,
}

pub language Dial {
  fn clock(p: Dial) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Dial) -> State { return State(reading: p.amount.value, ticks: 0) }
  fn step(st: inout State, p: Dial) {
    st.ticks += 1
    st.reading = p.amount.value
  }
}

pub ui Dial {
  /// Face
  fn face(st: State, p: Dial, v: View) -> Node { return el(.div, .(), [text("gain {p.amount.value:.2}")]) }
}
"#;

const PAGE: &str = r#"bench 1
use workbench { Workbench }
use pump { Pump }
use dial { Dial }

let slider = param(0.0, in: 0.0...10.0)
let p = Pump()
let k = Dial().amount(slider)
pub let w = Workbench()
  .part(p)
  .part(k)
  .wire(from: p.out.level, to: slider)
  .show(.row(items: [(1, k.view.face), (1, .state)]))
"#;

fn file(path: &str, text: &str) -> RunFile {
    RunFile {
        pkg: 0,
        path: path.into(),
        bytes: text.into(),
    }
}

fn texts(patches: &[Patch]) -> Vec<&str> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// One frame in, the pump's level (0.5) reaches the slider through the wire and the part's run takes it; the part's
/// view, drawn from the Cache, must show it too, not the `param(0.0, …)` the build made.
#[test]
fn a_wired_param_reaches_the_part_s_view() {
    let files = vec![file("pump/pump.bench", PUMP), file("dial/dial.bench", DIAL)];
    let mut lb = LiveBench::open("wire-page.bench", PAGE, &files)
        .expect("composes")
        .expect("holds a workbench");
    lb.show();
    // the pump's level (0.5, 1.0, …) reaches the slider a tick at a time; a stale view patches nothing, so the
    // frames' texts gather and the wired value must appear in one of them
    let mut all = String::new();
    for _ in 0..3 {
        let patches = lb.frame(0.2);
        all.push_str(&texts(&patches).join("\n"));
    }
    assert!(all.contains("gain 0.50"), "the view shows the wired value: {all:?}");
}
