//! The driver and real time (the retired JS run module's "Real time slows instead of dropping", "Run control", "No
//! timeline with no clock"): display frames are logged inputs a `.frame` Program steps at, the
//! catch-up cap slows T instead of dropping, a run of capped frames is one N001 note, pause and step,
//! and `Pacing::None` (no clock) steps only at inputs. The host passes the times; the driver has no
//! clock.

use crate::common;
use common::{checked, json, s};
use wb_run::{Driver, EngineKind, Input, InputKind, Later, Pacing, Run, RunOptions, Seconds, replay};

fn program(clock: &str) -> String {
    format!(
        r#"
union Edit {{ add(n: int), reset }}
pub builder B {{ x: int = 0 }}
record State {{ total: int = 0, steps: int = 0, now: f64 = 0.0, dt: f64 = 0.0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return {clock} }}
  fn init(p: B) -> State {{ return State() }}
  fn step(st: inout State, p: B, edits: [Edit max 2], t: Time) {{
    st.steps += 1
    st.now = t.now
    st.dt = t.dt
    for e in edits {{
      match e {{
        .add(n) => {{ st.total += n }}
        .reset => {{ st.total = 0 }}
      }}
    }}
  }}
}}
pub let b = B()
"#
    )
}

const FRAME: &str = ".frame";

fn start(clock: &str, pacing: Pacing) -> Run<'static> {
    start_on(clock, pacing, EngineKind::Tree)
}

/// A run on `engine`, which must not have fallen back.
fn start_on(clock: &str, pacing: Pacing, engine: EngineKind) -> Run<'static> {
    let options = RunOptions {
        pacing,
        checkpoint_every: s(1, 10),
        engine,
        ..RunOptions::default()
    };
    let run = Run::start(checked(&program(clock)), "b", options).unwrap();
    assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
    run
}

fn display() -> Run<'static> {
    start(FRAME, Pacing::Display)
}

fn steps(run: &Run) -> Vec<String> {
    run.hashes().iter().map(|h| h.t.text()).collect()
}

/// Each instant that stepped with its hash: the log's order of inputs is not what a rewind keeps.
fn th(run: &Run) -> Vec<(Seconds, [u8; 32])> {
    run.hashes()
        .iter()
        .map(|h| (h.t, h.hash.expect("hashed every step")))
        .collect()
}

fn frames(run: &Run) -> Vec<String> {
    run.log()
        .inputs
        .iter()
        .filter(|i| i.kind == InputKind::Frame)
        .map(|i| i.t.text())
        .collect()
}

#[test]
fn a_display_run_starts_at_a_frame_at_zero_and_steps_at_logged_frames() {
    let mut run = display();
    let mut d = Driver::new();
    // Before any frame the run has one instant, at 0.
    run.step().unwrap();
    assert_eq!(steps(&run), ["0/1"]);
    let t = d.frame(&mut run, 1.0 / 60.0).unwrap();
    assert_eq!(t, Some(s(17, 1000)), "a frame is kept to the millisecond");
    assert_eq!(steps(&run), ["0/1", "17/1000"]);
    assert_eq!(frames(&run), ["17/1000"]);
    let t = d.frame(&mut run, 0.02).unwrap();
    assert_eq!(t, Some(s(37, 1000)));
    assert_eq!(run.last_frame(), s(37, 1000));
    assert_eq!(run.state_json().get("steps").and_then(|v| v.as_f64()), Some(3.0));
}

#[test]
fn a_frame_closer_than_a_240th_to_the_last_merges_into_the_next() {
    let mut run = display();
    let mut d = Driver::new();
    d.frame(&mut run, 0.02).unwrap();
    assert_eq!(d.frame(&mut run, 0.002).unwrap(), None);
    assert_eq!(frames(&run), ["1/50"]);
    // The merged wall time counts: 0.002 + 0.003 reaches 5 ms past the last frame.
    assert_eq!(d.frame(&mut run, 0.003).unwrap(), Some(s(25, 1000)));
}

#[test]
fn the_catch_up_cap_slows_t_and_a_run_of_capped_frames_is_one_note() {
    let mut run = display();
    let mut d = Driver::new();
    d.frame(&mut run, 0.02).unwrap();
    // One second of wall time: T advances by the cap, 1/15, exactly.
    assert_eq!(d.frame(&mut run, 1.0).unwrap(), Some(s(1, 50).plus(s(1, 15)).unwrap()));
    let logged = run
        .log()
        .inputs
        .into_iter()
        .rfind(|i| i.kind == InputKind::Frame)
        .unwrap();
    assert_eq!(logged.json_value().get("wall").and_then(|v| v.as_f64()), Some(1.0));
    let notes: Vec<_> = run.notes().iter().filter(|n| n.code == "N001").collect();
    assert_eq!(notes.len(), 1);
    assert!(notes[0].message.contains("is behind wall time"), "{}", notes[0].message);
    // A second capped frame rewrites the same note.
    d.frame(&mut run, 1.0).unwrap();
    let notes: Vec<_> = run.notes().iter().filter(|n| n.code == "N001").collect();
    assert_eq!(notes.len(), 1);
    assert!(notes[0].message.contains("has not caught up"), "{}", notes[0].message);
    // A frame at the display's pace closes the slowdown.
    d.frame(&mut run, 0.02).unwrap();
    let notes: Vec<_> = run.notes().iter().filter(|n| n.code == "N001").collect();
    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].message.contains("fell behind wall time"),
        "{}",
        notes[0].message
    );
}

#[test]
fn pause_runs_nothing_and_step_runs_the_next_instant_a_frame_on() {
    let mut run = display();
    let mut d = Driver::new();
    d.frame(&mut run, 0.02).unwrap();
    d.pause();
    assert!(d.paused());
    assert_eq!(d.frame(&mut run, 0.02).unwrap(), None);
    assert_eq!(frames(&run), ["1/50"]);
    // A step goes one nominal frame past the last frame, logs it and steps there.
    let at = d.step(&mut run).unwrap();
    assert_eq!(at, Some(s(1, 50).plus(s(1, 60)).unwrap()));
    assert_eq!(frames(&run).len(), 2);
    d.resume(&run);
    assert!(!d.paused());
    // Resuming starts the display from the run's T: the next frame counts from there.
    let t = d.frame(&mut run, 0.02).unwrap().unwrap();
    assert_eq!(t, s(57, 1000), "36.67 ms plus 20 ms, kept to the millisecond");
}

#[test]
fn a_driven_run_replays_to_the_same_hashes() {
    let mut run = display();
    let mut d = Driver::new();
    run.input(Input::event(s(1, 10), "add", json(r#"{"n": 3}"#))).unwrap();
    for wall in [0.016, 0.02, 0.5, 0.017, 0.017, 0.4, 0.016] {
        d.frame(&mut run, wall).unwrap();
    }
    let record = run.record();
    assert_eq!(record.pacing, Pacing::Display);
    let again = wb_run::RunRecord::from_json(&wb_base::parse(&record.to_text()).unwrap()).unwrap();
    assert_eq!(again, record);
    let ck = checked(&program(FRAME));
    let r = replay(ck, &record, Default::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    assert_eq!(r.run.hashes().len(), run.hashes().len());
}

#[test]
fn a_driven_run_steps_the_same_chunked_by_run_until_on_the_nominal_grid() {
    // run_until on a display run logs the nominal grid's frames up to its target, so chunking changes nothing.
    let mut a = display();
    a.run_until(s(1, 2)).unwrap();
    let mut b = display();
    for k in 1..=10 {
        b.run_until(s(k, 20)).unwrap();
    }
    assert_eq!(steps(&a), steps(&b));
    assert_eq!(frames(&a), frames(&b));
    assert_eq!(a.hashes().len(), 31, "the frame at 0 and 30 sixtieths");
}

#[test]
fn a_rewind_takes_frames_after_it_off_and_keeps_them_in_the_later_history() {
    let mut run = display();
    let mut d = Driver::new();
    for _ in 0..6 {
        d.frame(&mut run, 0.02).unwrap();
    }
    let all = th(&run);
    run.rewind(s(1, 25), Later::Keep).unwrap();
    assert_eq!(run.last_frame(), s(1, 25));
    assert_eq!(frames(&run), ["1/50", "1/25"]);
    // The driver plays the later history from its own frames and logs none until it ends.
    let mut d = Driver::new();
    let mut guard = 0;
    while run.later().is_some() && guard < 20 {
        d.frame(&mut run, 0.02).unwrap();
        guard += 1;
    }
    assert_eq!(th(&run), all);
}

#[test]
fn a_nominal_run_takes_no_frame_input_and_has_no_driver() {
    let mut run = start(FRAME, Pacing::Nominal);
    let e = run.input(Input::frame(s(1, 50), None)).unwrap_err();
    assert_eq!(e.code, "N011");
    let e = Driver::new().frame(&mut run, 0.02).unwrap_err();
    assert_eq!(e.code, "N011");
}

#[test]
fn no_clock_steps_only_at_inputs_takes_no_checkpoints_and_is_not_driven() {
    let ck = checked(&program(".tick(seconds: 0.25)"));
    let options = RunOptions {
        pacing: Pacing::None,
        ..RunOptions::default()
    };
    let e = Run::start(ck, "b", options).err().unwrap();
    assert_eq!(e.code, "N016");
    // A demand Program is fine.
    let ck = checked(&program(".demand"));
    let mut run = Run::start(ck, "b", options).unwrap();
    run.input(Input::event(s(3, 1), "add", json(r#"{"n": 2}"#))).unwrap();
    run.input(Input::event(s(7, 1), "add", json(r#"{"n": 5}"#))).unwrap();
    run.run_until(s(10, 1)).unwrap();
    assert_eq!(steps(&run), ["3/1", "7/1"]);
    assert_eq!(run.checkpoints(), [None], "no timeline: only the start's checkpoint");
    // The driver logs nothing and leaves T where it is, running what is due.
    let mut d = Driver::new();
    run.input(Input::event(s(11, 1), "add", json(r#"{"n": 1}"#))).unwrap();
    assert_eq!(d.frame(&mut run, 0.02).unwrap(), None);
    assert_eq!(run.t(), s(10, 1));
    // A rewind still works, replaying forward from the start, and reaches the same hashes.
    let before = run.hashes().to_vec();
    run.run_until(s(12, 1)).unwrap();
    let all = run.hashes().to_vec();
    run.rewind(s(7, 1), Later::Keep).unwrap();
    run.run_until(s(12, 1)).unwrap();
    assert_eq!(run.hashes(), all.as_slice());
    assert_eq!(before.len() + 1, all.len());
}

#[test]
fn a_run_driven_with_seeded_walls_replays_and_rewinds_consistently() {
    driven_with_seeded_walls(EngineKind::Tree);
}

#[test]
fn a_run_driven_with_seeded_walls_replays_and_rewinds_consistently_on_the_ir_interpreter() {
    driven_with_seeded_walls(EngineKind::Ir);
}

fn driven_with_seeded_walls(engine: EngineKind) {
    for seed in 0..16u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(7);
        let mut next = move |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        let mut run = start_on(FRAME, Pacing::Display, engine);
        let mut d = Driver::new();
        for _ in 0..30 {
            match next(10) {
                0 => {
                    let t = run.t().plus(Seconds::new(next(30) as i64 + 1, 1000).unwrap()).unwrap();
                    run.input(Input::event(t, "add", json(&format!(r#"{{"n": {}}}"#, next(5)))))
                        .unwrap();
                }
                1 => {
                    d.step(&mut run).unwrap();
                }
                _ => {
                    d.frame(&mut run, next(80) as f64 / 1000.0).unwrap();
                }
            }
        }
        let record = run.record();
        let options = RunOptions {
            engine,
            ..RunOptions::default()
        };
        let r = replay(checked(&program(FRAME)), &record, options).unwrap();
        assert!(r.diverged.is_none(), "seed {seed}: {:?}", r.diverged);
        let all = th(&run);
        run.rewind(run.t(), Later::Keep).unwrap();
        assert_eq!(th(&run), all, "seed {seed}: a rewind to the T it is at");
        let mid = Seconds::new(next(500) as i64, 1000).unwrap().min(run.t());
        run.rewind(mid, Later::Keep).unwrap();
        run.run_until(record.t).unwrap();
        assert_eq!(th(&run), all, "seed {seed}: rewound to {} and forward", mid.text());
    }
}
