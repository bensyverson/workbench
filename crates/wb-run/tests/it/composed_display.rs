//! A composed run on display frames (leaf `3lr1aW`): `Pacing::Display` plays a workbench whose
//! `.display` clock gives its frame parts the display's frames, through the `Driver` as one
//! Program's does; a clock-none composition's driver moves nothing.

use crate::composed::*;
use bench_check::MemorySources;
use wb_base::Rng;
use wb_run::{
    Composed, Driver, Input, InputKind, Later, Pacing, RunOptions, Seconds, Source, WorkbenchRun,
    replay_workbench_source,
};

/// `relay` with a frame clock for a negative `rate`.
fn framer() -> String {
    RELAY.replace(
        "    return .demand\n",
        "    if p.rate < 0.0 {\n      return .frame\n    }\n    return .demand\n",
    )
}

fn sources() -> MemorySources {
    MemorySources::new().with_package("relay", &framer())
}

const ENTRY: &str = "bench 1
use workbench { Workbench }
use relay { Relay }
let gain = param(1.0, in: 0.0...100.0)
let shown = Relay().gain(gain).rate(-1.0)
let ticker = Relay().gain(gain).rate(0.25)
let quiet = Relay().gain(gain)
pub let w = Workbench()
  .part(shown)
  .part(ticker)
  .part(quiet)
  .show(shown)
";

fn composed() -> Composed {
    fixture(&sources(), ENTRY, "w").composed
}

fn display() -> RunOptions<'static> {
    RunOptions {
        pacing: Pacing::Display,
        seed: 3,
        ..Default::default()
    }
}

fn start() -> WorkbenchRun<'static> {
    let m: &'static MemorySources = Box::leak(Box::new(sources()));
    WorkbenchRun::start_source(&Source::new(m, "main.bench", ENTRY), &composed(), display())
        .unwrap_or_else(|e| panic!("{e:?}"))
}

fn steps(run: &WorkbenchRun, part: &str) -> f64 {
    run.state_json(part)
        .and_then(|s| s.get("steps").and_then(wb_base::Value::as_f64))
        .expect("steps")
}

fn frames(run: &WorkbenchRun) -> usize {
    run.log().iter().filter(|i| i.kind == InputKind::Frame).count()
}

fn replays(run: &WorkbenchRun<'static>, what: &str) {
    let m: &'static MemorySources = Box::leak(Box::new(sources()));
    let r = replay_workbench_source(
        &Source::new(m, "main.bench", ENTRY),
        &composed(),
        &run.record(),
        RunOptions {
            pacing: Pacing::Display,
            ..Default::default()
        },
        &|_: &str, _: &str| Ok(composed()),
    )
    .unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert!(r.diverged.is_none(), "{what}: {:?}", r.diverged);
}

#[test]
fn a_display_run_starts_and_steps_its_frame_part_at_the_frames_it_is_given() {
    let mut run = start();
    run.run_until(s(0, 1));
    assert_eq!(steps(&run, "shown"), 1.0, "the instant at 0");
    let mut d = Driver::new();
    // 60 Hz frames: each lands one nominal frame later.
    let mut stamps = Vec::new();
    for _ in 0..6 {
        if let Some(t) = d.frame(&mut run, 1.0 / 60.0).expect("frame") {
            stamps.push(t);
        }
    }
    assert!(stamps.len() >= 4, "{stamps:?}");
    assert_eq!(frames(&run), stamps.len());
    assert_eq!(steps(&run, "shown"), 1.0 + stamps.len() as f64);
    assert_eq!(run.t(), *stamps.last().expect("a frame"));
    replays(&run, "after frames");
}

#[test]
fn a_tick_part_steps_on_its_grid_and_a_demand_part_makes_no_instant_at_a_frame() {
    let mut run = start();
    let mut d = Driver::new();
    for _ in 0..40 {
        d.frame(&mut run, 1.0 / 30.0).expect("frame");
    }
    // 40 frames of 1/30 s: past 1 s, so the 0.25 s ticker stepped at 0, 1/4, 1/2, 3/4, 1, 5/4.
    assert!(run.t() >= s(1, 1), "{}", run.t().text());
    assert_eq!(steps(&run, "ticker"), 6.0);
    assert_eq!(
        steps(&run, "quiet"),
        1.0,
        "the demand part stepped at 0 and no frame woke it"
    );
}

#[test]
fn a_paused_driver_makes_no_frames_and_step_moves_one_instant() {
    let mut run = start();
    run.run_until(s(0, 1));
    let mut d = Driver::new();
    d.pause();
    assert_eq!(d.frame(&mut run, 0.5).expect("frame"), None);
    assert_eq!(frames(&run), 0);
    let before = steps(&run, "shown");
    let t = d.step(&mut run).expect("steps").expect("an instant");
    assert!(t > s(0, 1));
    assert_eq!(frames(&run), 1, "the step logged its frame");
    assert_eq!(steps(&run, "shown"), before + 1.0);
    replays(&run, "after a step");
}

#[test]
fn a_run_moved_by_run_until_logs_the_nominal_frames_and_chunking_changes_nothing() {
    let mut whole = start();
    whole.run_until(s(1, 1));
    assert_eq!(frames(&whole), 60);
    assert_eq!(steps(&whole, "shown"), 61.0);
    let mut chunked = start();
    for k in 1..=20 {
        chunked.run_until(s(k, 20));
    }
    assert_eq!(chunked.hashes(), whole.hashes());
    assert_eq!(chunked.record(), whole.record());
    replays(&whole, "run_until frames");
}

#[test]
fn a_rewind_of_a_display_run_takes_its_later_frames_off_and_plays_them_again() {
    let mut run = start();
    run.run_until(s(1, 1));
    let hashes = run.hashes().to_vec();
    run.rewind(s(1, 2), Later::Keep);
    assert_eq!(run.t(), s(1, 2));
    assert_eq!(frames(&run), 30);
    assert_eq!(steps(&run, "shown"), 31.0);
    assert_eq!(run.later(), Some(s(1, 1)));
    let mut d = Driver::new();
    // The driver plays the later history at its own pace, logging no frame of its own.
    for _ in 0..8 {
        d.frame(&mut run, 1.0 / 15.0).expect("frame");
    }
    assert_eq!(run.later(), None);
    // The driver went on past the history's end with frames of its own.
    let again: Vec<_> = run.hashes().iter().filter(|h| h.t <= s(1, 1)).cloned().collect();
    assert_eq!(again.len(), hashes.len());
    assert!(again == hashes, "the history played again is the history");
    run.rewind(s(1, 2), Later::Drop);
    assert_eq!(frames(&run), 30);
    assert_eq!(run.later(), None);
    replays(&run, "after a dropping rewind");
}

#[test]
fn a_clock_none_composition_has_no_frames_and_its_driver_moves_nothing() {
    let m: &'static MemorySources = Box::leak(Box::new(
        MemorySources::new()
            .with_package("lensbench", LENSBENCH)
            .with_package("scene", SCENE),
    ));
    let f = camera();
    let mut run =
        WorkbenchRun::start_source(&Source::new(m, "main.bench", CAMERA), &f.composed, display()).expect("starts");
    run.input(Input::event(s(1, 1), "stage.tap", json(r#"{"x": 0.2}"#)))
        .expect("logged");
    let mut d = Driver::new();
    assert_eq!(d.frame(&mut run, 1.0).expect("frame"), None);
    assert_eq!(run.t(), s(0, 1), "T is no time");
    assert_eq!(frames(&run), 0);
}

#[test]
fn a_headless_composition_takes_no_frames() {
    let m: &'static MemorySources = Box::leak(Box::new(sources()));
    let mut run = WorkbenchRun::start_source(&Source::new(m, "main.bench", ENTRY), &composed(), RunOptions::default())
        .expect("starts");
    let e = Driver::new().frame(&mut run, 0.1).expect_err("refused");
    assert_eq!(e.code, "N011");
    let e = run.input(Input::frame(s(1, 1), None)).expect_err("refused");
    assert_eq!(e.code, "N011");
}

fn walls(seed: u32) -> Vec<f64> {
    let mut g = Rng::new(seed);
    (0..30).map(|_| g.int(1, 90) as f64 / 1000.0).collect()
}

fn ms(n: i64) -> Seconds {
    s(n, 1000)
}

#[test]
fn seeded_frames_chunks_and_rewinds_replay() {
    for seed in 0..12u32 {
        let mut g = Rng::new(seed ^ 0xface);
        let mut run = start();
        let mut d = Driver::new();
        for w in walls(seed) {
            d.frame(&mut run, w).expect("frame");
            if g.chance(0.15) {
                let t = ms((run.t().as_f64() * 1000.0) as i64 + g.int(1, 40));
                let _ = run.input(Input::event(t, "quiet.poke", json(r#"{"n": 1}"#)));
            }
            if g.chance(0.1) {
                let to = ms(g.int(0, (run.t().as_f64() * 1000.0) as i64));
                run.rewind(to, if g.chance(0.5) { Later::Keep } else { Later::Drop });
                replays(&run, &format!("seed {seed}: after a rewind"));
            }
        }
        replays(&run, &format!("seed {seed}"));
    }
}

/// 2dmv0F (leaf 34EPQi): a frame stamped at or before where the run stands is refused (N021), as a single Program's is:
/// a replay holds it from the start and would step at it, though the run stood past it with no instant there.
#[test]
fn a_frame_at_or_before_the_runs_t_is_refused_and_the_run_replays() {
    let mut run = start();
    run.run_until(ms(10));
    assert_eq!(run.t(), ms(10));
    for t in [ms(10), ms(5)] {
        let e = run.input(Input::frame(t, None)).expect_err("refused");
        assert_eq!(e.code, "N021", "at {}", t.text());
    }
    replays(&run, "after the refused frames");
}
