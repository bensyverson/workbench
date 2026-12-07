//! The timeline (leaf fecTEO): the Run pane's transport and scrubber, and the text at T in the editor. Each test drives
//! both instances' calls as the page relays them: the editor core's `Session` (job out, report in, `at_step`) and the
//! run worker's `SessionRun` (job in, report out, `take_step`), over the FM synth (a tick run) and Lens Bench (demand).

use wb_abi::schema::{event, job_kind, refusal};
use wb_abi::{Event, Frame, Request, RunJob};
use wb_core::chrome::run_pane::PaneAct;
use wb_core::diagnostics::Entry;
use wb_core::session_run::{SessionRun, Taken};
use wb_core::{Session, TIMELINE_DROPPED};

const SYNTH: &str = include_str!("../../../../web/test/fixtures/synth.bench");
const CONTROLS: &str = r#"bench 1
use "view" { Node, Box, View, el, text, col, slider, bind }

record Level { value: f64 in 0...8 = 2.0 }
record State { v: f64 }
pub builder Dev { n: f64 in -2...4 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev, level: [Level max 4]) {
    for l in level { st.v = l.value }
  }
}
pub let dev = Dev().n(0.5)

pub ui Dev {
  control level = .number(step: 0.5)
  /// Readout
  /// The last level played.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("level {st.v:.1} n {p.n:.2}")]) }
  /// Tune
  /// A slider over n.
  fn tune(st: State, p: Dev, v: View) -> Box { return col(.(pad: 4.0), [slider(.(on: bind(p.n)))]) }
}
"#;
const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Both instances of one page.
struct Rig {
    s: Session,
    r: SessionRun,
    now: f64,
}

impl Rig {
    fn open(name: &str, text: &str) -> Rig {
        let mut s = Session::new().with_remote_runs();
        s.init();
        s.load(name, &units(text), 0.0);
        let mut rig = Rig {
            s,
            r: SessionRun::new(),
            now: 0.0,
        };
        let a = rig.settle().expect("a job");
        assert_eq!(a, Taken::Opened);
        rig.r.show(0);
        rig.r.pane_patches();
        rig
    }

    fn text(&self) -> String {
        String::from_utf16(&self.s.text_units()).expect("text")
    }

    /// The job the editor core asks for after its settle timer, if any.
    fn job_due(&mut self) -> Option<RunJob> {
        self.now += 300.0;
        let f = self.s.tick(self.now)?;
        job_of(&f)
    }

    /// The settle: the job goes to the run worker and its report back; what the worker then says (`STEP`) is relayed.
    fn settle(&mut self) -> Option<Taken> {
        let job = self.job_due()?;
        Some(self.answer(&job))
    }

    fn answer(&mut self, job: &RunJob) -> Taken {
        let a = self.r.take(job, None);
        self.s.apply_report(&a.report.encode()).expect("a report");
        self.relay();
        a.taken
    }

    /// Forwards the run worker's `STEP` to the editor core, as the page does. The frame it answers, if any.
    fn relay(&mut self) -> Option<Frame> {
        let (step, moves) = self.r.take_step()?;
        self.s.at_step(step, moves, self.now)
    }

    /// An edit of the Program: `from` becomes `to`, a second on from the last so each is a step of its own.
    fn edit(&mut self, from: &str, to: &str) {
        self.now += 2000.0;
        let t = self.text();
        let at = t.find(from).unwrap_or_else(|| panic!("no `{from}` in the text"));
        self.s.edit(at, at + from.len(), &units(to), self.now).expect("an edit");
    }

    fn play(&mut self, n: usize) {
        for i in 0..=n {
            self.r.frame(1000.0 + i as f64 * 1000.0 / 60.0 + self.now);
        }
        self.r.pane_patches();
        self.relay();
    }

    fn in_force(&self) -> String {
        self.r.live().expect("a run").in_force()
    }

    fn t(&self) -> f64 {
        self.r.live().expect("a run").t()
    }
}

fn event_on(node: u32, kind: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: Vec::new(),
    }
}

fn job_of(f: &Frame) -> Option<RunJob> {
    f.requests.iter().find_map(|r| match r {
        Request::Run { bytes, .. } => Some(RunJob::decode(bytes).expect("a job")),
        _ => None,
    })
}

fn listed(s: &Session) -> Vec<Entry> {
    s.diagnostics()
        .into_iter()
        .filter(|e| e.code == TIMELINE_DROPPED)
        .collect()
}

/// A synth with two edits made at about one and two seconds, played to about three.
fn two_edits() -> Rig {
    let mut rig = Rig::open("synth.bench", SYNTH);
    rig.play(60);
    rig.edit("ratio: f64 = 2.0", "ratio: f64 = 3.0");
    assert_eq!(rig.settle(), Some(Taken::InPlace));
    rig.play(60);
    rig.edit("ratio: f64 = 3.0", "ratio: f64 = 4.0");
    assert_eq!(rig.settle(), Some(Taken::InPlace));
    rig.play(60);
    rig
}

#[test]
fn a_scrub_back_to_before_an_edit_shows_that_edits_earlier_text_in_the_editor_with_that_moments_undo_and_redo() {
    let mut rig = two_edits();
    assert!(rig.text().contains("ratio: f64 = 4.0"));
    let top = rig.t();
    assert!(top > 2.5, "played on: {top}");

    rig.r.seek(0.25);
    let f = rig
        .relay()
        .expect("the run moved to a moment with another text, so the editor hears of it");
    assert!(rig.text().contains("ratio: f64 = 2.0"), "{}", rig.text());
    assert_eq!(
        (f.undo_depth, f.redo_depth),
        (0, 2),
        "nothing to undo before the first edit"
    );
    assert!(f.edit.is_some(), "the editor applies the change to its box");

    rig.r.seek(1.5);
    let f = rig.relay().expect("another text");
    assert!(rig.text().contains("ratio: f64 = 3.0"));
    assert_eq!((f.undo_depth, f.redo_depth), (1, 1));

    // forward again: the held text edits play with the inputs
    rig.r.seek(2.9);
    rig.relay().expect("another text");
    assert!(rig.text().contains("ratio: f64 = 4.0"));
    assert_eq!(rig.s.texts().history().depths(), (2, 0));
}

#[test]
fn an_undo_made_at_a_scrubbed_moment_is_a_new_edit_that_discards_the_later_history() {
    let mut rig = two_edits();
    rig.r.seek(1.5);
    rig.relay().expect("another text");
    let held = rig.r.timeline().expect("a timeline");
    assert!(held.top > held.t + 0.5, "the later history is held: {held:?}");

    rig.now += 2000.0;
    rig.s.undo(rig.now).expect("an undo at that moment");
    assert!(rig.text().contains("ratio: f64 = 2.0"));
    let job = rig.job_due().expect("the undo settles as an edit");
    assert_eq!(rig.answer(&job), Taken::InPlace);
    assert!(
        listed(&rig.s).is_empty(),
        "an undo from the moment shown is no stale write"
    );
    assert!(rig.in_force().contains("ratio: f64 = 2.0"));
    let now = rig.r.timeline().expect("a timeline");
    assert_eq!(now.top, now.t, "the later history is gone");

    rig.play(120);
    assert!(
        rig.in_force().contains("ratio: f64 = 2.0"),
        "the discarded edit is not played again: {}",
        rig.in_force()
    );
    assert!(rig.relay().is_none(), "no moment of another text is reached");
    assert!(rig.text().contains("ratio: f64 = 2.0"));
}

#[test]
fn a_write_asked_before_a_scrub_and_not_in_force_is_dropped_and_listed() {
    let mut rig = two_edits();
    rig.edit("index: f64 = 1.5", "index: f64 = 1.0");
    let job = rig.job_due().expect("a job");
    // the run worker scrubs before the job reaches it
    rig.r.seek(0.25);
    let a = rig.r.take(&job, None);
    assert_eq!(a.taken, Taken::Stale);
    assert_eq!(a.report.refusal, refusal::STALE_TIMELINE);
    assert!(
        !rig.in_force().contains("index: f64 = 1.0"),
        "a dropped write is never in force: {}",
        rig.in_force()
    );
    rig.s.apply_report(&a.report.encode()).expect("a report");
    let entries = listed(&rig.s);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert!(entries[0].message.contains("timeline"), "{}", entries[0].message);
    // the STEP that follows moves the editor to the moment the run is at
    rig.relay().expect("moved");
    assert!(rig.text().contains("ratio: f64 = 2.0"));
    assert!(!rig.text().contains("index: f64 = 1.0"));
    assert_eq!(listed(&rig.s).len(), 1, "listed once");
}

#[test]
fn a_move_heard_while_a_job_is_out_or_typing_waits_drops_and_lists_it_and_makes_no_job() {
    let mut rig = two_edits();
    rig.edit("index: f64 = 1.5", "index: f64 = 1.0");
    // typing not yet settled when the move arrives
    rig.r.seek(0.25);
    let f = rig.relay().expect("moved");
    assert!(job_of(&f).is_none(), "the run already holds that text: no job");
    assert_eq!(listed(&rig.s).len(), 1);
    assert!(rig.job_due().is_none(), "the settle is gone with the typing");
    assert!(!rig.text().contains("index: f64 = 1.0"));
}

#[test]
fn a_scrub_that_crosses_no_text_edit_still_drops_the_write_asked_before_it() {
    let mut rig = Rig::open("synth.bench", SYNTH);
    rig.play(60);
    rig.edit("ratio: f64 = 2.0", "ratio: f64 = 3.0");
    let job = rig.job_due().expect("a job");
    rig.r.seek(0.5);
    let a = rig.r.take(&job, None);
    assert_eq!(a.taken, Taken::Stale, "base text and run agree, but the timeline moved");
    assert!(!rig.in_force().contains("ratio: f64 = 3.0"));
}

#[test]
fn a_job_made_after_the_editor_heard_of_the_move_is_taken() {
    let mut rig = two_edits();
    rig.r.seek(1.5);
    rig.relay().expect("moved");
    rig.edit("index: f64 = 1.5", "index: f64 = 1.0");
    let job = rig.job_due().expect("a job");
    assert_eq!(rig.answer(&job), Taken::InPlace);
    assert!(rig.in_force().contains("index: f64 = 1.0"));
    assert!(
        rig.in_force().contains("ratio: f64 = 3.0"),
        "on the text at that moment"
    );
    assert!(listed(&rig.s).is_empty());
}

#[test]
fn an_edit_that_the_run_cannot_take_in_place_keeps_the_later_history() {
    let mut rig = two_edits();
    rig.r.seek(1.5);
    rig.relay().expect("moved");
    let before = rig.r.timeline().expect("a timeline");
    rig.edit("fn step", "fn stepx");
    let job = rig.job_due().expect("a job");
    assert_ne!(rig.answer(&job), Taken::InPlace, "the text does not build");
    let after = rig.r.timeline().expect("a timeline");
    assert_eq!((after.t, after.top), (before.t, before.top), "nothing moved");
}

#[test]
fn a_step_naming_a_step_the_editor_no_longer_holds_moves_nothing_but_the_count() {
    let mut rig = two_edits();
    let text = rig.text();
    assert!(rig.s.at_step(9999, 5, rig.now).is_some());
    assert_eq!(rig.text(), text, "no text moved");
    rig.now += 2000.0;
    let at = rig.text().find("ratio: f64 = 4.0").expect("ratio");
    rig.s.edit(at, at, &units(" "), rig.now).expect("typed");
    let job = rig.job_due().expect("a job");
    assert_eq!(
        (job.moves, job.base_step),
        (5, 9999),
        "later jobs follow the run, not behind it"
    );
}

#[test]
fn pause_step_and_resume_move_the_run_and_the_pane_says_where_it_is() {
    let mut rig = Rig::open("synth.bench", SYNTH);
    rig.play(30);
    let pane = rig.r.pane_markup();
    for want in ["Pause", "Step", "Resume", "type=\"range\"", "data-wb-keys=\"slider\""] {
        assert!(pane.contains(want), "{want} in {pane}");
    }
    let t0 = rig.t();
    let ev = |act: PaneAct, rig: &Rig| event_on(rig.r.pane_node(act).expect("the pane has it"), event::ACTIVATE, "");
    let e = ev(PaneAct::Pause, &rig);
    assert!(rig.r.pane_event(&e).is_some());
    assert!(rig.r.live().expect("a run").paused());
    assert!(!rig.r.wants_frames(), "a paused run asks for no frames");
    let e = ev(PaneAct::Step, &rig);
    rig.r.pane_event(&e).expect("a step");
    assert!(rig.t() > t0, "one instant ran");
    let e = ev(PaneAct::Resume, &rig);
    rig.r.pane_event(&e).expect("a resume");
    assert!(!rig.r.live().expect("a run").paused());
    assert!(rig.r.wants_frames());
}

#[test]
fn the_scrubber_range_is_the_later_historys_end_else_t_and_a_move_of_it_seeks() {
    let mut rig = two_edits();
    let tl = rig.r.timeline().expect("a timeline");
    assert_eq!(tl.top, tl.t, "no later history: the top is T");
    let slider = rig.r.pane_node(PaneAct::Seek).expect("a scrubber");
    let ev = event_on(slider, event::INPUT, "500");
    rig.r.pane_event(&ev).expect("a seek");
    let moved = rig.r.timeline().expect("a timeline");
    assert!((moved.t - 0.5).abs() < 1e-9, "{moved:?}");
    assert!(
        (moved.top - tl.top).abs() < 1e-9,
        "the top is the later history's end: {moved:?}"
    );
    assert!(rig.r.pane_markup().contains("max=\"3"), "{}", rig.r.pane_markup());
    rig.relay().expect("another text");
    assert!(rig.text().contains("ratio: f64 = 2.0"));
}

/// A tick run with a number Control and a bound slider (the Controls fixture of `live_controls`, on a tick clock).
fn controlled() -> wb_core::live::Live {
    let src = CONTROLS.replace(".demand", ".tick(seconds: 0.125)");
    wb_core::live::Live::open("dev.bench", &src)
        .expect("opens")
        .expect("has views")
}

fn range_of_view(live: &mut wb_core::live::Live, name: &str) -> u32 {
    let i = live.views().iter().position(|v| v.name == name).expect(name);
    live.show(i)
        .iter()
        .find_map(|p| match p {
            wb_abi::Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .expect("a range")
}

#[test]
fn a_control_input_made_at_a_scrubbed_moment_discards_the_later_history() {
    let mut live = controlled();
    let range = range_of_view(&mut live, "controls");
    for _ in 0..40 {
        live.frame(0.05);
    }
    live.seek(wb_run::Seconds::from_f64(0.25).expect("seconds"));
    let held = live.timeline().expect("a timeline");
    assert!(held.top > held.t + 0.5 && live.holds_later(), "{held:?}");
    live.event(&event_on(range, event::INPUT, "6"));
    live.event(&event_on(range, event::CHANGE_VALUE, "6"));
    assert!(
        !live.holds_later(),
        "the Control's input took the later history with it"
    );
    let now = live.timeline().expect("a timeline");
    assert_eq!(now.top, now.t);
}

#[test]
fn a_bind_preview_in_flight_is_taken_back_by_a_seek_so_none_stays_in_force() {
    let mut live = controlled();
    let base = live.in_force();
    for _ in 0..30 {
        live.frame(0.05);
    }
    let slider = range_of_view(&mut live, "tune");
    live.event(&event_on(slider, event::INPUT, "1.5"));
    live.frame(0.02);
    live.seek(wb_run::Seconds::from_f64(0.25).expect("seconds"));
    assert_eq!(
        live.in_force(),
        base,
        "the preview no write took is out of force at the moment the seek leaves"
    );
}

#[test]
fn a_run_on_the_demand_clock_shows_no_transport_and_sends_no_step() {
    let mut rig = Rig::open("lens.bench", LENS);
    assert!(rig.r.timeline().is_none());
    let pane = rig.r.pane_markup();
    for gone in ["Pause", "Step", "Resume", "range"] {
        assert!(!pane.contains(gone), "{gone} in {pane}");
    }
    assert!(pane.to_lowercase().contains("no timeline"), "{pane}");
    assert!(rig.r.take_step().is_none());
    rig.r.seek(1.0);
    assert!(
        rig.r.take_step().is_none(),
        "a run with no timeline has nothing to scrub"
    );
}

#[test]
fn the_status_line_says_t_in_seconds_and_when_the_run_is_paused() {
    let mut rig = Rig::open("synth.bench", SYNTH);
    rig.play(60);
    let said = rig.r.status_markup();
    assert!(said.contains("T 1."), "{said}");
    assert!(!said.contains("after") && !said.contains("paused"), "{said}");
    assert!(
        rig.r.pane_patches().is_empty(),
        "nothing changed, so nothing is patched"
    );
    rig.r.pause();
    rig.r.seek(0.5);
    rig.r.pane_patches();
    let said = rig.r.status_markup();
    assert!(said.contains("T 0.50 s (paused)"), "{said}");
}

#[test]
fn a_run_with_no_timeline_says_after_n_inputs_and_has_no_transport_or_scrubber() {
    let mut rig = Rig::open("lens.bench", LENS);
    rig.r.pane_patches();
    let said = rig.r.status_markup();
    assert!(said.contains("after 0 inputs"), "{said}");
    assert!(!said.contains("T "), "{said}");
    let pane = rig.r.pane_markup();
    for gone in ["Pause", "Step", "Resume", "range", "scrub"] {
        assert!(!pane.contains(gone), "{gone} in {pane}");
    }
    // no run: the half is empty
    let mut none = SessionRun::new();
    assert!(none.pane_patches().is_empty());
    assert_eq!(none.status_markup(), "");
}

#[test]
fn a_recovery_and_a_new_file_take_no_stale_check() {
    let mut rig = two_edits();
    let mut j = RunJob {
        job: 99,
        name: "synth.bench".into(),
        text: rig.text(),
        step: 7,
        base_step: 123,
        moves: 55,
        kind: job_kind::OPEN,
        ..RunJob::default()
    };
    assert_ne!(
        rig.r.take(&j, None).taken,
        Taken::Stale,
        "a job that opens a file is not a write on the timeline"
    );
    j.kind = job_kind::RECOVER;
    assert_ne!(rig.r.take(&j, None).taken, Taken::Stale);
}

// Review rev63a: a step id sent to the run is stable, and a STEP never leaves the move count behind.

#[test]
fn a_step_sent_to_the_run_keeps_its_id_when_typing_goes_on_so_a_scrub_back_finds_it() {
    let mut rig = Rig::open("synth.bench", SYNTH);
    rig.play(60);
    let at = rig.text().find("ratio: f64 = 2.0").expect("ratio") + "ratio: f64 = 2.0".len();
    rig.now += 2000.0;
    rig.s.edit(at, at, &units("5"), rig.now).expect("typed");
    assert_eq!(rig.settle(), Some(Taken::InPlace));
    rig.play(60);
    rig.now += 100.0;
    rig.s.edit(at + 1, at + 1, &units("6"), rig.now).expect("typed");
    assert_eq!(rig.settle(), Some(Taken::InPlace));
    rig.play(60);
    assert_eq!(
        rig.s.texts().history().depths().0,
        2,
        "a settled step is closed: the next typing is a group of its own"
    );
    rig.r.seek(1.5);
    let (step, moves) = rig.r.take_step().expect("the run announces the move");
    assert!(
        rig.s.at_step(step, moves, rig.now).is_some(),
        "the editor core follows the run to step {step}"
    );
    rig.now += 2000.0;
    rig.s.edit(at, at, &units("7"), rig.now).expect("typed");
    let job = rig.job_due().expect("a job");
    assert_ne!(
        rig.r.take(&job, None).taken,
        Taken::Stale,
        "a later job is taken, not stale for good"
    );
}

#[test]
fn a_move_heard_through_an_export_with_no_clock_keeps_the_last_time_heard() {
    let mut rig = two_edits();
    rig.r.seek(1.5);
    let (step, moves) = rig.r.take_step().expect("a move");
    rig.s.at_step(step, moves, 0.0).expect("followed");
    assert!(
        rig.s.texts().model().last_edit > 0.0,
        "the history's replay is framed at the last time heard"
    );
}

#[test]
fn the_undo_and_redo_buttons_refuse_while_a_composition_is_open_as_the_keys_do() {
    let mut rig = two_edits();
    let text = rig.text();
    let undo = rig.s.pane_node("undo").expect("the Undo button");
    rig.s.compose(true, rig.now);
    rig.s.event(undo, wb_abi::schema::event::CLICK, 0, rig.now);
    assert_eq!(rig.text(), text);
    rig.s.compose(false, rig.now);
    rig.s.event(undo, wb_abi::schema::event::CLICK, 0, rig.now);
    assert_ne!(rig.text(), text, "once the composition ends the button works");
}
