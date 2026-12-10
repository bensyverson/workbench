//! Refusing up front in the page (bench/HOST.md `[host.refuse-up-front]`): a run whose Program uses an input the place
//! lacks is held, and the Timeline pane lists it with *Run anyway*; the button starts the run. A place that offers
//! everything starts it at once, and headless never holds.

use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, RunJob};
use wb_core::chrome::run_pane::PaneAct;
use wb_core::session_run::{SessionRun, Taken};
use wb_host::{Capability, Place};

const CLOCK: &str = "bench 1
use host { WallTime }
use view { Node, View, el, text }

record State { n: int = 0 }
pub builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn init(p: Day) -> State { return State() }
  fn step(st: inout State, p: Day, w: WallTime = WallTime(epochMs: 0, offsetMinutes: 0)) { st.n += p.step }
}
pub let day = Day()

pub ui Day {
  /// Count
  fn count(st: State, p: Day, v: View) -> Node { return el(.div, .(), [text(\"n {st.n}\")]) }
}
";

fn job() -> RunJob {
    RunJob {
        job: 1,
        name: "day.bench".into(),
        text: CLOCK.into(),
        step: 1,
        base_step: 0,
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

fn click(node: u32) -> Event {
    Event {
        node,
        target: node,
        kind: event::ACTIVATE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: String::new(),
        under: Vec::new(),
    }
}

#[test]
fn a_place_lacking_an_input_holds_the_run_and_lists_it_with_run_anyway() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![Capability::Date]);
    let a = s.take(&job(), None);
    assert_eq!(a.taken, Taken::NoRun);
    assert!(s.live().is_none(), "no run until the person says so");
    assert!(a.report.diags.iter().any(|d| d.code == "WB009"), "{:?}", a.report.diags);
    // the page draws it with the frame that answers the report, though no run exists
    let frame = s.show_frame(0);
    assert!(!frame.patches.is_empty(), "the card is drawn");
    let markup = s.pane_markup();
    assert!(
        markup.contains("Run anyway") && markup.contains("host.date"),
        "{markup}"
    );
    assert!(s.pane_node(PaneAct::RunAnyway).is_some());
}

#[test]
fn run_anyway_starts_the_run() {
    let mut s = SessionRun::new().with_host(Place::Artifact, vec![Capability::Date]);
    s.take(&job(), None);
    s.show_frame(0);
    let node = s.pane_node(PaneAct::RunAnyway).expect("the button");
    assert!(s.pane_event(&click(node)).is_some());
    assert!(s.live().is_some(), "the run started");
    assert!(s.pane_node(PaneAct::RunAnyway).is_none(), "the card is gone");
    let report = s.take_report().expect("the held job's report goes to the editor core");
    assert!(report.views.is_some());
}

#[test]
fn a_place_that_offers_what_the_program_uses_starts_at_once() {
    let mut s = SessionRun::new().with_host(Place::Page, Vec::new());
    assert_eq!(s.take(&job(), None).taken, Taken::Opened);
    assert!(s.live().is_some());
}

#[test]
fn headless_never_holds_it_notes_what_it_runs_without() {
    let mut s = SessionRun::new().with_host(Place::Headless, vec![Capability::Date]);
    let a = s.take(&job(), None);
    assert_eq!(a.taken, Taken::Opened);
    assert!(a.report.diags.iter().any(|d| d.code == "WB009"), "{:?}", a.report.diags);
}
