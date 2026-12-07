//! The run worker's session (leaf uE2G9V): one run across settles, all or none. Each test quotes the kit/core rule it
//! holds (kit/core/README.md, "Invariants"), over an FM-shaped tick Program with a view and over Lens Bench (demand, no
//! frames).

use wb_abi::schema::{job_kind, severity};
use wb_abi::{Patch, RunFile, RunJob};
use wb_core::session_run::{RESTARTED, SessionRun, Taken};

const LENS: &str = include_str!("../../../../examples/lens-bench-live/lens.bench");

/// The FM synth of wb-run's parity fixtures (a tick Program of 16-sample blocks) with a view of its block count.
const SYNTH: &str = r#"bench 1
use "view" { Node, View, el, text }

record State { n: int = 0, phase: f64 = 0.0, peak: f64 = 0.0 }
pub builder Synth { ratio: f64 = 2.0, index: f64 = 1.5 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Synth) -> State { return State() }
  fn step(st: inout State, p: Synth, t: Time) {
    var ph = st.phase
    for _ in 0..<16 {
      let s = sin(ph + sin(ph * p.ratio) * p.index)
      if s > st.peak { st.peak = s }
      ph += 0.05
    }
    st.phase = ph
    st.n += 1
  }
}
pub let synth = Synth()

pub ui Synth {
  /// Meter
  /// The block count.
  fn meter(st: State, p: Synth, v: View) -> Node { return el(.div, .(), [text("block {st.n} ratio {p.ratio:.2}")]) }
}
"#;

fn job(n: u32, name: &str, text: &str) -> RunJob {
    RunJob {
        job: n,
        name: name.into(),
        text: text.into(),
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

/// The text nodes the patches set, joined.
fn texts(patches: &[Patch]) -> String {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// The block count the meter shows in `patches` (the last it set).
fn block(patches: &[Patch]) -> u32 {
    let t = texts(patches);
    let at = t.rfind("block ").unwrap_or_else(|| panic!("no meter in {t}"));
    t[at + 6..]
        .split(' ')
        .next()
        .and_then(|n| n.parse().ok())
        .expect("a count")
}

/// Plays `n` display frames of 1/60 s (the first one sets the wall clock), and answers the block count shown then.
fn play(s: &mut SessionRun, n: usize) -> u32 {
    for i in 0..=n {
        s.frame(1000.0 + i as f64 * 1000.0 / 60.0);
    }
    now(s)
}

/// The block count a fresh drawing of the first view shows.
fn now(s: &mut SessionRun) -> u32 {
    block(&s.live_mut().expect("a run").show(0))
}

fn opened_synth() -> SessionRun {
    let mut s = SessionRun::new();
    let a = s.take(&job(1, "synth.bench", SYNTH), None);
    assert_eq!(a.taken, Taken::Opened);
    let shown = s.show(0);
    assert_eq!(block(&shown), 0, "{}", texts(&shown));
    s
}

/// The run's T, in seconds.
fn t(s: &SessionRun) -> f64 {
    s.live().expect("a run").t()
}

#[test]
fn the_run_lives_until_the_next_text_it_cannot_take_as_an_edit_an_edit_in_place_keeps_its_timeline() {
    let mut s = opened_synth();
    assert!(s.wants_frames(), "a clocked run that plays asks for frames");
    play(&mut s, 60);
    let before = t(&s);
    assert!(before > 0.9, "a second of play: {before}");
    // a new default changes the build's content key, so init runs again on it, at the rebuild's stamp (kit/run,
    // "Rebuilds land between instants"): the run, its T and its log go on
    let edited = SYNTH.replace("ratio: f64 = 2.0", "ratio: f64 = 3.0");
    let a = s.take(&job(2, "synth.bench", &edited), None);
    assert_eq!(a.taken, Taken::InPlace);
    assert_eq!(a.report.step, 2, "the report names the step the run is at");
    assert!(a.report.diags.iter().all(|d| d.code != RESTARTED));
    let shown = s.show(0);
    assert!(
        !shown.iter().any(|p| matches!(p, Patch::Clear { .. })),
        "a kept run's views are patched, not drawn afresh"
    );
    assert!(
        texts(&shown).contains("ratio 3.00"),
        "the edit is in force: {}",
        texts(&shown)
    );
    assert!(t(&s) >= before, "the timeline goes on: {} vs {before}", t(&s));
    play(&mut s, 30);
    assert!(t(&s) > before + 0.4, "and plays on");
}

#[test]
fn a_text_the_run_cannot_take_in_place_starts_a_new_run_and_the_page_says_that_the_timeline_restarted() {
    let mut s = opened_synth();
    let before = play(&mut s, 60);
    // a renamed view: the run's views are not the ones it offered, so it cannot take the text in place
    let renamed = SYNTH.replace("fn meter(", "fn gauge(");
    let a = s.take(&job(2, "synth.bench", &renamed), None);
    assert_eq!(a.taken, Taken::Restarted);
    let note = a.report.diags.iter().find(|d| d.code == RESTARTED).expect("the note");
    assert_eq!(note.severity, severity::WARNING);
    assert!(note.message.contains("timeline restarted"), "{}", note.message);
    assert!(
        s.show(0).iter().any(|p| matches!(p, Patch::Clear { .. })),
        "a new run's views are drawn afresh"
    );
    assert!(now(&mut s) < before, "a new run starts from its init");
    assert_eq!(t(&s), 0.0, "on a new timeline");
}

#[test]
fn a_text_that_does_not_build_keeps_the_run_and_the_text_it_had() {
    let mut s = opened_synth();
    let before = play(&mut s, 60);
    let broken = SYNTH.replace("st.n += 1", "st.n += \"one\"");
    let a = s.take(&job(2, "synth.bench", &broken), None);
    assert_eq!(a.taken, Taken::Kept);
    assert!(a.report.diags.iter().any(|d| d.severity == severity::ERROR));
    assert_eq!(a.report.step, 1, "the run stays at the step it was at");
    let after = now(&mut s);
    assert!(after >= before, "nothing moved: {after} vs {before}");
    assert!(s.wants_frames(), "and it plays on");
}

#[test]
fn another_file_that_does_not_build_does_not_keep_the_last_files_run() {
    // "a text that does not build keeps the run" holds for an edit of the run's own file; another file loaded in its place
    // is not that run's text, so its run ends and plays nothing more (review rev62d, finding 4, from the worker's side)
    let mut s = opened_synth();
    play(&mut s, 10);
    let a = s.take(&job(2, "other.bench", "bench 1\nfn ("), None);
    assert!(a.report.diags.iter().any(|d| d.severity == severity::ERROR));
    assert!(s.live().is_none(), "the last file's run is gone");
    assert!(!s.wants_frames(), "and asks for no frames");
}

#[test]
fn new_package_code_always_takes_a_new_run() {
    let mut s = opened_synth();
    play(&mut s, 60);
    let mut j = job(2, "synth.bench", SYNTH);
    j.files = vec![RunFile {
        path: "pkg/a.bench".into(),
        text: "bench 1\n".into(),
    }];
    let a = s.take(&j, None);
    assert_eq!(a.taken, Taken::Restarted);
    assert!(a.report.diags.iter().any(|d| d.code == RESTARTED));
    assert_eq!(now(&mut s), 0);
}

#[test]
fn a_newly_written_texts_part_that_could_not_start_in_a_new_run_is_refused_with_nothing_moved() {
    let mut s = opened_synth();
    let before = play(&mut s, 60);
    // init traps (an index past the end) and the view is renamed, so the text must go to a new run, which refuses it
    let trapping = SYNTH
        .replace("fn meter(", "fn gauge(")
        .replace("return State() }", "let xs: [int] = []\n return State(n: xs[3]) }");
    let a = s.take(&job(2, "synth.bench", &trapping), None);
    assert_eq!(a.taken, Taken::Refused);
    assert_eq!(a.report.step, 1);
    assert!(
        a.report
            .diags
            .iter()
            .any(|d| d.code == wb_core::live::OPEN_FAILED && d.message.contains("nothing moved")),
        "{:?}",
        a.report.diags
    );
    assert!(now(&mut s) >= before, "the run it had plays on");
}

#[test]
fn lens_bench_each_edit_is_in_force_with_no_frames() {
    let mut s = SessionRun::new();
    assert_eq!(s.take(&job(1, "lens.bench", LENS), None).taken, Taken::Opened);
    let first = s.show(0);
    assert!(!s.wants_frames(), "a demand Program at rest costs no frames");
    let edited = LENS.replace(".surface(radius: 61.5,", ".surface(radius: 70.0,");
    assert_ne!(edited, LENS);
    let a = s.take(&job(2, "lens.bench", &edited), None);
    assert_eq!(a.taken, Taken::InPlace);
    assert!(!s.wants_frames());
    assert!(
        s.live().expect("a run").in_force().contains("radius: 70.0,"),
        "the edit is in force"
    );
    let after = s.live_mut().expect("a run").show(0);
    assert_ne!(after, first, "the cross-section shows the edit");
}

#[test]
fn a_file_with_no_live_program_has_no_run_and_a_function_still_runs() {
    let mut s = SessionRun::new();
    let mut j = job(1, "a.bench", "bench 1\nfn n() -> int { return 42 }\n");
    j.function = Some("n".into());
    let a = s.take(&j, None);
    assert_eq!(a.taken, Taken::NoRun);
    assert_eq!(a.report.outcome, wb_abi::RunOutcome::Value("42".into()));
    assert!(!s.wants_frames());
}

#[test]
fn pause_stops_the_frames_and_step_runs_one_instant() {
    let mut s = opened_synth();
    play(&mut s, 30);
    s.pause();
    assert!(!s.wants_frames(), "a paused run asks for no frames");
    let held = play(&mut s, 30);
    s.step_once();
    let stepped = now(&mut s);
    assert_eq!(stepped, held + 1, "a step runs the next instant");
    s.resume();
    assert!(s.wants_frames());
}

/// The id of the first canvas the patches make.
fn canvas_of(patches: &[Patch]) -> Option<u32> {
    patches.iter().find_map(|p| match p {
        Patch::Create { id, tag, .. } | Patch::CreateBefore { id, tag, .. } if tag == "canvas" => Some(*id),
        _ => None,
    })
}

#[test]
fn an_edit_taken_in_place_never_leaves_the_old_picture_on_a_canvas_the_view_gets_new_ones() {
    const FIELDS: &str = include_str!("../../../../examples/fields-live/fields.bench");
    let mut s = SessionRun::new();
    assert_eq!(s.take(&job(1, "fields.bench", FIELDS), None).taken, Taken::Opened);
    let old = canvas_of(&s.show(0)).expect("a canvas");
    let live = s.live_mut().expect("a run");
    let sized = wb_abi::Event {
        node: old,
        target: old,
        kind: wb_abi::schema::event::RESIZE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 400.0,
        box_h: 300.0,
        value: String::new(),
        under: vec![],
    };
    live.event(&sized);
    assert!(!live.take_gpu().is_empty(), "the canvas is drawn");
    // the surface's program changes with the edit: the canvas that holds the old picture must go
    let edited = FIELDS.replacen(
        "fn grid(q: vec2f) -> vec4f {",
        "fn grid(q: vec2f) -> vec4f {\n  let unused = 1.0",
        1,
    );
    assert_ne!(edited, FIELDS);
    assert_eq!(s.take(&job(2, "fields.bench", &edited), None).taken, Taken::InPlace);
    let shown = s.show(0);
    let cleared = shown
        .iter()
        .position(|p| matches!(p, Patch::Clear { .. }))
        .expect("the old canvas goes");
    assert!(
        canvas_of(&shown[cleared..]).is_some(),
        "a new canvas element is made after it (its id may be reused)"
    );
    let asked = s.live_mut().expect("a run").take_gpu();
    assert!(
        !asked.iter().any(|r| matches!(r, wb_abi::Request::GpuDraw { .. })),
        "nothing is drawn before the new canvas has a size: {asked:?}"
    );
}

/// The log the editor core keeps: each tail cuts it, then adds.
fn absorb(s: &mut SessionRun, kept: &mut Vec<wb_abi::LogEntry>) {
    if let Some(tail) = s.take_log_tail() {
        kept.truncate(tail.cut_to as usize);
        kept.extend(tail.entries);
    }
}

#[test]
fn a_watchdogs_loss_is_recovered_by_a_fresh_worker_replaying_the_log_the_editor_core_kept_in_slices() {
    let mut s = opened_synth();
    let mut kept = Vec::new();
    absorb(&mut s, &mut kept);
    assert_eq!(kept.len(), 1, "a new run's log starts with the text it opened on");
    play(&mut s, 60);
    absorb(&mut s, &mut kept);
    let edited = SYNTH.replace("ratio: f64 = 2.0", "ratio: f64 = 3.0");
    assert_eq!(s.take(&job(2, "synth.bench", &edited), None).taken, Taken::InPlace);
    absorb(&mut s, &mut kept);
    play(&mut s, 60);
    absorb(&mut s, &mut kept);
    let rebuild = kept
        .iter()
        .find(|e| e.value.contains("\"edit\""))
        .expect("a rebuild entry");
    assert!(
        rebuild.value.len() < 200,
        "a rebuild entry is an edit, not the whole text: {}",
        rebuild.value
    );
    let (t_was, shown_was) = (t(&s), now(&mut s));

    let mut fresh = SessionRun::new();
    let mut j = job(9, "synth.bench", &edited);
    j.kind = job_kind::RECOVER;
    j.log = wb_abi::LogTail {
        cut_to: 0,
        entries: kept.clone(),
    };
    let a = fresh.take(&j, None);
    assert_eq!(a.taken, Taken::Recovered);
    assert!(fresh.has_more(), "a long log replays in slices");
    let mut slices = 0;
    while fresh.has_more() {
        fresh.continue_work();
        slices += 1;
        assert!(slices < 1000, "the replay ends");
    }
    assert_eq!(t(&fresh), t_was, "the replay reaches the moment the log does");
    assert_eq!(now(&mut fresh), shown_was);
    assert!(
        texts(&fresh.live_mut().expect("a run").show(0)).contains("ratio 3.00"),
        "with the edit in force"
    );
    let mut again = Vec::new();
    absorb(&mut fresh, &mut again);
    assert!(again.is_empty(), "the editor core already holds what was replayed");
}

// Review rev62e: red probes for findings not yet fixed. Each is ignored with the finding it shows.

/// A recovery job as the editor core builds it (`Session::run_lost`): the text in force, and the log it kept.
fn recovery(n: u32, text: &str, kept: &[wb_abi::LogEntry]) -> RunJob {
    let mut j = job(n, "synth.bench", text);
    j.kind = job_kind::RECOVER;
    j.log = wb_abi::LogTail {
        cut_to: 0,
        entries: kept.to_vec(),
    };
    j
}

/// A synth played long enough that its log spans several slices, and the log the editor core holds of it.
fn long_log() -> (SessionRun, Vec<wb_abi::LogEntry>) {
    let mut s = opened_synth();
    let mut kept = Vec::new();
    absorb(&mut s, &mut kept);
    play(&mut s, 2000);
    absorb(&mut s, &mut kept);
    assert!(kept.len() > 3 * wb_core::session_run::SLICE, "{}", kept.len());
    (s, kept)
}

#[test]
#[ignore = "red probe rev62e-1: a recovery ignores the job's text when the log has a start, so the run plays a text older than the editor's (the job the watchdog lost never reached the log), and nothing says so"]
fn red_probe_a_recovered_run_plays_the_text_the_editor_core_holds() {
    let mut s = opened_synth();
    let mut kept = Vec::new();
    absorb(&mut s, &mut kept);
    play(&mut s, 30);
    absorb(&mut s, &mut kept);
    // the editor core settled a newer text; the worker hung in it, so its rebuild is not in the kept log
    let newer = SYNTH.replace("ratio: f64 = 2.0", "ratio: f64 = 3.0");
    let mut fresh = SessionRun::new();
    let a = fresh.take(&recovery(9, &newer, &kept), None);
    assert_eq!(a.taken, Taken::Recovered);
    while fresh.has_more() {
        fresh.continue_work();
    }
    assert_eq!(fresh.live().expect("a run").in_force(), newer);
}

#[test]
#[ignore = "red probe rev62e-2: an input logged between a recovery's slices cuts the editor core's log to the replayed prefix, so the unreplayed entries are lost from the kept log"]
fn red_probe_an_input_between_replay_slices_does_not_cut_the_kept_log() {
    let (_, kept) = long_log();
    let mut fresh = SessionRun::new();
    assert_eq!(fresh.take(&recovery(9, SYNTH, &kept), None).taken, Taken::Recovered);
    fresh.continue_work();
    assert!(fresh.has_more());
    let live = fresh.live_mut().expect("a run");
    let at = live.t();
    let edited = SYNTH.replace("ratio: f64 = 2.0", "ratio: f64 = 3.0");
    let input = wb_run::Input::rebuild(
        wb_run::Seconds::parse(&format!("{}/1", at.ceil() as i64 + 1)).expect("a time"),
        &edited,
    );
    live.replay(&[input]).expect("taken");
    let tail = fresh.take_log_tail().expect("the new input is a tail");
    assert!(
        tail.cut_to as usize >= kept.len(),
        "the tail cuts the kept log of {} entries to {}",
        kept.len(),
        tail.cut_to
    );
}

#[test]
#[ignore = "red probe rev62e-3: a job that arrives between a recovery's slices replays all that is left in the one call, which the 10 s watchdog times as one"]
fn red_probe_a_job_during_a_replay_is_bounded_by_a_slice() {
    let (_, kept) = long_log();
    let mut fresh = SessionRun::new();
    assert_eq!(fresh.take(&recovery(9, SYNTH, &kept), None).taken, Taken::Recovered);
    fresh.continue_work();
    let edited = SYNTH.replace("ratio: f64 = 2.0", "ratio: f64 = 3.0");
    fresh.take(&job(10, "synth.bench", &edited), None);
    assert!(fresh.has_more(), "the rest of the replay waits for its own slices");
}

#[test]
#[ignore = "red probe rev62e-4: a text that does not build answers no views, so a new run the editor core dropped as stale (its report) is never named to it"]
fn red_probe_a_kept_answer_names_the_views_of_a_run_the_core_has_not_been_told_of() {
    let mut s = opened_synth();
    let renamed = SYNTH.replace("fn meter(", "fn gauge(");
    assert_eq!(s.take(&job(2, "synth.bench", &renamed), None).taken, Taken::Restarted);
    // the core dropped job 2's report (stale); the next text does not build
    let broken = renamed.replace("st.n += 1", "st.n += \"one\"");
    let a = s.take(&job(3, "synth.bench", &broken), None);
    assert_eq!(a.taken, Taken::Kept);
    assert!(a.report.views.is_some(), "the views of the run that plays");
}
