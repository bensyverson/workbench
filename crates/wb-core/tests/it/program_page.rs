//! `[ui.page]` in the page: a Program run alone lays its views out by its package's `page` entry, as a workbench's
//! `.show` does (the same `PageCell`, the same default arrangement of panes), and the run worker's report carries it.

use wb_abi::PageCell;
use wb_abi::RunJob;
use wb_abi::schema::job_kind;
use wb_core::live::Live;
use wb_core::session_run::{SessionRun, Taken};

/// Three views and a Control with a form, laid out as a row of the first beside a column of the other two and the form.
const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text }

record Poke { value: f64 in 0...1 = 0.5 }
record State { n: int = 0 }
pub builder Probe { title: String = "p" }
pub language Probe {
  fn init(p: Probe) -> State { return State() }
  fn step(st: inout State, p: Probe, poke: [Poke max 4]) { st.n += 1 }
}
pub let probe = Probe()

pub ui Probe {
  control poke = .number(step: 0.5)
  /// Wide
  fn wide(st: State, p: Probe, v: View) -> Node { return el(.div, .(), [text("wide")]) }
  fn high(st: State, p: Probe, v: View) -> Node { return el(.div, .(), [text("high")]) }
  fn low(st: State, p: Probe, v: View) -> Node { return el(.div, .(), [text("low")]) }
  page = .row(items: [(3, .pane(view: wide)), (1, .column(items: [(2, .pane(view: high)), (1, .pane(view: low)), (1, .controls)]))])
}
"#;

const WITHOUT: &str = r#"bench 1
use "view" { Node, View, el, text }

record State { n: int = 0 }
pub builder Probe { title: String = "p" }
pub language Probe {
  fn init(p: Probe) -> State { return State() }
}
pub let probe = Probe()

pub ui Probe {
  fn wide(st: State, p: Probe, v: View) -> Node { return el(.div, .(), [text("wide")]) }
  fn high(st: State, p: Probe, v: View) -> Node { return el(.div, .(), [text("high")]) }
}
"#;

fn pane(n: &str) -> PageCell {
    PageCell::Pane(n.to_owned())
}

fn expected() -> PageCell {
    PageCell::Row(vec![
        (3000, pane("wide")),
        (
            1000,
            PageCell::Column(vec![
                (2000, pane("high")),
                (1000, pane("low")),
                (1000, pane("controls")),
            ]),
        ),
    ])
}

#[test]
fn a_program_with_a_page_entry_has_that_tree() {
    let live = Live::open("probe.bench", SOURCE).expect("opens").expect("has views");
    assert_eq!(live.page(), Some(expected()));
}

#[test]
fn a_program_without_one_has_no_tree() {
    let live = Live::open("probe.bench", WITHOUT).expect("opens").expect("has views");
    assert_eq!(live.page(), None);
}

#[test]
fn the_report_carries_the_tree_of_a_single_program() {
    let mut s = SessionRun::new();
    let job = RunJob {
        job: 1,
        name: "probe.bench".into(),
        text: SOURCE.into(),
        step: 1,
        kind: job_kind::TEXT,
        ..RunJob::default()
    };
    let a = s.take(&job, None);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
    let report = a.report;
    assert_eq!(
        report.views.as_deref(),
        Some(&["wide", "high", "low", "controls"].map(String::from)[..])
    );
    assert_eq!(report.page, Some(expected()));
}
