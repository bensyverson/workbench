//! A stacked pane under a headless pointer (leaf `aVUYfo`): a `hits: .all` layer's shapes block the layers below even
//! when they take no gesture, as the page's pointer stops on them, and `at=` is a point in the stack's bottom frame,
//! converted to each layer's own frame when the layers differ.

use wb_core::headless::{Page, batch_text};

/// A floor plan of rooms 20 by 20: `face` is a room whose whole floor takes a press, `half` a closet in its left half
/// that takes another, `shade` a wall drawn over the left half that takes none.
pub(crate) const PAD: &str = r#"bench 1
use view { Node, View, Extent, el, hold }

frame Plane: 2

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record State { out last: int }
export builder Pad { gain: int in 1...5 = 1 }
pub language Pad {
  fn init(p: Pad) -> State { return State(last: 0) }
  fn step(st: inout State, p: Pad, notes: [Notes max 8]) {
    for x in notes {
      if x.on { st.last = x.index }
    }
  }
  fn text(st: State, p: Pad) -> String { return "last {st.last}" }
}

pub ui Pad {
  control notes = .triggers(count: 2, first: 36)
  frame Plane(st: State, p: Pad) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(20.0, 20.0)) }
  /// Room
  fn face(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [el(.rect, .(x: 0.0, y: 0.0, width: 20.0, height: 20.0, on: hold(notes, 36)), [])])
  }
  /// Closet
  fn half(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [el(.rect, .(x: 0.0, y: 0.0, width: 10.0, height: 20.0, on: hold(notes, 37)), [])])
  }
  /// Wall
  fn shade(st: State, p: Pad, w: View) -> Node @ Plane {
    return el(.svg, .(), [el(.rect, .(x: 0.0, y: 0.0, width: 10.0, height: 20.0), [])])
  }
}
"#;

/// Part `a`'s `bottom` view with part `b`'s `top` over it (`hits`), the edge from a's frame to b's scaling by `scale`.
fn stack(bottom: &str, top: &str, hits: &str, scale: &str) -> Page {
    let text = format!(
        "bench 1\nuse workbench {{ Workbench }}\nuse pad {{ Pad }}\nlet a = Pad()\nlet b = Pad()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .edge(from: a.frame.Plane, to: b.frame.Plane, scale: [{scale}], offset: [0.0, 0.0])\n  .show(.stack(items: [a.view.{bottom}, .over(view: b.view.{top}, hits: {hits})]))\n"
    );
    Page::open(wb_core::texts::Open {
        program: Some(("w.bench".into(), text)),
        packages: vec![wb_core::texts::PackageDoc {
            label: "pad".into(),
            files: vec![wb_core::texts::Doc {
                path: "pad.bench".into(),
                bytes: PAD.as_bytes().to_vec(),
            }],
        }],
        book: Vec::new(),
    })
}

fn run(page: &mut Page, script: &str) -> (bool, String) {
    let b = page.run_script(script);
    (b.failed(), batch_text(&b))
}

#[test]
fn a_hits_all_layers_shape_that_takes_no_gesture_still_stops_the_pointer() {
    let mut page = stack("face", "shade", ".all", "1.0");
    // under the wall: the pointer stops on it, and the room below does not hear it
    let (_, text) = run(&mut page, "hold view=\"a.face + b.shade\" at=5,5 for=0.2\n");
    let (failed, held) = run(&mut page, "expect out=a.last value=0\n");
    assert!(
        !failed,
        "the room did not hear the press: {held}\n(the hold said: {text})"
    );
    // beside the wall the layer's own box (`.wb-hits-all` on it) still takes the pointer: the room hears nothing either
    let (_, text) = run(&mut page, "hold view=\"a.face + b.shade\" at=15,5 for=0.2\n");
    let (failed, held) = run(&mut page, "expect out=a.last value=0\n");
    assert!(
        !failed,
        "the room heard a press the .all layer's box takes: {held} ({text})"
    );
}

#[test]
fn the_same_wall_with_hits_marked_lets_the_pointer_through() {
    let mut page = stack("face", "shade", ".marked", "1.0");
    let (failed, text) = run(
        &mut page,
        "hold view=\"a.face + b.shade\" at=5,5 for=0.2\nexpect out=a.last value=36\n",
    );
    assert!(!failed, "{text}");
}

#[test]
fn at_on_a_stacked_pane_is_a_point_of_the_bottom_frame_converted_to_each_layers_own() {
    // one of b's units is two of a's (an edge from a to b scales by 0.5): b's closet (0 to 10 in b) is 0 to 20 in the box,
    // so a press at 15,5 of the box is in it, and at 7.5,2.5 of b's own frame
    let mut page = stack("face", "half", ".marked", "0.5");
    let (failed, text) = run(
        &mut page,
        "hold view=\"a.face + b.half\" at=15,5 for=0.2\nexpect out=b.last value=37\nexpect out=a.last value=0\n",
    );
    assert!(!failed, "{text}");
}

#[test]
fn an_element_a_hits_all_layer_draws_over_is_refused_naming_what_covers_it() {
    let mut page = stack("half", "shade", ".all", "1.0");
    let (_, names) = run(&mut page, "names\n");
    let line = names
        .lines()
        .find(|l| l.contains("hold el=") && l.contains("a.half"))
        .map(str::to_owned);
    let line = line.unwrap_or_else(|| panic!("{names}"));
    let el = line
        .split("el=")
        .nth(1)
        .and_then(|r| r.split(" for=").next())
        .unwrap()
        .trim()
        .to_owned();
    let (failed, text) = run(&mut page, &format!("hold el={el} for=0.2\n"));
    assert!(failed, "the wall is drawn over the closet: {text}");
    assert!(text.contains("covered by"), "{text}");
    // the same stack with the wall letting pointers through reaches it
    let mut page = stack("half", "shade", ".marked", "1.0");
    let (failed, text) = run(
        &mut page,
        &format!("hold el={el} for=0.2\nexpect out=a.last value=37\n"),
    );
    assert!(!failed, "{text}");
}
