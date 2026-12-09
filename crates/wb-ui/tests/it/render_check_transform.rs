//! W015 (`[render.check]`): a `transform` the headless hit test cannot honor (a turn that is not a multiple of 90 degrees)
//! on or above an element that takes a gesture is a finding of the check, not only a refusal when `wb run` addresses it.
//! The package is a floor plan with a door that swings: a drawing in meters, no game and no shader.

use bench_check::check_source;
use bench_eval::{Budget, Outcome, Program};
use wb_ui::render_check::{Found, RenderCheck, Situation};

const SOURCE: &str = "bench 1
use view { Node, View, el, send }
record Open { angle: f64 in 0...90 }
record Plan { doors: [int] }
pub builder Hall { width: [f64] }
pub language Hall {
  fn init(p: Hall) -> Plan { return Plan(doors: []) }
  fn step(st: inout Plan, p: Hall, open: [Open max 4]) {}
}
pub ui Hall {
  control open = .record
  /// A door swung 30 degrees with a handle that takes a press.
  fn swung(st: Plan, p: Hall, v: View) -> Node {
    return el(.svg, .(), [el(.g, .(transform: [.translate(x: 1.0, y: 1.0), .rotate(degrees: 30.0)]), [el(.rect, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, on: send(open, Open(angle: 10.0))), [])])])
  }
  /// The same door swung a quarter turn.
  fn square(st: Plan, p: Hall, v: View) -> Node {
    return el(.svg, .(), [el(.g, .(transform: [.rotate(degrees: 90.0), .rotate(degrees: -180.0)]), [el(.rect, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0, on: send(open, Open(angle: 10.0))), [])])])
  }
  /// A swung drawing nothing in it takes a gesture.
  fn drawing(st: Plan, p: Hall, v: View) -> Node {
    return el(.svg, .(), [el(.g, .(transform: [.rotate(degrees: 30.0)]), [el(.rect, .(x: 0.0, y: 0.0, width: 1.0, height: 1.0), [])])])
  }
  /// A gesture on the group a turned rect sits in: the turn is inside the element the pointer is aimed at.
  fn inside(st: Plan, p: Hall, v: View) -> Node {
    return el(.svg, .(), [el(.g, .(on: send(open, Open(angle: 10.0))), [el(.rect, .(transform: [.rotate(degrees: 30.0)], x: 0.0, y: 0.0, width: 1.0, height: 1.0), [])])])
  }
}
fn make() -> Plan { return Plan(doors: []) }
pub let a = Hall().width(2.0)
";

fn found() -> Vec<Found> {
    let c = check_source(SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let program = p.program_value("a").cloned().expect("a");
    let Ok(Outcome::Value(state)) = p.call("make", vec![]) else {
        panic!("make")
    };
    let s = [Situation {
        name: "init".into(),
        state,
        program,
    }];
    RenderCheck::new().check(&c, &mut p, [0; 32], c.uis[0].root, &s, None)
}

fn codes(found: &[Found], view: &str) -> Vec<&'static str> {
    found
        .iter()
        .filter(|f| f.view == view)
        .map(|f| f.finding.code)
        .collect()
}

#[test]
fn a_turn_the_hit_test_cannot_honor_over_a_gesture_is_a_warning_naming_it() {
    let found = found();
    assert_eq!(codes(&found, "swung"), vec!["W015"], "{found:#?}");
    let f = found.iter().find(|f| f.view == "swung").expect("swung");
    assert!(f.finding.message.contains("rotate(30"), "{}", f.finding.message);
    assert!(f.finding.is_warning());
}

#[test]
fn a_turn_inside_the_element_that_takes_the_gesture_is_one_too() {
    let found = found();
    assert_eq!(codes(&found, "inside"), vec!["W015"], "{found:#?}");
}

#[test]
fn quarter_turns_and_a_drawing_with_no_gesture_are_not_findings() {
    let found = found();
    for view in ["square", "drawing"] {
        assert!(codes(&found, view).is_empty(), "{view}: {found:#?}");
    }
}
