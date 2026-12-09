//! The JS page's render check's five open W009 defects (bT7OZm, 72sFJb, bm7IOu, nrvvol, rKvJFv),
//! probed against wb-ui's render check. The rule (gO9SUj, session 78): the check judges exactly what
//! the page would do with the element — the same reading the patch and the browser apply, case-
//! insensitive where HTML is — never refuses an element that sends nothing, and its tip names the
//! concrete fix.

use bench_check::check_source;
use bench_eval::{Budget, Outcome, Program, builds_on_this_thread};
use wb_abi::schema::VIEW_NODE_BASE;
use wb_ui::control_input::{Sends, input_sends};
use wb_ui::lower::Options;
use wb_ui::read::Reader;
use wb_ui::render_check::{Found, RenderCheck, Situation};
use wb_ui::table;
use wb_ui::view::View;

const SOURCE: &str = "bench 1
use view { Node, View, el, bind, drag, over }
record St0 { tick: int }
record Plain { card: int in 0...9, before: int? }
record Ranged { card: int in 0...9, before: int in 0...5? }
pub builder Fm { level: [f64 in 0...10], gain: [f64 in 0...8] }
pub language Fm {
  fn init(p: Fm) -> St0 { return St0(tick: 0) }
  fn step(st: inout St0, p: Fm, plain: [Plain max 8], ranged: [Ranged max 8]) {}
}
pub ui Fm {
  control plain = .record
  control ranged = .record
  /// bm7IOu: a disabled input sends nothing, so its range is not a refusal.
  fn disabled_out(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .range, min: 0.0, max: 20.0, disabled: true, on: bind(p.level[0])), [])])
  }
  /// The enabled twin of `disabled_out`: still refused, so the skip does not blunt the check.
  fn enabled_out(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .range, min: 0.0, max: 20.0, on: bind(p.level[0])), [])])
  }
  /// bm7IOu: an `<input>` inside an `<svg>` is an inert SVG element in the browser; it sends nothing.
  fn svg_out(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.svg, .(), [el(.input, .(kind: .range, min: 0.0, max: 20.0, on: bind(p.level[0])), [])])])
  }
  /// The HTML inside a `foreignObject` is a real input: still refused.
  fn fo_out(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.svg, .(), [el(.foreignObject, .(), [el(.input, .(kind: .range, min: 0.0, max: 20.0, on: bind(p.level[0])), [])])])])
  }
  /// 72sFJb (c): a range holds its `min` plus whole steps up to `max`: 0, 3, 6, 9 here, and 9 is inside 0...10.
  fn grid_ok(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .range, min: 0.0, max: 10.0, step: 3.0, on: bind(p.level[0])), [])])
  }
  /// The same grid on a target of 0...8: the browser holds 9, which the host refuses.
  fn grid_high(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .range, min: 0.0, max: 10.0, step: 3.0, on: bind(p.gain[0])), [])])
  }
  /// 72sFJb (f): a color input sends text, which the check does not judge.
  fn color_out(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .color, on: bind(p.level[0])), [])])
  }
  /// A checkbox sends a bool, which the check does not judge either.
  fn check_out(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.input, .(kind: .checkbox, on: bind(p.level[0])), [])])
  }
  /// nrvvol: a drag whose only `over` is on the dragged thing itself can never send (W012).
  fn self_target(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.span, .(drag: drag(plain, Plain(card: 1)), over: over(5)), [])])
  }
  /// nrvvol's other half: an SVG `<g over>` around the dragged thing. The page's `target_under`
  /// finds it when the pointer is on the g away from the handle, so the check counts it and the
  /// drag passes; only a hit on or inside the dragged thing is hidden (`[drag.skip]`).
  fn wrap_g(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [el(.svg, .(), [el(.g, .(over: over(5)), [el(.span, .(drag: drag(plain, Plain(card: 1))), [])])])])
  }
  /// The drag with a target beside it: a pass, so the W012s are not a blanket refusal.
  fn sibling_target(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [
      el(.span, .(drag: drag(plain, Plain(card: 1))), []),
      el(.div, .(over: over(5)), []),
    ])
  }
  /// rKvJFv: the W009 for a record the host refuses names the record and the concrete refusal.
  fn refused_record(st: St0, p: Fm, v: View) -> Node {
    return el(.div, .(), [
      el(.span, .(drag: drag(ranged, Ranged(card: 1))), []),
      el(.div, .(over: over(7)), []),
    ])
  }
}
fn make_st() -> St0 { return St0(tick: 0) }
fn make_view() -> View { return View(time: 0.0, paused: false, live: true, extent: none) }
pub let a = Fm().level(5.0).gain(1.0)
";

fn check_source_checked(src: &str) -> bench_check::Checked {
    let c = check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

/// The render check's findings over the whole fixture, and how many Programs it built.
fn run() -> (Vec<Found>, usize) {
    let c = check_source_checked(SOURCE);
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

/// One view rendered as the page holds it: its markup.
fn markup_of(view_name: &str) -> String {
    let c = check_source_checked(SOURCE);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let Ok(Outcome::Value(state)) = p.call("make_st", vec![]) else {
        panic!("make_st")
    };
    let Ok(Outcome::Value(v)) = p.call("make_view", vec![]) else {
        panic!("make_view")
    };
    let Ok(Outcome::Value(n)) = p.call_ui(
        c.uis[0].root,
        bench_check::UiEntryKind::View,
        view_name,
        vec![state, p.program_value("a").unwrap().clone(), v],
    ) else {
        panic!("{view_name}")
    };
    let node = Reader::new(&c).node(&n).unwrap();
    let mut view = View::new(1, VIEW_NODE_BASE, 100_000);
    view.render(&node, None, &Options::default()).unwrap();
    view.dom().unwrap().markup()
}

// ---------------------------------------------------------------------------------------------
// bT7OZm: an upper-case attribute name read one way by the check and another by the patch

/// The names and members a view may write are a closed table, so an upper-case `TYPE` or `VALUE`
/// cannot reach the check at all: the Bench checker refuses the name, and the `type` attribute the
/// patch writes is the table's own lower-case DOM name. The check reads that same name, and reads
/// the `type` value the way the browser does, case-insensitively.
#[test]
fn an_upper_case_attribute_name_cannot_be_written_and_the_check_reads_the_tables_lower_case_name() {
    // the Bench checker refuses the names and members the JS patch case let through
    for bad in [
        "el(.input, .(TYPE: 1.0), [])",
        "el(.input, .(VALUE: \"x\"), [])",
        "el(.input, .(kind: .RANGE), [])",
        "el(.input, .(kind: .week), [])",
        "el(.input, .(kind: .month), [])",
    ] {
        let src = format!(
            "bench 1\nuse view {{ Node, View, el }}\nrecord St0 {{ tick: int }}\npub builder Fm {{ level: [f64] }}\npub language Fm {{ fn init(p: Fm) -> St0 {{ return St0(tick: 0) }} fn step(st: inout St0, p: Fm) {{}} }}\npub ui Fm {{ fn bad(st: St0, p: Fm, v: View) -> Node {{ return {bad} }} }}\nfn make_st() -> St0 {{ return St0(tick: 0) }}\npub let a = Fm().level(0.0)\n"
        );
        let c = check_source(&src);
        assert!(
            !c.ok(),
            "{bad} must be refused by the checker, not lowered: {:?}",
            c.diagnostics
        );
    }
    // there is no `value`, `readonly` or `fieldset` to mis-name either: the tables lack them
    assert!(
        table::attr("value").is_none(),
        "a view cannot write a `value` attribute"
    );
    assert!(table::attr("readonly").is_none(), "a view cannot write `readonly`");
    assert!(table::tag("fieldset").is_none(), "there is no fieldset to disable");
    // the patch writes the table's own name, and the check reads it
    let m = markup_of("enabled_out");
    assert!(
        m.contains("type=\"range\""),
        "the page's input is written with the lower-case name: {m}"
    );
    // and the `type` value is read the way the browser reads an enumerated attribute value
    assert_eq!(input_sends("input", Some("RANGE")), Sends::Number);
    assert_eq!(input_sends("INPUT", Some("Range")), Sends::Number);
}

// ---------------------------------------------------------------------------------------------
// 72sFJb: input states the check's model samples or omits

/// The range's step grid is the browser's: from its `min` by whole steps up to `max`, the last step
/// the grid reaches. A grid inside the target's range passes; one whose last held value is past it
/// is refused. (JS's sampled choices and over-long `value` do not translate: a Bench target's range
/// is an interval, and a view cannot write a `value` attribute.)
#[test]
fn a_range_is_judged_at_the_last_step_its_grid_reaches() {
    let (found, _) = run();
    assert!(codes(&found, "grid_ok").is_empty(), "{found:#?}");
    assert_eq!(codes(&found, "grid_high"), vec!["W009"], "{found:#?}");
    // the message says which value is outside, so the tip is actionable
    let msg = found
        .iter()
        .find(|f| f.view == "grid_high")
        .unwrap()
        .finding
        .message
        .clone();
    assert!(
        msg.contains('9') && msg.contains("a.gain[0]") && msg.contains("0...8"),
        "{msg}"
    );
}

/// A color input sends text and a checkbox a bool; neither is a number, so the check judges neither
/// (the JS check's two-sample false pass on a color input has nothing to sample here).
#[test]
fn a_color_or_checkbox_input_is_not_judged_as_a_number() {
    let (found, _) = run();
    assert!(codes(&found, "color_out").is_empty(), "{found:#?}");
    assert!(codes(&found, "check_out").is_empty(), "{found:#?}");
}

// ---------------------------------------------------------------------------------------------
// bm7IOu: elements that send nothing judged as if they could

/// A disabled input sends nothing, so the check must not refuse it (and its enabled twin still is).
#[test]
fn a_disabled_input_sends_nothing_so_its_range_is_not_a_refusal() {
    let (found, _) = run();
    assert!(
        codes(&found, "disabled_out").is_empty(),
        "a disabled input sends nothing, so W009 on it is a false refusal: {found:#?}"
    );
    assert_eq!(codes(&found, "enabled_out"), vec!["W009"], "{found:#?}");
}

/// An `<input>` inside an `<svg>` (outside a `foreignObject`) is an inert SVG element in the
/// browser: it renders no control and sends nothing, so the check must not refuse it. The same
/// input as HTML inside a `foreignObject` is a real control, and still is refused.
#[test]
fn an_input_under_a_svg_is_inert_so_it_is_not_refused_but_one_in_a_foreign_object_is() {
    let (found, _) = run();
    assert!(
        codes(&found, "svg_out").is_empty(),
        "an input under an svg sends nothing, so W009 on it is a false refusal: {found:#?}"
    );
    assert_eq!(codes(&found, "fo_out"), vec!["W009"], "{found:#?}");
}

// ---------------------------------------------------------------------------------------------
// nrvvol: drag targets a drag can never reach

/// A drag whose only `over` is on the dragged thing itself can never complete on it, so the check
/// says so (W012) instead of counting the target and passing.
#[test]
fn a_drag_whose_only_target_is_itself_can_never_send() {
    let (found, _) = run();
    let own = codes(&found, "self_target");
    assert_eq!(own, vec!["W012"], "{found:#?}");
    let msg = found
        .iter()
        .find(|f| f.view == "self_target")
        .unwrap()
        .finding
        .message
        .clone();
    assert!(msg.contains("before") && msg.contains("never send"), "{msg}");
    // an `<g over>` around the dragged thing is a target the page can reach (the pointer on the g,
    // away from the handle), so the drag passes: the check counts what `target_under` can find
    assert!(codes(&found, "wrap_g").is_empty(), "{found:#?}");
    // and a drag with a target beside it passes, so the W012 is not a blanket refusal
    assert!(codes(&found, "sibling_target").is_empty(), "{found:#?}");
}

// ---------------------------------------------------------------------------------------------
// rKvJFv: a W009 for an edit that does not build has a vaguer fix than before

/// The check builds nothing per value, so a "record that does not build" cannot reach it: a W009
/// here is a record judged outside its declared type or range, and its message names the record,
/// the field and the range the host will refuse — the concrete fix, not a generic one.
#[test]
fn a_refused_drag_record_is_named_with_the_concrete_refusal_and_nothing_is_built() {
    let (found, builds) = run();
    assert_eq!(codes(&found, "refused_record"), vec!["W009"], "{found:#?}");
    let f = found.iter().find(|f| f.view == "refused_record").unwrap();
    assert!(f.finding.message.contains("\"before\":7"), "{}", f.finding.message);
    assert!(f.finding.message.contains("N012"), "{}", f.finding.message);
    // the refusal names the field, the value and the range: the concrete fix
    assert!(
        f.finding.message.contains("before") && f.finding.message.contains('7') && f.finding.message.contains('5'),
        "{}",
        f.finding.message
    );
    assert!(!f.finding.fix.is_empty(), "a finding must carry its fix");
    assert_eq!(
        builds, 0,
        "a build per value is what the check retired, so no vague build refusal can arise"
    );
}
