//! A frame's fit follows its declaration (`[land.units]`): `frame <F>: <dims> in <unit>` fits its view's box uniformly (one
//! scale, centered, spare space empty), a frame with no unit stretches. A floor plan in millimeters is the uniform case,
//! a plot of time against volts the stretched one (leaf 7vHb3g).

use super::headless_page::program;
use wb_core::headless::{Page, batch_text};

const FIXTURE: &str = "bench 1
use view { Node, View, Extent, el, send }
use units { mm }

frame Floor: 2 in mm
frame Scope: 2

record Tap { n: int in 0...9 = 0 }
record State { out count: int }
pub builder Plan { gain: int in 1...5 = 1 }
pub language Plan {
  fn init(p: Plan) -> State { return State(count: 0) }
  fn step(st: inout State, p: Plan, tap: [Tap max 8]) {
    for t in tap { st.count += 1 }
  }
  fn text(st: State, p: Plan) -> String { return \"n {st.count}\" }
}
pub let plan = Plan()

pub ui Plan {
  control tap = .record
  frame Floor(st: State, p: Plan) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(100.0, 100.0)) }
  frame Scope(st: State, p: Plan) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(100.0, 100.0)) }
  /// Floor
  fn floor(st: State, p: Plan, w: View) -> Node @ Floor {
    return el(.svg, .(), [
      el(.rect, .(x: 0.0, y: 0.0, width: 100.0, height: 100.0), []),
      el(.circle, .(at: vec2(10.0, 50.0), r: 6.0, on: send(tap, Tap(n: 1))), []),
    ])
  }
  /// Scope
  fn scope(st: State, p: Plan, w: View) -> Node @ Scope {
    return el(.svg, .(), [el(.rect, .(x: 0.0, y: 0.0, width: 100.0, height: 100.0), [])])
  }
}
";

fn page() -> Page {
    Page::open(program(FIXTURE))
}

fn run(page: &mut Page, script: &str) -> (bool, String) {
    let b = page.run_script(script);
    (b.failed(), batch_text(&b))
}

#[test]
fn a_frame_in_a_unit_is_drawn_at_one_scale_and_centered() {
    let (failed, text) = run(&mut page(), "print pane=floor\n");
    assert!(!failed, "{text}");
    assert!(text.contains("wb-fit=\"uniform\""), "{text}");
    assert!(text.contains("preserveAspectRatio=\"xMidYMid meet\""), "{text}");
}

#[test]
fn a_frame_with_no_unit_is_stretched_per_axis() {
    let (failed, text) = run(&mut page(), "print pane=scope\n");
    assert!(!failed, "{text}");
    assert!(!text.contains("wb-fit"), "{text}");
    assert!(text.contains("preserveAspectRatio=\"none\""), "{text}");
}
