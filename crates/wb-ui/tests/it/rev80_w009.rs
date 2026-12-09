//! rev80 probes over commit 0b6b9aa4 (W009 for a bound input over a target with no literal to write): every kind of
//! input, writable and not, on the DOM path.

use bench_check::check_source;
use bench_eval::{Budget, Outcome, Program};
use wb_ui::render_check::{Found, RenderCheck, Situation};

fn source(chain: &str) -> String {
    format!(
        "bench 1
use view {{ Node, View, el, bind }}
record Voice {{ tick: int }}
enum Shape {{ disc, ring }}
pub builder Fm {{ label: String = \"x\", on: bool = false, shape: Shape = .disc, level: f64 in 0...10 = 5.0 }}
pub language Fm {{
  fn init(p: Fm) -> Voice {{ return Voice(tick: 0) }}
  fn step(st: inout Voice, p: Fm) {{}}
}}
pub ui Fm {{
  fn text(st: Voice, p: Fm, v: View) -> Node {{ return el(.div, .(), [el(.input, .(kind: .text, on: bind(p.label)), [])]) }}
  fn check(st: Voice, p: Fm, v: View) -> Node {{ return el(.div, .(), [el(.input, .(kind: .checkbox, on: bind(p.on)), [])]) }}
  fn pick(st: Voice, p: Fm, v: View) -> Node {{
    return el(.div, .(), [el(.select, .(on: bind(p.shape)), [])])
  }}
  fn num(st: Voice, p: Fm, v: View) -> Node {{ return el(.div, .(), [el(.input, .(kind: .number, on: bind(p.level)), [])]) }}
}}
fn make_st() -> Voice {{ return Voice(tick: 0) }}
pub let a = Fm(){chain}
"
    )
}

fn run(chain: &str) -> Vec<Found> {
    let c = check_source(&source(chain));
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

/// Every step called with a literal: no bind is refused, whatever the input's kind (a false refusal breaks a shipped
/// workbench).
#[test]
fn a_bind_over_every_called_literal_step_is_not_refused() {
    let found = run(".label(\"y\").on(true).shape(.ring).level(3.0)");
    for v in ["text", "check", "pick", "num"] {
        assert!(codes(&found, v).is_empty(), "{v}: {found:#?}");
    }
}

/// The same chain leaving every step out: each of the four inputs can never write, and the check must say so for a
/// text, a checkbox and a select as it does for a number (a silent pass is the bug the commit set out to close).
#[test]
fn a_bind_over_every_uncalled_step_is_refused() {
    let found = run("");
    for v in ["text", "check", "pick", "num"] {
        assert_eq!(codes(&found, v), vec!["W009"], "{v}: {found:#?}");
    }
}

/// A record item's field its step left out is written by inserting it (`[path.literal]`): not refused.
#[test]
fn a_bind_over_a_record_items_defaulted_field_is_not_refused() {
    let src = "bench 1
use view { Node, View, el, bind }
record Voice { tick: int }
record Tone { freq: f64 in 0...10 = 1.0, gain: f64 in 0...10 = 1.0 }
pub builder Fm { tone: [Tone] }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
  fn step(st: inout Voice, p: Fm) {}
}
pub ui Fm {
  fn gain(st: Voice, p: Fm, v: View) -> Node { return el(.div, .(), [el(.input, .(kind: .range, on: bind(p.tone[0].gain)), [])]) }
}
fn make_st() -> Voice { return Voice(tick: 0) }
pub let a = Fm().tone(freq: 2.0)
";
    let c = check_source(src);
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
    let found = RenderCheck::new().check(&c, &mut p, [0; 32], c.uis[0].root, &s, None);
    assert!(codes(&found, "gain").is_empty(), "{found:#?}");
}
