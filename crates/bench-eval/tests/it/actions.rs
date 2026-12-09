//! VIEWS.md "Actions", run: an `action` entry is called with the state, the Program and, for a sliced one, its work record,
//! and gives a `Gives` or a `Step` a host reads (leaf `XbeuRt`).

use bench_check::{Checked, UiEntryKind, check_source};
use bench_eval::{Budget, Outcome, Program, Val};

const SOURCE: &str = "bench 1
use view { Node, View, Gives, Step, Edit, edit, el, text }
record Surface { radius: f64 in -500...500 }
record State { n: int }
record Work { next: int = 0, total: f64 = 0.0 }
pub builder Lens { title: String, surface: [Surface] }
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 7) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
pub ui Lens {
  /// Export
  action export(st: State, p: Lens) -> Gives {
    return .text(name: \"lens.csv\", type: \"text/csv\", text: \"n,{st.n}\")
  }
  /// Count
  action count(st: State, p: Lens, w: inout Work) -> Step {
    w.next += 1
    w.total += 0.5
    if w.next < 3 { return .more(progress: (f64(w.next) / 3.0).clamped()) }
    return .finished(gives: .edits(changes: [edit(p.surface[0].radius, w.total.clamped())]))
  }
}
fn st() -> State { return State(n: 7) }
fn work() -> Work { return Work() }
pub let a = Lens().title(\"t\").surface(1.0)
";

fn checked() -> Checked {
    let c = check_source(SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

fn value(p: &mut Program, name: &str) -> Val {
    match p.call(name, vec![]) {
        Ok(Outcome::Value(v)) => v,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_one_call_action_gives_its_file() {
    let c = checked();
    let mut p = Program::build(&c, Budget::default()).unwrap().program;
    let items = p.ui_items();
    let export = items.iter().find(|i| i.entry.name == "export").expect("listed");
    assert_eq!(
        (export.entry.kind, export.label.as_str()),
        (UiEntryKind::Action, "Export")
    );
    let (st, a) = (value(&mut p, "st"), p.program_value("a").cloned().unwrap());
    let (out, work) = p
        .call_action(p.ui_items()[0].root, "export", vec![st, a], Budget::default())
        .unwrap();
    let Outcome::Value(v) = out else { panic!("{out:?}") };
    assert!(
        v.show().contains("lens.csv") && v.show().contains("n,7"),
        "{}",
        v.show()
    );
    assert!(work.is_none(), "a one-call action has no work record");
}

#[test]
fn a_sliced_action_hands_back_its_work_for_the_next_slice() {
    let c = checked();
    let mut p = Program::build(&c, Budget::default()).unwrap().program;
    let (st, a, mut w) = (
        value(&mut p, "st"),
        p.program_value("a").cloned().unwrap(),
        value(&mut p, "work"),
    );
    let mut shown = Vec::new();
    for _ in 0..3 {
        let (out, next) = p
            .call_action(
                p.ui_items()[0].root,
                "count",
                vec![st.clone(), a.clone(), w.clone()],
                Budget::default(),
            )
            .unwrap();
        let Outcome::Value(v) = out else { panic!("{out:?}") };
        shown.push(v.show());
        w = next.expect("the work record comes back");
    }
    assert!(
        shown[0].starts_with("case0(") && shown[1].starts_with("case0("),
        "{shown:?}"
    );
    assert!(shown[2].starts_with("case1(case2("), "{shown:?}");
    assert!(
        shown[2].contains("a.surface[0].radius") && shown[2].contains("1.5"),
        "the work kept across slices reaches the edit: {shown:?}"
    );
}

#[test]
fn a_call_runs_under_the_budget_it_is_given_not_the_programs() {
    let c = checked();
    let mut p = Program::build(&c, Budget::default()).unwrap().program;
    let (st, a) = (value(&mut p, "st"), p.program_value("a").cloned().unwrap());
    let tight = Budget {
        steps: 0,
        ..Budget::default()
    };
    match p.call_action(p.ui_items()[0].root, "export", vec![st.clone(), a.clone()], tight) {
        Err(bench_eval::RunError::Trap(t)) => assert_eq!(t.kind, bench_eval::TrapKind::Steps),
        other => panic!("{other:?}"),
    }
    // the Program's own budget is untouched: the next call under it runs
    assert!(
        p.call_action(p.ui_items()[0].root, "export", vec![st, a], Budget::default())
            .is_ok()
    );
}

#[test]
fn an_action_that_is_not_there_is_named() {
    let c = checked();
    let mut p = Program::build(&c, Budget::default()).unwrap().program;
    assert!(
        p.call_action(p.ui_items()[0].root, "nope", vec![], Budget::default())
            .is_err()
    );
}
