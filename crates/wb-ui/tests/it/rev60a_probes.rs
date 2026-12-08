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
fn probe_target_bounds_know_the_int_width_the_write_back_enforces() {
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
fn probe_w009_for_an_input_past_the_int_width() {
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

const FIT_SOURCE: &str = "bench 1
use \"view\" { Node, View, el, bind }
record Voice { tick: int }
pub builder Fm { small: u8 = 1, whole: int = 1, wide: f64 = 1.0 }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
}
pub ui Fm {
  fn bare(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [
      el(.input, .(kind: .number, on: bind(p.small)), []),
      el(.input, .(kind: .range, on: bind(p.small)), []),
      el(.input, .(kind: .number, on: bind(p.whole)), []),
      el(.input, .(kind: .number, on: bind(p.wide)), []),
    ])
  }
}
fn make_st() -> Voice { return Voice(tick: 0) }
pub let a = Fm().small(7).whole(3).wide(1.0)
";

/// An input that names no `min` or `max` takes the target's (`[gesture.range]`), so one on a width-bounded target holds
/// exactly the width and a number target with no range holds anything the host takes: no finding for either.
#[test]
fn an_input_with_no_min_or_max_takes_the_targets_width_and_is_clean() {
    let c = check_source(FIT_SOURCE);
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

/// A plain `int` is 32 bits to the write-back (`IntTy::Int`), so its bounds are too.
#[test]
fn an_unbounded_int_has_the_32_bit_width_and_a_float_has_none() {
    let c = check_source(FIT_SOURCE);
    let p = Program::build(&c, Budget::default()).expect("builds").program;
    let program = p.program_value("a").cloned().expect("a");
    let Val::Record(r) = &program else { panic!() };
    let b = target_bounds(&c, r.decl, "a.whole");
    assert_eq!((b.min, b.max, b.whole), (Some(-2147483648.0), Some(2147483647.0), true));
    let b = target_bounds(&c, r.decl, "a.wide");
    assert_eq!((b.min, b.max, b.whole), (None, None, false));
}

use bench_rt::Val;
