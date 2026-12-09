//! A handle lands under the pointer in a letterboxed view (`[land.units]`, leaf 7vHb3g): the press is made at the pixel
//! the page draws the handle at, which a uniform frame fits inside the box (centered, one scale), and the point the press
//! reports is the handle's own. A stretched frame draws the same handle elsewhere.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

/// A square frame of 100 by 100, a handle at 10, 50 that sends the point it was pressed at, and a readout of that point.
fn source(decl: &str) -> String {
    format!(
        r#"bench 1
use view {{ Node, View, Extent, el, text, send }}
use units {{ mm }}

{decl}

record Tap {{ to: point2 @ Plan = vec2(-1.0, -1.0) }}
record State {{ out x: f64 }}
pub builder Probe {{ gain: int in 1...5 = 1 }}
pub language Probe {{
  fn init(p: Probe) -> State {{ return State(x: -1.0) }}
  fn step(st: inout State, p: Probe, tap: [Tap max 8]) {{
    for t in tap {{ st.x = t.to.x }}
  }}
}}
pub let probe = Probe()

pub ui Probe {{
  control tap = .record
  frame Plan(st: State, p: Probe) -> Extent {{ return Extent(min: vec2(0.0, 0.0), max: vec2(100.0, 100.0)) }}
  /// Plan
  fn plan(st: State, p: Probe, w: View) -> Node @ Plan {{
    return el(.svg, .(), [
      el(.circle, .(at: vec2(10.0, 50.0), r: 6.0, on: send(tap, Tap())), []),
      el(.text, .(at: vec2(50.0, 90.0)), [text("x {{st.x:.0}}")]),
    ])
  }}
}}
"#
    )
}

fn pointer(kind: u32, node: u32, at: [f32; 2]) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: at[0],
        y: at[1],
        box_w: 600.0,
        box_h: 300.0,
        value: String::new(),
        under: vec![],
    }
}

/// The x the press at pixel `at` reports, read back from the view's readout; `-1` when nothing heard it.
fn pressed_x(decl: &str, at: [f32; 2]) -> String {
    let mut live = Live::open("probe.bench", &source(decl))
        .expect("opens")
        .expect("has views");
    let shown = live.show(0);
    let handle = shown
        .iter()
        .find_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::ACTIVATE => Some(*id),
            _ => None,
        })
        .expect("the handle listens");
    live.event(&pointer(event::ACTIVATE, handle, at));
    let after = format!("{:?}", live.show(0));
    after
        .split("\"x ")
        .nth(1)
        .and_then(|t| t.split('"').next())
        .unwrap_or("none")
        .to_owned()
}

#[test]
fn a_press_at_the_pixel_a_letterboxed_handle_is_drawn_at_reports_the_handles_point() {
    // a 100 by 100 drawing in a 600 by 300 box: 300 px square, starting at x 150, so the point 10, 50 is at 180, 150
    assert_eq!(pressed_x("frame Plan: 2 in mm", [180.0, 150.0]), "10");
}

#[test]
fn a_stretched_frame_draws_the_same_handle_across_the_whole_box() {
    // no unit: x is 6 px a unit, so the point 10, 50 is at 60, 150, and the uniform pixel is another point
    assert_eq!(pressed_x("frame Plan: 2", [60.0, 150.0]), "10");
    assert_eq!(pressed_x("frame Plan: 2", [180.0, 150.0]), "30");
}
