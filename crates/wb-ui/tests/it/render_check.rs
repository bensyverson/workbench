//! The render check (`[render.check]`): the views and panels of a package run on situations, what is left after the
//! checker's share reported, no build per send value, and a recheck of an unchanged text that renders nothing.
//! The package is an FM voice's panel of dials, which is no game and no shader.

use bench_check::{Checked, check_source};
use bench_eval::{Budget, Outcome, Program, builds_on_this_thread};
use wb_ui::render_check::{Found, RenderCheck, Situation};
use wb_ui::send_judge::SendJudge;

fn source(steps: u32) -> String {
    format!(
        "bench 1
use view {{ Node, Box, View, el, text, send, bind, col, label, slider }}
record Tweak {{ ratio: f64 in 0...{steps} }}
record Voice {{ notes: [int] }}
pub builder Fm {{ ratio: [f64] }}
pub language Fm {{
  fn init(p: Fm) -> Voice {{ return Voice(notes: []) }}
  fn step(st: inout Voice, p: Fm, tweak: [Tweak max 4]) {{}}
}}
pub ui Fm {{
  control tweak = .record
  /// A dial whose range is the target's: one step for each value.
  fn dial(st: Voice, p: Fm, v: View) -> Node {{
    return el(.div, .(), [el(.input, .(kind: .range, min: 0.0, max: {steps}.0, step: 1.0, on: bind(p.ratio[0])), [])])
  }}
  /// An attribute no div takes.
  fn stray(st: Voice, p: Fm, v: View) -> Node {{
    return el(.div, .(min: 1.0), [text(\"x\")])
  }}
  fn twins(st: Voice, p: Fm, v: View) -> Node {{
    return el(.div, .(), [el(.span, .(key: \"a\"), []), el(.span, .(key: \"a\"), [])])
  }}
  fn heard(st: Voice, p: Fm, v: View) -> Node {{
    return text(\"{{st.notes[0]}}\")
  }}
  fn badpanel(st: Voice, p: Fm, v: View) -> Box {{
    return col(.(pad: 2.0), [label(\"hi\", .(bold: true)), slider(.(on: bind(p.ratio[0])))])
  }}
  preview quiet() -> (Voice, Fm) {{ return (Voice(notes: []), Fm().ratio(2.0)) }}
  preview busy() -> (Voice, Fm) {{ return (Voice(notes: [60, 64]), Fm().ratio(2.0)) }}
}}
fn make_st() -> Voice {{ return Voice(notes: []) }}
fn make_busy() -> Voice {{ return Voice(notes: [60]) }}
pub let a = Fm().ratio(2.0)
"
    )
}

fn checked(steps: u32) -> Checked {
    let c = check_source(&source(steps));
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

fn situations(p: &mut Program) -> Vec<Situation> {
    let program = p.program_value("a").cloned().expect("a");
    ["make_st", "make_busy"]
        .iter()
        .map(|f| {
            let Ok(Outcome::Value(state)) = p.call(f, vec![]) else {
                panic!("{f}")
            };
            Situation {
                name: (*f).to_string(),
                state,
                program: program.clone(),
            }
        })
        .collect()
}

fn root(c: &Checked) -> bench_check::DeclRef {
    c.uis[0].root
}

fn codes(found: &[Found], view: &str) -> Vec<&'static str> {
    found
        .iter()
        .filter(|f| f.view == view)
        .map(|f| f.finding.code)
        .collect()
}

fn run(steps: u32) -> (Vec<Found>, usize) {
    let c = checked(steps);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let s = situations(&mut p);
    let before = builds_on_this_thread();
    let found = RenderCheck::new().check(&c, &mut p, [0; 32], root(&c), &s, None);
    (found, builds_on_this_thread() - before)
}

#[test]
fn each_remaining_code_is_found_on_the_view_that_breaks_it() {
    let (found, _) = run(10);
    assert!(codes(&found, "dial").is_empty(), "{found:#?}");
    assert_eq!(codes(&found, "stray"), vec!["W007", "W007"], "one for each situation");
    assert_eq!(codes(&found, "twins"), vec!["G008", "G008"]);
    assert_eq!(
        codes(&found, "heard"),
        vec!["W001"],
        "the empty list traps on an index; the busy state does not"
    );
    assert!(found.iter().all(|f| !f.finding.message.is_empty()));
    let at = found.iter().find(|f| f.view == "stray").expect("stray");
    assert_eq!(at.situation, "make_st");
}

#[test]
fn a_view_that_traps_on_one_state_only_is_found_on_that_state() {
    let (found, _) = run(10);
    let heard: Vec<&Found> = found.iter().filter(|f| f.view == "heard").collect();
    assert_eq!(heard.len(), 1, "{heard:#?}");
    assert_eq!(heard[0].situation, "make_st");
    assert!(
        heard[0].finding.message.starts_with("trap "),
        "{}",
        heard[0].finding.message
    );
}

#[test]
fn the_check_builds_nothing_and_the_count_does_not_grow_with_the_dial() {
    let (_, few) = run(10);
    let (_, many) = run(100);
    let (_, most) = run(1000);
    assert_eq!(
        (few, many, most),
        (0, 0, 0),
        "a build per value is what the check retired"
    );
}

#[test]
fn a_recheck_of_an_unchanged_text_renders_no_view() {
    let c = checked(10);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let s = situations(&mut p);
    let mut check = RenderCheck::new();
    let first = check.check(&c, &mut p, [1; 32], root(&c), &s, None);
    let rendered = check.renders();
    assert_eq!(rendered, 5 * 2, "five views and panels on two situations");
    let again = check.check(&c, &mut p, [1; 32], root(&c), &s, None);
    assert_eq!(check.renders(), rendered, "nothing rendered the second time");
    assert_eq!(again, first, "and the same findings");
    check.check(&c, &mut p, [2; 32], root(&c), &s, None);
    assert_eq!(check.renders(), rendered * 2, "a changed text renders again");
}

#[test]
fn a_changed_state_renders_only_the_views_it_changes() {
    let c = checked(10);
    let mut p = Program::build(&c, Budget::default()).expect("builds").program;
    let s = situations(&mut p);
    let mut check = RenderCheck::new();
    check.check(&c, &mut p, [1; 32], root(&c), &s[..1], None);
    let one = check.renders();
    check.check(&c, &mut p, [1; 32], root(&c), &s, None);
    assert_eq!(
        check.renders(),
        one + 5,
        "the first situation was kept; the second is new"
    );
}

#[test]
fn whether_a_value_builds_is_judged_once_for_each_text_target_and_value() {
    let mut judge = SendJudge::new();
    let mut asked = 0;
    let mut send = |judge: &mut SendJudge, text: &str, value: &str| {
        judge.judge(text, "p.ratio[0]", value, || {
            asked += 1;
            if value == "9" {
                Err("check refused 9".to_string())
            } else {
                Ok(())
            }
        })
    };
    assert!(send(&mut judge, "t1", "3").is_ok());
    assert!(send(&mut judge, "t1", "3").is_ok());
    assert_eq!(send(&mut judge, "t1", "9"), Err("check refused 9".to_string()));
    assert_eq!(send(&mut judge, "t1", "9"), Err("check refused 9".to_string()));
    assert!(send(&mut judge, "t2", "3").is_ok(), "another text asks again");
    assert_eq!(judge.builds(), 3);
    assert_eq!(asked, 3);
}

/// A package whose view returns a `surface`: a workbench's panes ask the GPU for no program, so the workbench
/// check says the surface draws nothing (W017, `[gpu.surface-workbench]`); the plain check, of a Program run
/// alone whose page draws it, says nothing.
const SHADED: &str = "bench 1
use view { Node, View, el, surface }
record Voice { tick: int }
pub builder Fm { level: [f64] }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
}
pub ui Fm {
  /// A picture the GPU draws when a Program runs alone.
  fn shaded(st: Voice, p: Fm, v: View) -> Node {
    return el(.div, .(), [surface((uv) => vec4f(uv.x, uv.y, 0.0, 1.0), .(x: 0.0, y: 0.0, width: 1.0, height: 1.0))])
  }
}
fn make_st() -> Voice { return Voice(tick: 0) }
pub let a = Fm().level(5.0)
";

#[test]
fn a_workbench_check_says_a_surfaces_view_draws_nothing_and_the_plain_check_does_not() {
    let c = check_source(SHADED);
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
    let plain = RenderCheck::new().check(&c, &mut p, [0; 32], root(&c), &s, None);
    assert!(
        !plain.iter().any(|f| f.finding.code == "W017"),
        "a Program run alone draws its surface: {plain:#?}"
    );
    let workbench = RenderCheck::for_workbench().check(&c, &mut p, [0; 32], root(&c), &s, None);
    let found: Vec<&Found> = workbench.iter().filter(|f| f.view == "shaded").collect();
    assert_eq!(found.len(), 1, "{workbench:#?}");
    assert_eq!(found[0].finding.code, "W017");
    assert!(found[0].finding.message.contains("workbench"), "{:?}", found[0]);
    assert!(
        found[0].finding.fix.contains("image"),
        "the tip names the way out: {:?}",
        found[0]
    );
}
