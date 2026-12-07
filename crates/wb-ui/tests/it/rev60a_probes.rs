//! rev60a's probes: a slider's or input's range must agree with what the write-back accepts.

use bench_check::check_source;
use bench_eval::{Budget, Literal, Outcome, Program};
use wb_ui::grip_target::target_bounds;
use wb_ui::render_check::{RenderCheck, Situation};

const SOURCE: &str = "bench 1
use \"view\" { Node, View, el, bind }
record Voice { tick: int }
pub builder Fm { small: u8 = 1, whole: int = 1 }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
}
pub ui Fm {
  /// A number input that can send 1000 to a `u8`.
  fn over(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .number, min: 0.0, max: 1000.0, on: bind(p.small)), [])])
  }
}
fn make_st() -> Voice { return Voice(tick: 0) }
pub let a = Fm().small(7).whole(3)
";

/// The write-back refuses 300 into a `u8` place (H012); the bounds a Grip or an input is held to must say so too,
/// or a drag past 255 is refused on every move and a bound input is never flagged.
#[test]
#[ignore = "PycsBG: target_bounds ignores an int's width"]
fn red_probe_target_bounds_know_the_int_width_the_write_back_enforces() {
    let c = check_source(SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let text = SOURCE.to_string();
    let w = p.write_back("a.small", Literal::Int(300), &|_| Some(text.clone()));
    assert!(w.is_err(), "300 into a u8 is refused");
    let program = p.program_value("a").cloned().expect("a");
    let Val::Record(r) = &program else { panic!() };
    let b = target_bounds(&c, r.decl, "a.small");
    assert_eq!(b.max, Some(255.0), "{b:?}");
    assert_eq!(b.min, Some(0.0), "{b:?}");
}

#[test]
#[ignore = "PycsBG: target_bounds ignores an int's width"]
fn red_probe_w009_for_an_input_past_the_int_width() {
    let c = check_source(SOURCE);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let program = p.program_value("a").cloned().expect("a");
    let Ok(Outcome::Value(state)) = p.call("make_st", vec![]) else {
        panic!("make_st")
    };
    let s = vec![Situation {
        name: "init".into(),
        state,
        program,
    }];
    let found = RenderCheck::new().check(&c, &mut p, [0; 32], c.uis[0].root, &s, None);
    assert!(found.iter().any(|f| f.finding.code == "W009"), "{found:#?}");
}

const STEP_SOURCE: &str = "bench 1
use \"view\" { Node, View, el, bind }
record Voice { tick: int }
pub builder Fm { mix: f64 in 0...0.7 = 0.5 }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
}
pub ui Fm {
  /// A range from 0 to 0.7 by hundredths on a target that stops at 0.7: every value it sends is inside.
  fn fits(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .range, min: 0.0, max: 0.7, step: 0.01, on: bind(p.mix)), [])])
  }
}
fn make_st() -> Voice { return Voice(tick: 0) }
pub let a = Fm().mix(0.5)
";

/// `0 + floor(0.7 / 0.01) * 0.01` is 0.7000000000000001 in floats: float noise past the end is no value a browser sends.
#[test]
fn probe_a_stepped_range_ending_on_its_targets_max_is_clean() {
    let c = check_source(STEP_SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let program = p.program_value("a").cloned().expect("a");
    let Ok(Outcome::Value(state)) = p.call("make_st", vec![]) else {
        panic!("make_st")
    };
    let s = vec![Situation {
        name: "init".into(),
        state,
        program,
    }];
    let found = RenderCheck::new().check(&c, &mut p, [0; 32], c.uis[0].root, &s, None);
    assert!(found.is_empty(), "{found:#?}");
}

use bench_rt::Val;
