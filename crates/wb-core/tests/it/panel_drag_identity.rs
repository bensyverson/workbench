//! A panel slider's drag on the live page keeps to the element it began on (leaf gO9SUj, the ruling of session 78):
//! a slider of its kind appearing above it mid-drag leaves the drag on it, and its release commits; a twin of it
//! (the same target) appearing mid-drag makes the dragged one impossible to tell apart, so the drag ends, its
//! preview is taken back, and its release commits nothing.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use view { Box, View, col, slider, bind }

record State { n: int }
pub builder Dev { a: f64 in 0...10 = 1.0, b: f64 in 0...10 = 1.0 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(n: 0) }
  fn step(st: inout State, p: Dev) {}
}
pub let dev = Dev().a(1.0).b(1.0)

pub ui Dev {
  /// Above
  /// Past 5 a slider of b appears above a's.
  fn above(st: State, p: Dev, v: View) -> Box {
    if p.a > 5.0 {
      return col(.(pad: 8.0), [slider(.(on: bind(p.b))), slider(.(on: bind(p.a)))])
    }
    return col(.(pad: 8.0), [slider(.(on: bind(p.a)))])
  }
  /// Twin
  /// Past 5 a second slider of a appears above it.
  fn twin(st: State, p: Dev, v: View) -> Box {
    if p.a > 5.0 {
      return col(.(pad: 8.0), [slider(.(on: bind(p.a))), slider(.(on: bind(p.a)))])
    }
    return col(.(pad: 8.0), [slider(.(on: bind(p.a)))])
  }
}
"#;

fn open() -> Live {
    Live::open("dev.bench", SOURCE).expect("opens").expect("has views")
}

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

/// The panel `name` shown, sized and measured: the node of its one range input.
fn shown(live: &mut Live, name: &str) -> u32 {
    let i = live.views().iter().position(|v| v.name == name).expect(name);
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
    crate::live::of_view(&out, i)
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .expect("a range input")
}

fn removed(patches: &[Patch], node: u32) -> bool {
    patches.iter().any(|p| matches!(p, Patch::Remove { id } if *id == node))
}

#[test]
fn a_panel_sliders_drag_goes_on_when_a_slider_of_its_kind_appears_above_it() {
    let mut live = open();
    let range = shown(&mut live, "above");
    let r = live.event(&ev(range, event::INPUT, "7"));
    assert!(
        live.in_force().contains(".a(7"),
        "the preview is in force: {}",
        live.in_force()
    );
    assert!(!removed(&r.patches, range), "the dragged slider's element is kept");
    let r = live.event(&ev(range, event::CHANGE_VALUE, "7"));
    assert!(r.commit.is_some(), "the release commits");
}

#[test]
fn a_panel_sliders_drag_ends_and_its_preview_is_taken_back_when_a_twin_appears() {
    let mut live = open();
    let range = shown(&mut live, "twin");
    let before = live.in_force();
    live.event(&ev(range, event::INPUT, "7"));
    assert_eq!(live.in_force(), before, "the preview is taken back");
    let r = live.event(&ev(range, event::INPUT, "8"));
    assert_eq!(live.in_force(), before, "an input of the lost drag plays nothing");
    assert!(r.commit.is_none());
    let r = live.event(&ev(range, event::CHANGE_VALUE, "8"));
    assert!(r.commit.is_none(), "the lost drag's release commits nothing");
    assert_eq!(live.in_force(), before);
}
