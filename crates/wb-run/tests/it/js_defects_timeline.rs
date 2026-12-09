//! Probes of leaf 34EPQi: the JS page's timeline defects that live in the run's record and replay, asked of the
//! Rust run (AsQChD, EWZCld, 2dmv0F, yH75P6). A passing one stays as a regression test; a red one is `red_probe_*`.

use crate::common::{checked, json, s};
use crate::rebuild::{TICK, source, start, text};
use wb_run::{Driver, Input, Pacing, Run, RunOptions, Seconds, replay, replay_source};

fn add(t: Seconds, n: i64) -> Input {
    Input::event(t, "add", json(&format!(r#"{{"n": {n}}}"#)))
}

/// AsQChD: a record taken after an input was logged and before any instant ran replays.
#[test]
fn a_record_taken_before_the_first_instant_replays() {
    let src = source(&text(TICK, 1, "0...100"));
    let mut run = start(&src, s(1, 2));
    run.input(add(s(1, 2), 2)).unwrap();
    let rec = run.record();
    assert!(rec.hashes.is_empty(), "no instant has run");
    let r = replay_source(&src, &rec, RunOptions::default()).unwrap();
    assert_eq!(r.diverged.as_ref().map(|e| e.message.clone()), None);
}

/// AsQChD, as a kept timeline sees it: a rewind to the start with the later history kept, then a record.
#[test]
fn a_record_taken_after_a_rewind_to_the_start_keeping_history_replays() {
    let src = source(&text(TICK, 1, "0...100"));
    let mut run = start(&src, s(1, 2));
    run.input(add(s(1, 2), 2)).unwrap();
    run.run_until(s(1, 1)).unwrap();
    run.rewind(Seconds::ZERO, wb_run::Later::Keep).unwrap();
    let r = replay_source(&src, &run.record(), RunOptions::default()).unwrap();
    assert_eq!(r.diverged.as_ref().map(|e| e.message.clone()), None);
}

const GAIN_IN_STATE: &str = r#"
let gain = param(1, in: 0...9)
pub builder B { x: int = 0 }
record State { total: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.total += gain.value }
}
pub let b = B()
"#;

const GAIN_IN_TEXT_ONLY: &str = r#"
let gain = param(1, in: 0...9)
pub builder B { x: int = 0 }
record State { total: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.total += 1 }
  fn text(st: State, p: B) -> String { return "{gain.value}" }
}
pub let b = B()
"#;

fn with_default(src: &str, n: i64) -> String {
    src.replace("param(1, in", &format!("param({n}, in"))
}

/// EWZCld: a replay on a program whose param default differs answers diverged when the param reaches the state.
#[test]
fn a_replay_on_a_different_param_default_diverges_when_the_state_reads_it() {
    let mut run = Run::start(checked(&with_default(GAIN_IN_STATE, 3)), "b", RunOptions::default()).unwrap();
    run.run_until(s(1, 1)).unwrap();
    let r = replay(checked(GAIN_IN_STATE), &run.record(), RunOptions::default()).unwrap();
    assert_eq!(r.diverged.as_ref().map(|e| e.code), Some("N005"));
}

/// EWZCld: a param only a `text` hook reads leaves the state alone, so a replay on another default is not seen.
/// Whether a record should carry the params is a record-format question; the issue only says the replay is wrong.
#[test]
#[ignore = "red probe for 34EPQi: EWZCld, a replay on another param default answers ok when only a hook outside the state reads it"]
fn red_probe_a_replay_on_a_different_param_default_diverges_though_no_state_reads_it() {
    let mut run = Run::start(checked(&with_default(GAIN_IN_TEXT_ONLY, 3)), "b", RunOptions::default()).unwrap();
    run.run_until(s(1, 1)).unwrap();
    let r = replay(checked(GAIN_IN_TEXT_ONLY), &run.record(), RunOptions::default()).unwrap();
    assert!(r.diverged.is_some(), "the params differ, the replay said ok");
}

const FRAME: &str = r#"
pub builder B { x: int = 0 }
record State { steps: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .frame }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.steps += 1 }
}
pub let b = B()
"#;

/// 2dmv0F: a display run moved to a T with no instant there, then a frame logged by hand at that T.
#[test]
fn a_frame_logged_at_the_runs_own_t_is_refused_so_the_record_replays() {
    let opts = || RunOptions {
        pacing: Pacing::Display,
        ..RunOptions::default()
    };
    let mut run = Run::start(checked(FRAME), "b", opts()).unwrap();
    run.step().unwrap();
    run.run_until(s(1, 100)).unwrap();
    assert_eq!(run.t(), s(1, 100));
    let e = run.input(Input::frame(run.t(), None)).expect_err("refused at logging");
    assert_eq!(e.code, "N021");
    // what stays loadable: the run replays as it stands
    let r = replay(checked(FRAME), &run.record(), opts()).unwrap();
    assert_eq!(r.diverged.as_ref().map(|e| e.message.clone()), None);
}

/// 2dmv0F: the driver's own frames at the run's T replay (the host path that is not hand-made).
#[test]
fn a_driver_s_frames_replay() {
    let opts = || RunOptions {
        pacing: Pacing::Display,
        ..RunOptions::default()
    };
    let mut run = Run::start(checked(FRAME), "b", opts()).unwrap();
    let mut d = Driver::new();
    for _ in 0..5 {
        d.frame(&mut run, 0.02).unwrap();
    }
    let r = replay(checked(FRAME), &run.record(), opts()).unwrap();
    assert!(r.diverged.is_none());
}

/// yH75P6: a build-time param edited after an Apply (a rebuild input) replays.
#[test]
fn a_build_time_param_edited_after_an_apply_replays() {
    let entry = text(TICK, 1, "0...100");
    let src = source(&entry);
    let mut run = start(&src, s(1, 2));
    run.input(add(s(1, 2), 2)).unwrap();
    run.input(Input::rebuild(s(1, 1), &text(TICK, 10, "0...100"))).unwrap();
    run.input(Input::param(s(3, 2), "boost", json("50"))).unwrap();
    run.input(add(s(7, 4), 3)).unwrap();
    run.run_until(s(3, 1)).unwrap();
    assert_eq!(run.param_value("boost").map(|v| v.show()).as_deref(), Some("{50}"));
    let r = replay_source(&src, &run.record(), RunOptions::default()).unwrap();
    assert_eq!(r.diverged.as_ref().map(|e| e.message.clone()), None);
    assert_eq!(
        wb_base::canonical(&r.run.state_json()),
        wb_base::canonical(&run.state_json())
    );
}

/// a0NfC9 (1): an edit taken in place after a scrub back stamps its rebuild just after T; the held inputs after T do
/// not play (none up to the stamp, as under clock none), and no later history survives to play on a later discard.
#[test]
fn an_edit_after_a_scrub_back_plays_no_held_input_and_leaves_no_later_history() {
    for (clock, pacing) in [(TICK, Pacing::Nominal), (".demand", Pacing::None)] {
        let src = source(&text(clock, 1, "0...100"));
        let options = RunOptions {
            pacing,
            checkpoint_every: s(1, 2),
            ..RunOptions::default()
        };
        let mut run = Run::start_source(&src, "b", options).unwrap();
        for (t, n) in [(s(1, 2), 2), (s(1, 1), 3), (s(3, 2), 4)] {
            run.input(add(t, n)).unwrap();
        }
        run.run_until(s(2, 1)).unwrap();
        run.rewind(s(1, 1), wb_run::Later::Keep).unwrap();
        assert!(run.later().is_some(), "{pacing:?}: the later history is held");
        run.rebuild_now(&text(clock, 10, "0...100")).unwrap();
        assert!(run.later().is_none(), "{pacing:?}");
        run.run_until(s(3, 1)).unwrap();
        assert!(
            run.log()
                .inputs
                .iter()
                .all(|i| i.t <= s(1, 1) || i.kind == wb_run::InputKind::Rebuild),
            "{pacing:?}: a held input past the target was played: {:?}",
            run.log().inputs.iter().map(|i| i.t.text()).collect::<Vec<_>>()
        );
        let r = replay_source(&src, &run.record(), options).unwrap();
        assert_eq!(r.diverged.as_ref().map(|e| e.message.clone()), None, "{pacing:?}");
    }
}

/// review78b: a run that trapped in its very first instant (T 0, and the trap leaves no hash) still replays to the same
/// stop: `finish` must not mistake it for a record taken before the first instant.
#[test]
fn a_run_that_trapped_in_its_first_instant_replays_to_the_same_stop() {
    let src = r#"
pub builder B { n: int = 0 }
record S { xs: [int] = [int]() }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B) { st.xs.push(st.xs[5]) }
}
pub let b = B()
"#;
    let ck = checked(src);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    assert!(run.run_until(s(1, 1)).is_err());
    let record = run.record();
    eprintln!(
        "stopped {:?} hashes {} t {:?}",
        record.stopped,
        record.hashes.len(),
        record.t
    );
    let rp = replay(ck, &record, Default::default()).unwrap();
    assert!(rp.diverged.is_none(), "{:?}", rp.diverged);
}
