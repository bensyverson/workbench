//! rev79b probes of the member-target W009 (2bb38ffd): what writes stays unflagged, and a member behind a record, a
//! list or an optional is flagged.

use bench_check::check_source;
use bench_eval::{Budget, Outcome, Program};
use wb_ui::render_check::{Found, RenderCheck, Situation};

const SOURCE: &str = "bench 1
use view { Node, View, el, bind }
record Tweak { ratio: f64 in 0...10, shape: Shape = .disc }
record Voice { tick: int }
enum Shape { disc, ring }
pub builder Fm { shape: Shape = .disc, maybe: Shape?, shapes: [Shape], level: f64 in 0...10 = 5.0, tw: [Tweak] }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
  fn step(st: inout Voice, p: Fm) {}
}
pub ui Fm {
  /// Writes: a text input and a number input on numbers, a text input on a member.
  fn fine(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [
      el(.input, .(kind: .text, on: bind(p.shape)), []),
      el(.input, .(kind: .number, on: bind(p.level)), []),
      el(.input, .(kind: .range, on: bind(p.tw[0].ratio)), []),
      el(.input, .(kind: .range, disabled: true, on: bind(p.shape)), []),
    ])
  }
  fn optional(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .range, on: bind(p.maybe)), [])])
  }
  fn listed(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .number, on: bind(p.shapes[0])), [])])
  }
  fn nested(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .number, on: bind(p.tw[0].shape)), [])])
  }
}
fn make_st() -> Voice { return Voice(tick: 0) }
pub let a = Fm().shape(.disc).level(5.0)
";

fn run() -> Vec<Found> {
    let c = check_source(SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let program = p.program_value("a").cloned().expect("a");
    let Ok(Outcome::Value(state)) = p.call("make_st", vec![]) else {
        panic!("make_st")
    };
    let s = vec![Situation {
        name: "make_st".into(),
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
fn only_a_number_input_on_a_member_is_refused() {
    let found = run();
    assert!(codes(&found, "fine").is_empty(), "{found:#?}");
    for view in ["optional", "listed", "nested"] {
        assert_eq!(codes(&found, view), vec!["W009"], "{view}: {found:#?}");
    }
}
