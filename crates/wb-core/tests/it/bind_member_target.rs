//! A range input bound to a member-typed target (leaf Qa4rM2): the render check refuses it with W009 (see
//! `render_check_bound.rs` in wb-ui's tests), and this is the host's half of the probe: what the live host does with
//! such an input's write, next to the same input over a number target.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use view { Node, Box, View, el, text, slider, bind, col }

record Level { value: f64 in 0...8 = 2.0 }
record State { v: f64 }
enum Shape { disc, ring }
pub builder Dev { n: f64 in -2...4 = 0.5, shape: Shape = .disc }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev, level: [Level max 4]) {
    for l in level { st.v = l.value }
  }
}
pub let dev = Dev().n(0.5)

pub ui Dev {
  control level = .number(step: 0.5, midi: .(cc: 74))
  /// Readout
  /// The last level played.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("level {st.v:.1} n {p.n:.2}")]) }
  /// Tune
  /// A range over n and a range over the member, in the order written.
  fn tune(st: State, p: Dev, v: View) -> Box {
    return col(.(pad: 4.0), [slider(.(on: bind(p.n))), slider(.(on: bind(p.shape)))])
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

/// The tune view's range inputs, in the order the view writes them: `n`'s first, the member's second.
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

/// The host's half of the leaf Qa4rM2 probe, kept green as a regression test: the render check now refuses a
/// number input bound to a member-typed target (W009 in wb-ui's `render_check_bound.rs`), and the host drops such
/// a write while the same input over a number target writes. The measure round-trip is what a page does before the
/// view's ranges exist; the tune view's two ranges follow the generated Controls form's one, in the order written.
#[test]
fn a_range_bound_to_a_member_target_is_dropped_while_a_number_one_writes() {
    let mut live = Live::open("dev.bench", SOURCE).expect("opens").expect("has views");
    let ids = tune_ranges(&mut live);
    let (number, member) = (ids[1], ids[2]);
    live.event(&ev(event::GESTURE, 0, ""));
    // the range over the number target: its write lands in the text in force
    let base = live.in_force();
    live.event(&ev(event::INPUT, number, "1.5"));
    for _ in 0..3 {
        live.frame(0.02);
    }
    assert_ne!(live.in_force(), base, "the number target did not take its write");
    // the range over the member target: the host has no literal for a member from a number, so it drops the write
    let preview = live.in_force();
    live.event(&ev(event::INPUT, member, "2.0"));
    live.event(&ev(event::CHANGE_VALUE, member, "2.0"));
    for _ in 0..3 {
        live.frame(0.02);
    }
    assert_eq!(live.in_force(), preview, "the member-typed target took a numeric write");
}
