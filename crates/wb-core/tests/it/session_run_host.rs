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

pub(crate) fn click(node: u32) -> Event {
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
fn run_anyway_on_a_program_that_keeps_values_still_notes_what_it_runs_without() {
    let kept = CLOCK.replace("record State { n: int = 0 }", "record State { persist n: int = 0 }");
    let mut s = SessionRun::new().with_host(Place::Artifact, vec![Capability::Date]);
    s.take(&edit(&kept, 1), None);
    s.show_frame(0);
    let node = s.pane_node(PaneAct::RunAnyway).expect("the card");
    assert!(s.pane_event(&click(node)).is_some());
    assert!(s.take_report().is_some(), "held for the store: deferred");
    s.kept_loaded(Some(b"{}"));
    assert!(s.live().is_some());
    let report = s.take_report().expect("the held run's report");
    assert!(report.diags.iter().any(|d| d.code == "WB009"), "{:?}", report.diags);
    // and an edit after it notes nothing again, as without the store
    let again = s.take(&edit(&kept.replace("p.step", "p.step + 1"), 2), None);
    assert!(
        !again.report.diags.iter().any(|d| d.code == "WB009"),
        "{:?}",
        again.report.diags
    );
}

#[test]
fn headless_never_holds_it_notes_what_it_runs_without() {
    let mut s = SessionRun::new().with_host(Place::Headless, vec![Capability::Date]);
    let a = s.take(&job(), None);
    assert_eq!(a.taken, Taken::Opened);
    assert!(a.report.diags.iter().any(|d| d.code == "WB009"), "{:?}", a.report.diags);
}

// ---- review probes (revh87) ----

const PLAIN: &str = "bench 1
use view { Node, View, el, text }
record State { n: int = 0 }
pub builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn init(p: Day) -> State { return State() }
  fn step(st: inout State, p: Day) { st.n += p.step }
}
pub let day = Day()

pub ui Day {
  /// Count
  fn count(st: State, p: Day, v: View) -> Node { return el(.div, .(), [text(\"n {st.n}\")]) }
}
";

fn edit(text: &str, step: u32) -> RunJob {
    RunJob {
        job: step,
        name: "day.bench".into(),
        text: text.into(),
        step,
        base_step: step - 1,
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

#[test]
fn an_edit_that_starts_using_a_denied_capability_is_held() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![Capability::Date]);
    assert_eq!(s.take(&edit(PLAIN, 1), None).taken, Taken::Opened);
    let a = s.take(&edit(CLOCK, 2), None);
    assert!(
        a.report.diags.iter().any(|d| d.code == "WB009"),
        "the edit now uses host.date, which the page lacks: {:?} {:?}",
        a.taken,
        a.report.diags
    );
}

#[test]
fn an_edit_that_stops_using_the_missing_capability_clears_the_card_and_starts_the_run() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![Capability::Date]);
    assert_eq!(s.take(&edit(CLOCK, 1), None).taken, Taken::NoRun);
    s.show_frame(0);
    assert!(s.pane_node(PaneAct::RunAnyway).is_some());
    let a = s.take(&edit(PLAIN, 2), None);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
    s.show_frame(0);
    assert!(s.pane_node(PaneAct::RunAnyway).is_none(), "the card is gone");
}

#[test]
#[ignore = "revh87 timing probe: cost of the gate's second check"]
fn timing_of_the_gates_second_check() {
    for path in [
        "examples/lens-bench-live/lens.bench",
        "examples/fm-synth/fm-synth.bench",
    ] {
        let text = std::fs::read_to_string(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let t = std::time::Instant::now();
        let n = 20;
        for _ in 0..n {
            let ck = bench_check::check(path, &text, &bench_check::MemorySources::new());
            std::hint::black_box(wb_host::uses_of_entry(&ck));
        }
        eprintln!("{path}: {} bytes, {:?} per check+find", text.len(), t.elapsed() / n);
    }
}

#[test]
fn run_anyway_after_a_broken_edit_runs_the_text_the_editor_holds() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![Capability::Date]);
    s.take(&edit(CLOCK, 1), None); // held
    s.take(&edit(&CLOCK.replace("st.n += p.step", "st.n += nope"), 2), None); // does not check: kept
    s.show_frame(0);
    if let Some(node) = s.pane_node(PaneAct::RunAnyway) {
        s.pane_event(&click(node));
    }
    let report = s.take_report();
    assert!(
        s.live().is_none() || report.as_ref().is_some_and(|r| r.step == 2),
        "the run started on the held text (step 1), not the editor's (step 2): {:?}",
        report.map(|r| r.step)
    );
}

#[test]
fn a_held_edit_keeps_the_run_on_its_last_text_and_run_anyway_takes_the_new_one() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![Capability::Date]);
    assert_eq!(s.take(&edit(PLAIN, 1), None).taken, Taken::Opened);
    let a = s.take(&edit(CLOCK, 2), None);
    assert_eq!(a.taken, Taken::Kept, "held like a text that does not check");
    assert!(s.live().is_some(), "the run keeps the last accepted text");
    s.show_frame(0);
    let node = s.pane_node(PaneAct::RunAnyway).expect("the card, though a run is live");
    assert!(s.pane_event(&click(node)).is_some());
    let report = s.take_report().expect("the new text's report");
    assert_eq!(report.step, 2, "Run anyway took the held text");
    s.show_frame(0);
    assert!(s.pane_node(PaneAct::RunAnyway).is_none(), "the card is gone");
}

#[test]
fn a_text_with_errors_drops_the_hold_and_the_next_good_text_is_judged_afresh() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![Capability::Date]);
    s.take(&edit(CLOCK, 1), None);
    s.take(&edit(&CLOCK.replace("st.n += p.step", "st.n += nope"), 2), None);
    s.show_frame(0);
    assert!(
        s.pane_node(PaneAct::RunAnyway).is_none(),
        "no card while the text does not check"
    );
    let a = s.take(&edit(CLOCK, 3), None);
    assert!(
        a.report.diags.iter().any(|d| d.code == "WB009"),
        "held again: {:?}",
        a.report.diags
    );
    s.show_frame(0);
    assert!(s.pane_node(PaneAct::RunAnyway).is_some());
}

#[test]
fn headless_notes_a_used_capability_once_not_on_every_edit() {
    let mut s = SessionRun::new().with_host(Place::Headless, vec![Capability::Date]);
    assert_eq!(s.take(&edit(PLAIN, 1), None).taken, Taken::Opened);
    let first = s.take(&edit(CLOCK, 2), None);
    assert!(
        first.report.diags.iter().any(|d| d.code == "WB009"),
        "{:?}",
        first.report.diags
    );
    let again = s.take(&edit(&CLOCK.replace("p.step", "p.step + 1"), 3), None);
    assert!(
        !again.report.diags.iter().any(|d| d.code == "WB009"),
        "{:?}",
        again.report.diags
    );
}

#[test]
fn a_deny_list_is_trimmed_and_an_unknown_name_refuses_the_run_listing_the_names() {
    let mut s = SessionRun::new();
    s.set_host_words("page", " host.date ");
    assert_eq!(
        s.take(&job(), None).taken,
        Taken::NoRun,
        "the spaces do not hide the denial"
    );
    assert!(s.live().is_none());
    let mut s = SessionRun::new();
    s.set_host_words("page", "host.dat");
    let a = s.take(&job(), None);
    assert_eq!(a.taken, Taken::NoRun);
    assert!(s.live().is_none(), "fails closed");
    let d = a.report.diags.iter().find(|d| d.code == "WB001").expect("a finding");
    assert!(
        d.message.contains("host.dat") && d.message.contains("host.file.save"),
        "{}",
        d.message
    );
    // a later good setting lifts it
    s.set_host_words("page", "");
    assert_eq!(s.take(&job(), None).taken, Taken::Opened);
}
