//! A composed run's timeline (leaf `3lr1aW`): checkpoints, a rewind with the later history kept or
//! dropped, rebuilds undone and played again, and a seeded property of chunked runs, rewinds and
//! rebuilds whose every record replays. The designed camera (clock none: no checkpoint after the
//! start's) and the survey (display, ticking).

use crate::composed::*;
use crate::composed_rebuild::*;
use bench_check::MemorySources;
use std::sync::atomic::{AtomicUsize, Ordering};
use wb_base::Rng;
use wb_run::{Composed, Input, Later, RunOptions, Seconds, Source, Taken, WorkbenchRun, replay_workbench_source};

fn ms(n: i64) -> Seconds {
    s(n, 1000)
}

fn whole_ms(t: Seconds) -> i64 {
    (t.as_f64() * 1000.0).round() as i64
}

fn th(run: &WorkbenchRun) -> Vec<(Seconds, Vec<(String, String)>)> {
    run.hashes()
        .iter()
        .map(|h| {
            (
                h.t,
                h.parts
                    .iter()
                    .map(|(p, x)| (p.clone(), wb_run::hex(x.as_ref().expect("hashed every step"))))
                    .collect(),
            )
        })
        .collect()
}

fn states(run: &WorkbenchRun) -> Vec<String> {
    run.part_names()
        .iter()
        .map(|p| wb_base::canonical(&run.state_json(p).expect("a state")))
        .collect()
}

#[test]
fn a_clock_none_composition_keeps_no_checkpoint_after_the_start() {
    let mut run = camera_run(RunOptions::default());
    run.input(Input::event(s(1, 1), "stage.tap", json(r#"{"x": 0.2}"#)))
        .expect("logged");
    run.run_until(s(5, 1));
    assert_eq!(run.checkpoints(), [None]);
    // A rewind replays from the start and reaches the same instants.
    let straight = th(&run);
    run.rewind(s(1, 2), Later::Keep);
    assert_eq!(run.t(), s(1, 2));
    assert_eq!(th(&run), straight[..1].to_vec());
    assert_eq!(run.later(), Some(s(5, 1)));
    run.run_until(s(5, 1));
    assert_eq!(th(&run), straight);
    assert_eq!(run.later(), None);
}

#[test]
fn a_ticking_composition_keeps_checkpoints_and_rewinds_from_the_nearest() {
    let mut run = survey_run(RunOptions {
        checkpoint_every: ms(250),
        ..Default::default()
    });
    for i in survey_inputs() {
        run.input(i).expect("logged");
    }
    run.run_until(s(2, 1));
    let cps = run.checkpoints();
    assert_eq!(cps[0], None);
    assert!(cps.len() > 4, "{cps:?}");
    let straight = th(&run);
    let end = states(&run);
    run.rewind(ms(730), Later::Drop);
    assert_eq!(run.t(), ms(730));
    assert_eq!(run.later(), None);
    assert!(run.checkpoints().iter().flatten().all(|t| *t <= ms(730)));
    let kept: Vec<_> = straight.iter().filter(|(t, _)| *t <= ms(730)).cloned().collect();
    assert_eq!(th(&run), kept);
    // The dropped inputs again reach the same run.
    for i in survey_inputs().into_iter().filter(|i| i.t > ms(730)) {
        run.input(i).expect("logged");
    }
    run.run_until(s(2, 1));
    assert_eq!(th(&run), straight);
    assert_eq!(states(&run), end);
}

#[test]
fn a_keeping_rewind_plays_the_later_history_again_and_a_dropping_one_forgets_it() {
    let mut run = survey_run(RunOptions::default());
    for i in survey_inputs() {
        run.input(i).expect("logged");
    }
    run.run_until(s(2, 1));
    let straight = th(&run);
    let end = states(&run);
    let log = run.log().len();
    run.rewind(ms(300), Later::Keep);
    assert_eq!(run.later(), Some(s(2, 1)));
    assert!(run.log().len() < log, "the later inputs left the log");
    run.run_until(ms(900));
    assert_eq!(run.later(), Some(s(2, 1)), "still ahead");
    run.run_until(s(2, 1));
    assert_eq!(run.later(), None);
    assert_eq!(th(&run), straight);
    assert_eq!(run.log().len(), log, "the log is what it was");
    run.rewind(ms(300), Later::Drop);
    assert_eq!(run.later(), None);
    run.run_until(s(2, 1));
    assert_ne!(states(&run), end, "the dropped inputs do not play again");
}

#[test]
fn a_rewind_before_an_edit_undoes_it_and_a_keeping_one_plays_it_again() {
    let mut run = camera_run(RunOptions::default());
    run.input(Input::event(s(1, 1), "stage.tap", json(r#"{"x": 0.2}"#)))
        .expect("logged");
    run.run_until(s(2, 1));
    let edit = camera_edit(50);
    run.rebuild_now(&edit.text, &edit.composed).expect("takes it");
    run.run_until(s(3, 1));
    let edited = states(&run);
    let hashes = th(&run);
    run.rewind(ms(1500), Later::Keep);
    assert_eq!(run.edited(), None, "the edit is undone");
    assert_eq!(run.part("design").expect("a part").revision(), 1);
    assert_eq!(run.later(), Some(s(3, 1)));
    run.run_until(s(3, 1));
    assert_eq!(run.edited(), Some(edit.text.as_str()));
    assert_eq!(states(&run), edited);
    assert_eq!(th(&run), hashes);
    // A dropping rewind forgets the edit: the run is the original's.
    run.rewind(ms(1500), Later::Drop);
    assert_eq!(run.edited(), None);
    assert!(run.log().iter().all(|i| i.kind != wb_run::InputKind::Rebuild));
    run.run_until(s(3, 1));
    assert_eq!(run.part("design").expect("a part").revision(), 1);
    replays_camera(&run, "after a dropping rewind over an edit");
}

// The seeded property.

#[derive(Clone)]
enum Op {
    In(Input),
    Until(Seconds),
    Edit(usize),
    Back(Seconds, Later),
}

struct World {
    sources: fn() -> MemorySources,
    entry: &'static str,
    workbench: &'static str,
    texts: Vec<Edit>,
}

fn camera_world() -> World {
    World {
        sources: camera_sources,
        entry: CAMERA,
        workbench: "camera",
        texts: vec![camera_edit(60), camera_edit(50), camera_edit(70)],
    }
}

fn survey_world() -> World {
    World {
        sources: survey_sources,
        entry: SURVEY,
        workbench: "survey",
        texts: vec![survey_edit(5), survey_edit(9), survey_edit(1)],
    }
}

fn input_for(world: &str, g: &mut Rng, t: Seconds) -> Input {
    match world {
        "camera" => match g.int(0, 3) {
            0 => Input::param(t, "objdist", json(&(g.int(300, 5000)).to_string())),
            1 => Input::param(t, "fnumber", json(&format!("{}.5", g.int(1, 10)))),
            _ => Input::event(
                t,
                "stage.tap",
                json(&format!(r#"{{"x": {}.{}}}"#, g.int(0, 0), g.int(0, 9))),
            ),
        },
        _ => {
            let dir = r#"{"up": true, "down": false, "left": false, "right": true}"#;
            match g.int(0, 3) {
                0 => Input::param(t, "reachSlider", json(&g.int(3, 19).to_string())),
                _ => Input::event(t, "scout.drive", json(dir)),
            }
        }
    }
}

fn script(world: &World, seed: u32, rounds: usize) -> Vec<Op> {
    let mut g = Rng::new(seed);
    let mut ops = Vec::new();
    let mut now = 0;
    for _ in 0..rounds {
        for _ in 0..g.int(0, 2) {
            let t = ms(now + g.int(1, 150));
            ops.push(Op::In(input_for(world.workbench, &mut g, t)));
        }
        match g.int(0, 9) {
            0 => ops.push(Op::Edit(g.int(0, world.texts.len() as i64 - 1) as usize)),
            1 => {
                let to = ms(g.int(0, now.max(1)));
                let later = if g.chance(0.5) { Later::Keep } else { Later::Drop };
                ops.push(Op::Back(to, later));
            }
            _ => {
                now += g.int(1, 400);
                ops.push(Op::Until(ms(now)));
            }
        }
    }
    ops
}

fn run_of(world: &World, options: RunOptions<'static>) -> WorkbenchRun<'static> {
    match world.workbench {
        "camera" => camera_run(options),
        _ => survey_run(options),
    }
}

/// What the scripts did, so a property that passes by doing nothing is caught.
static TAKEN: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static REWOUND_OVER_AN_EDIT: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];

/// The counters are per world (camera 0, survey 1): the two tests run in parallel and each must show its own.
fn slot(world: &World) -> usize {
    usize::from(world.workbench != "camera")
}

fn play(world: &World, run: &mut WorkbenchRun<'static>, ops: &[Op]) {
    for op in ops {
        match op {
            Op::In(i) => {
                let _ = run.input(i.clone());
            }
            Op::Until(t) => run.run_until(*t),
            Op::Edit(k) => {
                let e = &world.texts[*k];
                if run.rebuild_now(&e.text, &e.composed) == Ok(Taken::InPlace) {
                    TAKEN[slot(world)].fetch_add(1, Ordering::Relaxed);
                }
            }
            Op::Back(t, later) => {
                let edited = run.edited().map(str::to_string);
                run.rewind(*t, *later);
                if run.edited().map(str::to_string) != edited {
                    REWOUND_OVER_AN_EDIT[slot(world)].fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
}

fn replays(world: &World, run: &WorkbenchRun<'static>, what: &str) {
    let m: &'static MemorySources = Box::leak(Box::new((world.sources)()));
    let base = fixture(&(world.sources)(), world.entry, world.workbench);
    let compose = |text: &str| -> Result<Composed, wb_run::RunError> {
        Ok(fixture(&(world.sources)(), text, world.workbench).composed)
    };
    let r = replay_workbench_source(
        &Source::new(m, "main.bench", world.entry),
        &base.composed,
        &run.record(),
        RunOptions {
            pacing: run.record().pacing,
            ..Default::default()
        },
        &|_: &str, text: &str| compose(text),
    )
    .unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert!(r.diverged.is_none(), "{what}: {:?}", r.diverged);
}

/// One seed: a script of inputs, chunked runs, edits and rewinds; the record replays after every
/// script; a dropping rewind is the prefix of the straight run; a keeping one, run on, is the whole.
fn rewinds_and_edits_replay(world: &World, seed: u32, rounds: usize) {
    let mut g = Rng::new(seed ^ 0x5eed);
    let every = *g.pick(&[Seconds::ZERO, ms(50), ms(250), s(1, 1)]);
    let options = RunOptions {
        checkpoint_every: every,
        seed,
        ..Default::default()
    };
    let ops = script(world, seed, rounds);
    let what = format!("{} seed {seed}, every {}", world.workbench, every.text());
    let mut a = run_of(world, options);
    play(world, &mut a, &ops);
    replays(world, &a, &format!("{what}: the script"));

    // A script with no rewind is the straight run; a dropping rewind then leaves its prefix.
    let straight_ops: Vec<Op> = ops.iter().filter(|o| !matches!(o, Op::Back(..))).cloned().collect();
    let mut b = run_of(world, options);
    play(world, &mut b, &straight_ops);
    let end = b.t();
    let target = ms(g.int(0, whole_ms(end)));
    let what = format!("{what}, back to {}", target.text());
    let want = th(&b);
    b.rewind(target, Later::Keep);
    assert_eq!(b.t(), target, "{what}");
    let prefix: Vec<_> = want.iter().filter(|(t, _)| *t <= target).cloned().collect();
    assert_eq!(th(&b), prefix, "{what}: keep: the prefix");
    replays(world, &b, &format!("{what}: after a keeping rewind"));
    let mut at = whole_ms(target);
    while at < whole_ms(end) {
        at = (at + g.int(1, 250)).min(whole_ms(end));
        b.run_until(ms(at));
    }
    assert_eq!(th(&b), want, "{what}: keep, run on");
    assert_eq!(b.later(), None, "{what}");
    replays(world, &b, &format!("{what}: run on"));

    let mut d = run_of(world, options);
    play(world, &mut d, &straight_ops);
    d.rewind(target, Later::Drop);
    assert_eq!(th(&d), prefix, "{what}: drop");
    replays(world, &d, &format!("{what}: after a dropping rewind"));
    // A new input after a drop goes on from there.
    let _ = d.input(input_for(world.workbench, &mut g, ms(whole_ms(target) + 5)));
    d.run_until(ms(whole_ms(target) + 300));
    replays(world, &d, &format!("{what}: after a drop and a new input"));
}

#[test]
fn seeded_chunked_runs_rewinds_and_edits_of_the_camera_replay() {
    let world = camera_world();
    for seed in 0..12 {
        rewinds_and_edits_replay(&world, seed, 8);
    }
    assert_scripts_did_something(&world);
}

#[test]
fn seeded_chunked_runs_rewinds_and_edits_of_the_survey_replay() {
    let world = survey_world();
    for seed in 0..12 {
        rewinds_and_edits_replay(&world, seed, 8);
    }
    assert_scripts_did_something(&world);
}

fn assert_scripts_did_something(world: &World) {
    assert!(TAKEN[slot(world)].load(Ordering::Relaxed) >= 5, "few edits were taken");
    assert!(
        REWOUND_OVER_AN_EDIT[slot(world)].load(Ordering::Relaxed) >= 1,
        "no rewind went back over an edit"
    );
}

#[test]
fn a_run_started_from_a_checked_program_rewinds_too() {
    let f = survey();
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).expect("starts");
    for i in survey_inputs() {
        run.input(i).expect("logged");
    }
    run.run_until(s(2, 1));
    let straight = th(&run);
    run.rewind(ms(430), Later::Keep);
    run.run_until(s(2, 1));
    assert_eq!(th(&run), straight);
}
