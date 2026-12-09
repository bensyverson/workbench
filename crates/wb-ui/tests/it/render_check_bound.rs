//! The render check's W009 for a bound input (`on: bind(<target>)`) whose declared range lies outside its target's: the
//! type's range (`target_bounds`) narrowed by a param's `in:` (`Program::param_range`), judged with no build.

use bench_check::check_source;
use bench_eval::{Budget, Outcome, Program, builds_on_this_thread};
use wb_ui::render_check::{Found, RenderCheck, Situation};

const SOURCE: &str = "bench 1
use view { Node, View, el, bind }
record Tweak { ratio: f64 in 0...10 }
record Voice { tick: int }
pub builder Fm { level: [f64 in 0...10], drive: [Param<f64>], free: [f64] }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
  fn step(st: inout Voice, p: Fm, tweak: [Tweak max 4]) {}
}
pub ui Fm {
  control tweak = .record
  /// Each input stays inside its target's range: the type's, a param's `in:`, and none at all.
  fn inside(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [
      el(.input, .(kind: .range, min: 2.0, max: 10.0, step: 2.0, on: bind(p.level[0])), []),
      el(.input, .(kind: .number, min: 1.0, max: 5.0, on: bind(p.drive[0].value)), []),
      el(.input, .(kind: .number, min: -9000.0, max: 9000.0, on: bind(p.free[0])), []),
      el(.input, .(kind: .number, on: bind(p.free[0])), []),
    ])
  }
  /// Bare inputs on a param's range, and a bare one on a target with no range (a browser's 0 to 100).
  fn filled(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [
      el(.input, .(kind: .range, on: bind(p.drive[0].value)), []),
      el(.input, .(kind: .number, on: bind(p.drive[0].value)), []),
      el(.input, .(kind: .range, on: bind(p.free[0])), []),
    ])
  }
  /// Too high for the type's range.
  fn high(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .range, min: 0.0, max: 20.0, on: bind(p.level[0])), [])])
  }
  /// Too low for the type's range.
  fn low(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .number, min: -1.0, max: 10.0, on: bind(p.level[0])), [])])
  }
  /// Inside the type's range, past the param's.
  fn hot(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .number, min: 0.0, max: 9.0, on: bind(p.drive[0].value)), [])])
  }
  /// An input that names no `min` or `max` takes its target's (`[gesture.range]`): the type's, a param's.
  fn bare(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .range, on: bind(p.level[0])), [])])
  }
  /// An end the input names is its own; the end it leaves out is the target's.
  fn open(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .number, min: 0.0, on: bind(p.level[0])), [])])
  }
}
fn make_st() -> Voice { return Voice(tick: 0) }
pub let a = Fm().level(5.0).drive(param(1.0, in: 0.0...5.0)).free(0.0)
";

fn run() -> (Vec<Found>, usize) {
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
    let before = builds_on_this_thread();
    let found = RenderCheck::new().check(&c, &mut p, [0; 32], c.uis[0].root, &s, None);
    (found, builds_on_this_thread() - before)
}

fn codes(found: &[Found], view: &str) -> Vec<&'static str> {
    found
        .iter()
        .filter(|f| f.view == view)
        .map(|f| f.finding.code)
        .collect()
}

#[test]
fn a_bound_input_outside_its_targets_range_is_a_w009_and_inside_it_is_none() {
    let (found, _) = run();
    assert!(codes(&found, "inside").is_empty(), "{found:#?}");
    for view in ["bare", "open", "filled"] {
        assert!(codes(&found, view).is_empty(), "{view}: {found:#?}");
    }
    for view in ["high", "low", "hot"] {
        assert_eq!(codes(&found, view), vec!["W009"], "{view}: {found:#?}");
    }
}

#[test]
fn the_finding_names_the_target_and_whose_range_it_is() {
    let (found, _) = run();
    let message = |view: &str| {
        found
            .iter()
            .find(|f| f.view == view)
            .expect(view)
            .finding
            .message
            .clone()
    };
    let (high, hot) = (message("high"), message("hot"));
    assert!(high.contains("a.level[0]") && high.contains("0...10"), "{high}");
    assert!(hot.contains("a.drive[0].value") && hot.contains("0...5"), "{hot}");
}

#[test]
fn the_range_is_judged_by_its_bounds_with_no_build() {
    let (_, builds) = run();
    assert_eq!(builds, 0, "a build per value is what the check retired");
}

/// The CLI's fixture (an FM voice): the views it breaks, and the build count over all of it.
#[test]
fn the_cli_fixture_is_judged_with_no_build() {
    let text = include_str!("../../../wb-cli/tests/fixtures/check/fm.bench").replace("export ", "pub ")
        + "\nfn make_st() -> Voice { return Voice(notes: [], tick: 0) }\npub let a = Fm().ratio(2.0).level(5.0).drive(param(1.0, in: 0.0...5.0))\n";
    let c = check_source(&text);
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
    let before = builds_on_this_thread();
    let found = RenderCheck::new().check(&c, &mut p, [0; 32], c.uis[0].root, &s, None);
    assert_eq!(builds_on_this_thread() - before, 0, "{found:#?}");
    assert_eq!(codes(&found, "reach"), vec!["W009"]);
    assert_eq!(codes(&found, "hot"), vec!["W009"]);
    assert!(
        codes(&found, "snug").is_empty() && codes(&found, "dial").is_empty(),
        "{found:#?}"
    );
}

// ---- a member-typed target (leaf Qa4rM2) --------------------------------------------------------------------------------

/// A range input bound to a member-typed target: the host has no literal to write for a member, so the check refuses
/// it with W009 naming the member type (session 79's ruling). The `let` calls `level`'s step: a step the chain leaves
/// out is refused in its own right (leaf VJYWgS), and this view tests the member refusal alone.
const MEMBER_SOURCE: &str = "bench 1
use view { Node, View, el, bind, slider }
record Voice { tick: int }
enum Shape { disc, ring }
pub builder Fm { shape: Shape = .disc, level: f64 in 0...10 = 5.0 }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
  fn step(st: inout Voice, p: Fm, tweak: [Tweak max 4]) {}
}
record Tweak { ratio: f64 in 0...10 }
pub ui Fm {
  /// A range over a member, and a range over a number beside it.
  fn tune(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [
      el(.input, .(kind: .range, on: bind(p.shape)), []),
      el(.input, .(kind: .range, on: bind(p.level)), []),
    ])
  }
}
fn make_st() -> Voice { return Voice(tick: 0) }
pub let a = Fm().level(5.0)
";

#[test]
fn a_range_input_bound_to_a_member_target_is_a_w009_naming_the_member_type() {
    let c = check_source(MEMBER_SOURCE);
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
    assert_eq!(codes(&found, "tune"), vec!["W009"], "{found:#?}");
    let message = found
        .iter()
        .find(|f| f.view == "tune")
        .expect("the finding")
        .finding
        .message
        .clone();
    assert!(message.contains("a.shape") && message.contains("Shape"), "{message}");
}

// ---- a target the Program never writes as a literal (leaf VJYWgS) ----------------------------------------------------------------

/// A bound input whose target's step the Program's chain never calls (`pub let a = Fm()` leaves `level` out): the host
/// has no literal to write there (`[path.literal]`: no call to write into, H011) and drops the write in silence, so the
/// check refuses the bind with W009 saying why; the input beside it, over a called step, is not refused.
const NO_STEP_SOURCE: &str = "bench 1
use view { Node, View, el, bind }
record Tweak { ratio: f64 in 0...10 }
record Voice { tick: int }
pub builder Fm { level: f64 in 0...10 = 5.0, gain: f64 in 0...10 = 1.0 }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
  fn step(st: inout Voice, p: Fm, tweak: [Tweak max 4]) {}
}
pub ui Fm {
  /// A range over the param the `let` left out, and one over a param its chain calls.
  fn tune(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [
      el(.input, .(kind: .range, on: bind(p.level)), []),
      el(.input, .(kind: .range, on: bind(p.gain)), []),
    ])
  }
}
fn make_st() -> Voice { return Voice(tick: 0) }
pub let a = Fm().gain(2.0)
";

#[test]
fn a_bound_input_over_a_param_the_chain_never_calls_is_a_w009_saying_why() {
    let c = check_source(NO_STEP_SOURCE);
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
    // the input over the called step (`gain`) is not refused; only the one over the left-out `level` is
    assert_eq!(codes(&found, "tune"), vec!["W009"], "{found:#?}");
    let finding = found.iter().find(|f| f.view == "tune").expect("the finding");
    assert!(
        finding.finding.message.contains("a.level"),
        "the finding names the target: {:#?}",
        finding.finding
    );
    assert!(
        !finding.finding.fix.is_empty(),
        "the finding says what to write: {:#?}",
        finding.finding
    );
}

/// The same, in a panel: the page's own `slider` bound to a param, which the panel path of the check must judge too.
const NO_STEP_PANEL_SOURCE: &str = "bench 1
use view { Box, View, slider, bind, col }
record Tweak { ratio: f64 in 0...10 }
record Voice { tick: int }
pub builder Fm { level: f64 in 0...10 = 5.0, gain: f64 in 0...10 = 1.0 }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
  fn step(st: inout Voice, p: Fm, tweak: [Tweak max 4]) {}
}
pub ui Fm {
  /// A slider over the param the `let` left out, and one over a param its chain calls.
  fn tune(st: Voice, p: Fm, v: View) -> Box {
    return col(.(pad: 4.0), [slider(.(on: bind(p.level))), slider(.(on: bind(p.gain)))])
  }
}
fn make_st() -> Voice { return Voice(tick: 0) }
pub let a = Fm().gain(2.0)
";

#[test]
fn a_panel_slider_bound_to_a_param_the_chain_never_calls_is_a_w009_saying_why() {
    let c = check_source(NO_STEP_PANEL_SOURCE);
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
    let w009: Vec<_> = found
        .iter()
        .filter(|f| f.view == "tune" && f.finding.code == "W009")
        .collect();
    // the slider over the called step (`gain`) is not refused; only the one over the left-out `level` is
    assert_eq!(w009.len(), 1, "{found:#?}");
    assert!(w009[0].finding.message.contains("a.level"), "{:#?}", w009[0].finding);
}
