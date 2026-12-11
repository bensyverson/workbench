//! A package's files edited under a workbench file's run (leaf `9fvyzh`, stage 3 of the package-edits draft): a job that
//! brings other package files is taken in place by the composed run (`Taken::InPlace`, not a new run): the parts of the
//! edited package are built again, the others keep their build, an edit of a `ui` block alone restarts nothing, and the
//! views follow the new files.

use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, Patch, RunFile, RunJob};
use wb_core::session_run::{SessionRun, Taken};

const PADS: &str = r#"bench 1
use view { Node, View, el, text }

record Level { value: f64 in 0...1 }

export builder Pads {
  label: String = "",
}

record State {
  n: int,
  last: f64 = 0.0,
}

pub language Pads {
  fn init(p: Pads) -> State { return State(n: 0) }
  fn step(st: inout State, p: Pads, nudge: [Level max 4]) {
    for l in nudge {
      st.n += 1
      st.last = l.value
    }
  }
  fn text(st: State, p: Pads) -> String { return "{p.label} n={st.n} last={st.last}" }
}

pub ui Pads {
  /// Nudge
  control nudge = .number(look: .slider)

  /// Pad
  fn pad(st: State, p: Pads, v: View) -> Node {
    return el(.div, .(), [text("{st.n}")])
  }
}
"#;

const ENTRY: &str = "bench 1\nuse workbench { Workbench }\nuse pads { Pads }\n\
    let left = Pads().label(\"left\")\nlet right = Pads().label(\"right\")\n\
    pub let w = Workbench()\n  .part(left)\n  .part(right)\n  .clock(.none)\n  .show(.row(items: [(1, left), (1, right), (1, .controls)]))\n";

fn job(n: u32, pads: &str) -> RunJob {
    RunJob {
        job: n,
        name: "pads.bench".into(),
        text: ENTRY.into(),
        step: n,
        kind: job_kind::TEXT,
        files: vec![RunFile {
            pkg: 0,
            path: "pads/pads.bench".into(),
            bytes: pads.into(),
        }],
        ..RunJob::default()
    }
}

fn input(node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind: event::INPUT,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: Vec::new(),
    }
}

fn inputs_of(patches: &[Patch]) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag, .. } | Patch::CreateBefore { id, tag, .. } if tag == "input" => Some(*id),
            _ => None,
        })
        .collect()
}

fn shown_text(patches: &[Patch]) -> String {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A run with the left part nudged once, and the id of its first Control's input.
fn nudged() -> (SessionRun, u32) {
    let mut s = SessionRun::new();
    let a = s.take(&job(1, PADS), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    let node = inputs_of(&s.show(0))[0];
    let t = shown_text(&s.bench_event(&input(node, "0.5")).expect("the workbench answers"));
    assert!(t.contains("left n=1"), "{t}");
    (s, node)
}

#[test]
fn an_edit_of_a_view_alone_is_taken_in_place_and_keeps_every_parts_state() {
    let (mut s, node) = nudged();
    let a = s.take(
        &job(2, &PADS.replace("[text(\"{st.n}\")]", "[text(\"{st.n} hits\")]")),
        None,
    );
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    let after = shown_text(&s.show(0));
    assert!(!after.contains("left n=0"), "the part was not started again: {after}");
    // the Control's input element is the one it was, and the next nudge counts on from 1
    let node = inputs_of(&s.show(0)).first().copied().unwrap_or(node);
    let t = shown_text(&s.bench_event(&input(node, "0.25")).expect("the workbench answers"));
    assert!(t.contains("left n=2"), "{t}");
}

#[test]
fn an_edit_that_changes_the_controls_the_page_shows_is_a_new_run() {
    let (mut s, _) = nudged();
    let a = s.take(
        &job(2, &PADS.replace(".number(look: .slider)", ".number(look: .knob)")),
        None,
    );
    assert_eq!(a.taken, Taken::Restarted, "{:?}", a.report.diags);
}

#[test]
fn an_edit_of_a_packages_code_is_taken_in_place_and_runs_the_new_code() {
    let (mut s, node) = nudged();
    let a = s.take(&job(2, &PADS.replace("st.n += 1", "st.n += 5")), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    assert_eq!(a.report.step, 2);
    let after = shown_text(&s.show(0));
    // a demand part keeps its state on an edit of its package's code (the state record's type is
    // unchanged), as every clock's does: the new `step` runs on it at the edit's stamp, and with no
    // input waiting it counts on from where it was, so no part's text changed and none redraws
    assert!(after.is_empty(), "the parts kept their state: {after}");
    let t = shown_text(&s.bench_event(&input(node, "0.25")).expect("the workbench answers"));
    assert!(t.contains("left n=6"), "the new `step` ran on the kept state: {t}");
}

#[test]
fn a_package_edit_that_does_not_build_is_refused_and_the_run_plays_on() {
    let (mut s, _) = nudged();
    let a = s.take(&job(2, &PADS.replace("st.n += 1", "st.n += oops")), None);
    // the files are not another file's edit that does not check, so the run is asked for a new one, which refuses
    assert_eq!(a.taken, Taken::Refused, "{:?}", a.report.diags);
    // the run still plays the files it has
    let a = s.take(&job(3, &PADS.replace("st.n += 1", "st.n += 2")), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
}
