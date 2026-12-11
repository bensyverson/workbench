//! State hashed at checkpoints, not every step (leaf `RoO1sH`, Ben's ruling 6 of the chapter 2 brief): a step
//! keeps its instant and inputs, a hash is kept at checkpoints, rebuilds, a stop and the end, and a replay
//! recomputes wherever its record has one. The per-step runs are the oracle: every hash a sparse run keeps is
//! the one the per-step run has at that step.

use crate::common;
use crate::seeded;
use common::{checked, json, s};
use wb_run::{
    EngineKind, HashEvery, Input, Interval, Later, Run, RunOptions, RunRecord, Seconds, StepHash, bisect, replay,
    replay_start,
};

fn ck() -> &'static bench_check::Checked {
    checked(seeded::SOURCE.trim_start_matches("bench 1\n"))
}

/// The seeded scenario (13 steps to 3/2; checkpoints after the steps at 0 and 1) with `hash_every`.
fn seeded_run(hash_every: HashEvery, engine: EngineKind) -> Run<'static> {
    let mut run = Run::start(
        ck(),
        "walker",
        RunOptions {
            seed: 9,
            hash_every,
            engine,
            c: Some(crate::common::c_backend()),
            ..RunOptions::default()
        },
    )
    .unwrap();
    assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
    run.input(Input::event(s(1, 4), "push", json(r#"{"force": 1}"#)))
        .unwrap();
    run.input(Input::param(s(1, 2), "friction", json("0.25"))).unwrap();
    run.input(Input::value(s(3, 4), "wind", json("-1"))).unwrap();
    run.input(Input::event(s(1, 1), "stop", json("null"))).unwrap();
    run.run_until(s(3, 2)).unwrap();
    run
}

fn kept(record: &RunRecord) -> Vec<usize> {
    (0..record.hashes.len())
        .filter(|&i| record.hashes[i].hash.is_some())
        .collect()
}

#[test]
fn a_run_hashes_every_step_unless_it_is_asked_not_to() {
    let record = seeded_run(HashEvery::Step, EngineKind::Tree).record();
    assert_eq!(kept(&record), (0..13).collect::<Vec<_>>());
    assert_eq!(record.hash_every, HashEvery::Step);
}

#[test]
fn checkpoints_mode_keeps_a_hash_at_each_checkpoint_and_the_end() {
    let every = seeded_run(HashEvery::Step, EngineKind::Tree).record();
    let sparse = seeded_run(HashEvery::Checkpoints, EngineKind::Tree).record();
    // checkpoints stand after the steps at 0 and 1 (index 8); the last step (12) is the end
    assert_eq!(kept(&sparse), [0, 8, 12]);
    assert_eq!(sparse.hash_every, HashEvery::Checkpoints);
    for (a, b) in sparse.hashes.iter().zip(&every.hashes) {
        assert_eq!(
            (a.t, &a.inputs),
            (b.t, &b.inputs),
            "a step keeps its instant and inputs"
        );
        assert!(
            a.hash.is_none() || a.hash == b.hash,
            "a kept hash is the per-step run's at {}",
            a.t.text()
        );
    }
    assert_eq!(sparse.init, every.init);
}

#[test]
fn end_mode_keeps_only_the_last_step_hash() {
    let every = seeded_run(HashEvery::Step, EngineKind::Tree).record();
    let sparse = seeded_run(HashEvery::End, EngineKind::Tree).record();
    assert_eq!(kept(&sparse), [12]);
    assert_eq!(sparse.hashes[12].hash, every.hashes[12].hash);
}

#[test]
fn a_sparse_record_replays_on_every_engine_and_recomputes_exactly_where_it_has_a_hash() {
    for hash_every in [HashEvery::Checkpoints, HashEvery::End] {
        let record = seeded_run(hash_every, EngineKind::Tree).record();
        for engine in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir, EngineKind::C] {
            let options = RunOptions {
                engine,
                c: Some(crate::common::c_backend()),
                ..RunOptions::default()
            };
            let rp = replay(ck(), &record, options).unwrap();
            assert!(rp.diverged.is_none(), "{hash_every:?} on {engine:?}: {:?}", rp.diverged);
            assert_eq!(rp.run.engine().used, engine, "{:?}", rp.run.engine().reason);
            let again: Vec<bool> = rp.run.hashes().iter().map(|h| h.hash.is_some()).collect();
            let was: Vec<bool> = record.hashes.iter().map(|h| h.hash.is_some()).collect();
            assert_eq!(again, was, "the replay hashes where the record does");
        }
    }
}

#[test]
fn a_sparse_run_makes_the_same_record_whatever_the_engine() {
    let tree = seeded_run(HashEvery::Checkpoints, EngineKind::Tree).record();
    for engine in [EngineKind::Ir, EngineKind::Lir, EngineKind::C] {
        assert_eq!(seeded_run(HashEvery::Checkpoints, engine).record(), tree, "{engine:?}");
    }
}

#[test]
fn a_sparse_record_writes_hash_every_and_leaves_out_the_hashes_it_did_not_keep() {
    let record = seeded_run(HashEvery::Checkpoints, EngineKind::Tree).record();
    let text = record.to_text();
    assert!(text.contains(r#""hashEvery":"checkpoints""#), "{text}");
    assert_eq!(text.matches(r#""hash":"#).count(), 3);
    let back = RunRecord::from_json(&wb_base::parse(&text).unwrap()).unwrap();
    assert_eq!(back, record);
}

#[test]
fn a_per_step_record_is_written_as_it_always_was_and_an_old_one_reads_as_per_step() {
    let record = seeded_run(HashEvery::Step, EngineKind::Tree).record();
    let text = record.to_text();
    assert!(!text.contains("hashEvery"), "{text}");
    let old = RunRecord::from_json(&wb_base::parse(&text).unwrap()).unwrap();
    assert_eq!(old.hash_every, HashEvery::Step);
    assert_eq!(old, record);
    let rp = replay(ck(), &old, Default::default()).unwrap();
    assert!(rp.diverged.is_none());
    assert_eq!(rp.run.hashes(), seeded_run(HashEvery::Step, EngineKind::Tree).hashes());
}

#[test]
fn a_hash_every_that_is_not_one_is_refused_reading() {
    let mut j = wb_base::parse(&seeded_run(HashEvery::Step, EngineKind::Tree).record().to_text()).unwrap();
    if let wb_base::Value::Object(f) = &mut j {
        f.insert("hashEvery".to_owned(), wb_base::Value::string("sometimes"));
    }
    assert!(RunRecord::from_json(&j).unwrap_err().contains("hashEvery"));
}

#[test]
fn a_changed_checkpoint_hash_is_named_with_the_interval_it_closes() {
    let mut record = seeded_run(HashEvery::Checkpoints, EngineKind::Tree).record();
    record.hashes[8].hash.as_mut().unwrap()[0] ^= 1;
    let rp = replay(ck(), &record, Default::default()).unwrap();
    let e = rp.diverged.unwrap();
    assert_eq!((e.code, e.t), ("N005", Some(s(1, 1))), "{e:?}");
    // steps 1 to 8 keep no hash between the one at 0 (which agreed) and the one at 1
    assert_eq!(
        rp.interval,
        Some(Interval {
            after: Some(s(0, 1)),
            through: s(1, 1),
            first: 1,
            steps: 8
        })
    );
    assert!(e.message.contains("first differing interval"), "{}", e.message);
    assert!(e.message.contains("8 steps after 0/1"), "{}", e.message);
}

#[test]
fn a_changed_end_hash_is_the_interval_after_the_last_checkpoint() {
    let mut record = seeded_run(HashEvery::Checkpoints, EngineKind::Tree).record();
    record.hashes[12].hash.as_mut().unwrap()[0] ^= 1;
    let rp = replay(ck(), &record, Default::default()).unwrap();
    assert_eq!(rp.diverged.unwrap().t, Some(s(3, 2)));
    let interval = rp.interval.unwrap();
    assert_eq!((interval.after, interval.first, interval.steps), (Some(s(1, 1)), 9, 4));
}

#[test]
fn a_per_step_record_names_the_one_step() {
    let mut record = seeded_run(HashEvery::Step, EngineKind::Tree).record();
    record.hashes[5].hash.as_mut().unwrap()[0] ^= 1;
    let rp = replay(ck(), &record, Default::default()).unwrap();
    let e = rp.diverged.unwrap();
    assert_eq!(e.message, "the state hash differs at 5/8");
    assert_eq!(rp.interval.unwrap().steps, 1);
}

fn interval() -> Interval {
    Interval {
        after: Some(s(0, 1)),
        through: s(1, 1),
        first: 1,
        steps: 8,
    }
}

/// A sparse record cannot say which step inside its interval went wrong, but two runs of the interval can: here the
/// same log with the wind input at 3/4 changed, which moves the state from the step at 3/4 (the seventh).
#[test]
fn bisect_names_the_first_step_two_runs_differ_at_inside_the_interval() {
    let record = seeded_run(HashEvery::Checkpoints, EngineKind::Tree).record();
    let mut other = record.clone();
    other.log.inputs[2].payload = wb_run::Payload::Value(json("-2"));
    let runs = (
        (replay_start(ck(), &record, RunOptions::default()).unwrap(), &record),
        (replay_start(ck(), &other, RunOptions::default()).unwrap(), &other),
    );
    let found = bisect(runs.0, runs.1, interval()).unwrap().expect("the runs differ");
    assert_eq!((found.index, found.t), (6, s(3, 4)));
    assert_ne!(found.first, found.second);
    // the oracle: the per-step runs of both seeds first differ at the same step
    let every = seeded_run(HashEvery::Step, EngineKind::Tree);
    let mut per_step_other = Run::start(
        ck(),
        "walker",
        RunOptions {
            seed: 9,
            ..RunOptions::default()
        },
    )
    .unwrap();
    for i in other.log.inputs.iter().cloned() {
        per_step_other.input(i).unwrap();
    }
    per_step_other.run_until(s(3, 2)).unwrap();
    let first_differing = every
        .hashes()
        .iter()
        .zip(per_step_other.hashes())
        .position(|(x, y)| x.hash != y.hash)
        .unwrap();
    assert_eq!(first_differing, found.index);
    assert_eq!(found.first, every.hashes()[found.index].hash.unwrap());
}

#[test]
fn bisect_finds_nothing_when_both_runs_agree_through_the_interval() {
    let record = seeded_run(HashEvery::Checkpoints, EngineKind::Tree).record();
    let ir = RunOptions {
        engine: EngineKind::Ir,
        ..RunOptions::default()
    };
    let runs = (
        (replay_start(ck(), &record, RunOptions::default()).unwrap(), &record),
        (replay_start(ck(), &record, ir).unwrap(), &record),
    );
    assert_eq!(bisect(runs.0, runs.1, interval()).unwrap(), None);
}

const TRAP: &str = r#"
pub builder B { n: int = 0 }
record S { xs: [int] = [int]() }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B) {
    st.xs.push(1)
    if st.xs.count == 3 { st.xs.push(st.xs[7]) }
  }
}
pub let b = B()
"#;

fn trapped(hash_every: HashEvery, engine: EngineKind) -> Run<'static> {
    let options = RunOptions {
        hash_every,
        engine,
        // one checkpoint, at the first step: the stop is what hashes the step before it
        checkpoint_every: Seconds::new(100, 1).unwrap(),
        c: Some(crate::common::c_backend()),
        ..RunOptions::default()
    };
    let mut run = Run::start(checked(TRAP), "b", options).unwrap();
    assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
    assert!(run.run_until(s(5, 1)).is_err());
    run
}

#[test]
fn a_stop_keeps_the_hash_of_the_last_good_step_on_every_engine() {
    let every = trapped(HashEvery::Step, EngineKind::Tree);
    for engine in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir, EngineKind::C] {
        let run = trapped(HashEvery::Checkpoints, engine);
        let hashes: Vec<Option<[u8; 32]>> = run.record().hashes.iter().map(|h| h.hash).collect();
        let want: Vec<Option<[u8; 32]>> = every.hashes().iter().map(|h| h.hash).collect();
        assert_eq!(hashes.len(), 2, "{engine:?}");
        // the step at 1 is no checkpoint: only the stop kept its hash, from the state recovery put back
        assert_eq!(hashes, want, "{engine:?}");
        assert!(
            run.hashes()[1].hash.is_some(),
            "{engine:?}: sealed at the stop, not at the record"
        );
        let rp = replay(
            checked(TRAP),
            &run.record(),
            RunOptions {
                engine,
                c: Some(crate::common::c_backend()),
                ..RunOptions::default()
            },
        )
        .unwrap();
        assert!(rp.diverged.is_none(), "{engine:?}: {:?}", rp.diverged);
        assert_eq!(rp.run.engine().used, engine, "{:?}", rp.run.engine().reason);
    }
}

#[test]
fn a_rebuild_keeps_the_hash_of_the_state_it_replaces() {
    let text = crate::rebuild::text(crate::rebuild::TICK, 1, "0...100");
    let edit = crate::rebuild::text(crate::rebuild::TICK, 2, "0...100");
    let src = crate::rebuild::source(&text);
    let run_of = |hash_every| {
        let options = RunOptions {
            hash_every,
            checkpoint_every: Seconds::new(100, 1).unwrap(),
            ..RunOptions::default()
        };
        let mut run = Run::start_source(&src, "b", options).unwrap();
        run.input(Input::rebuild(s(7, 8), &edit)).unwrap();
        run.run_until(s(2, 1)).unwrap();
        run
    };
    let sparse = run_of(HashEvery::Checkpoints).record();
    let every = run_of(HashEvery::Step).record();
    // steps at 0 (the checkpoint), then 1/4, 1/2 and 3/4 before the rebuild at 7/8: the one at 3/4 is the last
    // before it, so it keeps its hash, and the end is the last of all
    let at: Vec<(String, bool)> = sparse.hashes.iter().map(|h| (h.t.text(), h.hash.is_some())).collect();
    assert!(at.iter().any(|(t, kept)| t == "3/4" && *kept), "{at:?}");
    assert!(at.iter().filter(|(_, kept)| *kept).count() == 3, "{at:?}");
    for (a, b) in sparse.hashes.iter().zip(&every.hashes) {
        assert!(a.hash.is_none() || a.hash == b.hash);
    }
    assert_eq!(sparse.rebuild_inits, every.rebuild_inits);
    let rp = wb_run::replay_source(&src, &sparse, RunOptions::default()).unwrap();
    assert!(rp.diverged.is_none(), "{:?}", rp.diverged);
}

#[test]
fn a_rewind_and_the_run_forward_make_a_record_that_replays() {
    let mut run = seeded_run(HashEvery::Checkpoints, EngineKind::Tree);
    run.rewind(s(1, 2), Later::Drop).unwrap();
    run.run_until(s(5, 2)).unwrap();
    let record = run.record();
    assert!(kept(&record).len() < record.hashes.len());
    let rp = replay(ck(), &record, Default::default()).unwrap();
    assert!(rp.diverged.is_none(), "{:?}", rp.diverged);
}

#[test]
fn the_unsealed_steps_of_a_sparse_run_stay_unhashed_until_something_asks() {
    let run = seeded_run(HashEvery::Checkpoints, EngineKind::Tree);
    let held: Vec<&StepHash> = run.hashes().iter().collect();
    assert_eq!(
        held.iter().filter(|h| h.hash.is_some()).count(),
        2,
        "the last is hashed by `record`"
    );
    assert!(run.hashes()[12].hash.is_none());
    assert!(run.record().hashes[12].hash.is_some());
}

/// The designed camera, tapped on nine instants of one second, with `hash_every`; its parts step at 0 and at each tap.
fn camera_tapped(hash_every: HashEvery) -> wb_run::WorkbenchRun<'static> {
    let mut run = crate::composed_rebuild::camera_run(RunOptions {
        hash_every,
        ..RunOptions::default()
    });
    for k in 1..=9 {
        let x = format!(r#"{{"x": 0.{k}}}"#);
        run.input(Input::event(s(k, 10), "stage.tap", json(&x)))
            .expect("logged");
    }
    run.input(Input::event(s(3, 2), "stage.tap", json(r#"{"x": 0.5}"#)))
        .expect("logged");
    run.run_until(s(2, 1));
    run
}

fn composed_kept(record: &wb_run::WorkbenchRecord) -> usize {
    record
        .instants
        .iter()
        .flat_map(|i| i.parts.iter())
        .filter(|(_, h)| h.is_some())
        .count()
}

#[test]
fn a_composed_run_keeps_part_hashes_at_checkpoints_and_the_end_and_replays() {
    let every = camera_tapped(HashEvery::Step).record();
    let sparse = camera_tapped(HashEvery::Checkpoints).record();
    assert_eq!(sparse.hash_every, HashEvery::Checkpoints);
    let total: usize = every.instants.iter().map(|i| i.parts.len()).sum();
    assert_eq!(composed_kept(&every), total);
    assert!(composed_kept(&sparse) < total, "some steps keep no hash");
    assert!(composed_kept(&sparse) > 0);
    for (a, b) in sparse.instants.iter().zip(&every.instants) {
        assert_eq!(a.t, b.t);
        for ((p, x), (q, y)) in a.parts.iter().zip(&b.parts) {
            assert_eq!(p, q);
            assert!(
                x.is_none() || x == y,
                "a kept hash is the per-step run's: {p} at {}",
                a.t.text()
            );
        }
    }
    // the last step of each part is hashed: the end
    let last = sparse.instants.last().unwrap();
    assert!(last.parts.iter().all(|(_, h)| h.is_some()));
    let text = sparse.to_text();
    assert!(text.contains(r#""hashEvery":"checkpoints""#));
    let back = wb_run::WorkbenchRecord::from_json(&wb_base::parse(&text).unwrap()).unwrap();
    assert_eq!(back, sparse);
    crate::composed_rebuild::replays_camera_record(&sparse, "a sparse camera record");
    crate::composed_rebuild::replays_camera_record(&every, "a per-step camera record");
}

#[test]
fn a_composed_sparse_record_with_a_changed_hash_diverges_and_a_per_step_one_still_does() {
    let mut sparse = camera_tapped(HashEvery::Checkpoints).record();
    let (i, j) = sparse
        .instants
        .iter()
        .enumerate()
        .flat_map(|(i, x)| (0..x.parts.len()).map(move |j| (i, j)))
        .find(|&(i, j)| sparse.instants[i].parts[j].1.is_some())
        .unwrap();
    sparse.instants[i].parts[j].1.as_mut().unwrap()[0] ^= 1;
    let r = crate::composed_rebuild::replay_camera_record(&sparse);
    assert_eq!(r.diverged.expect("diverges").code, "N005");
}

#[test]
fn a_composed_changed_end_hash_names_the_interval_of_steps_that_kept_none() {
    let mut sparse = camera_tapped(HashEvery::Checkpoints).record();
    let last = sparse.instants.last_mut().unwrap();
    let part = last.parts[0].0.clone();
    last.parts[0].1.as_mut().unwrap()[0] ^= 1;
    let e = crate::composed_rebuild::replay_camera_record(&sparse)
        .diverged
        .expect("diverges");
    assert_eq!(e.code, "N005");
    assert!(e.message.contains(&format!("differing: {part}")), "{}", e.message);
    assert!(e.message.contains("first differing interval"), "{}", e.message);
}

fn camera_start(record: &wb_run::WorkbenchRecord) -> wb_run::WorkbenchRun<'static> {
    use bench_check::MemorySources;
    let m: &'static MemorySources = Box::leak(Box::new(crate::composed_rebuild::camera_sources()));
    let text: &'static str = Box::leak(crate::composed::CAMERA.to_string().into_boxed_str());
    let f = crate::composed::camera();
    wb_run::replay_workbench_start_source(
        &wb_run::Source::new(m, "main.bench", text),
        &f.composed,
        record,
        RunOptions::default(),
    )
    .unwrap()
}

/// A composed record cannot say which step inside its interval went wrong either, but two runs of the interval can:
/// the same log with one tap moved, rerun per step, first differ at the instant that tap applies.
#[test]
fn bisect_names_the_part_and_instant_of_a_composed_interval() {
    let every = camera_tapped(HashEvery::Step).record();
    let mut sparse = camera_tapped(HashEvery::Checkpoints).record();
    let last = sparse.instants.last_mut().unwrap();
    let part = last.parts[0].0.clone();
    last.parts[0].1.as_mut().unwrap()[0] ^= 1;
    let interval = crate::composed_rebuild::replay_camera_record(&sparse)
        .interval
        .expect("a hash differs");
    assert_eq!(interval.part, part);
    // the same log with the fifth tap (at 0.5 s) moved
    let mut other = sparse.clone();
    let moved = other.inputs.iter().position(|i| i.t == s(1, 2)).expect("a tap at 1/2");
    other.inputs[moved].payload = wb_run::Payload::Value(json(r#"{"x": 0.95}"#));
    let found = wb_run::bisect_workbench(
        (camera_start(&sparse), &sparse),
        (camera_start(&other), &other),
        None,
        &interval,
    )
    .unwrap();
    // the oracle: per-step records of both logs, the first instant in the interval where the part's hash differs
    let mut every_other = every.clone();
    every_other.inputs[moved].payload = wb_run::Payload::Value(json(r#"{"x": 0.95}"#));
    let mut run = crate::composed_rebuild::camera_run(RunOptions::default());
    for i in every_other.inputs.iter().cloned() {
        run.input(i).unwrap();
    }
    run.run_until(s(2, 1));
    let other_every = run.record();
    let hash_at =
        |r: &wb_run::WorkbenchRecord, k: usize| r.instants[k].parts.iter().find(|(p, _)| *p == part).map(|(_, h)| *h);
    let want = (interval.first..=interval.last).find(|&k| hash_at(&every, k) != hash_at(&other_every, k));
    let found = found.expect("the runs differ");
    assert_eq!(Some(found.instant), want, "{found:?}");
    assert_eq!(found.part, part);
}

/// Remove every `"hash":"<64 hex>"` member from a record's text.
fn strip_hashes(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(r#","hash":""#) {
        out.push_str(&rest[..i]);
        let after = &rest[i + 9..];
        rest = &after[after.find('"').unwrap() + 1..];
    }
    out.push_str(rest);
    out
}

#[test]
fn a_per_step_record_without_its_step_hashes_is_refused_reading_and_a_sparse_one_reads() {
    for (hash_every, refused) in [(HashEvery::Step, true), (HashEvery::Checkpoints, false)] {
        let text = strip_hashes(&seeded_run(hash_every, EngineKind::Tree).record().to_text());
        assert!(!text.contains(r#""hash":"#));
        let read = RunRecord::from_json(&wb_base::parse(&text).unwrap());
        match (refused, read) {
            (true, Err(why)) => assert!(why.contains("$.hashes[0].hash"), "names the step: {why}"),
            (false, Ok(_)) => {}
            (refused, read) => panic!("{hash_every:?}: refused {refused}, got {:?}", read.map(|_| ())),
        }
    }
}

#[test]
fn a_per_step_composed_record_without_a_part_hash_is_refused_reading() {
    for (hash_every, refused) in [(HashEvery::Step, true), (HashEvery::Checkpoints, false)] {
        let text = camera_tapped(hash_every).record().to_text();
        // in the instants, `["part","<hash>"]` becomes `["part"]`
        let from = text.find(r#""instants""#).unwrap();
        let mut cut = text[..from].to_string();
        let mut rest = &text[from..];
        while let Some(i) = rest.find(r#"",""#) {
            let after = &rest[i + 3..];
            if after.len() > 65 && after.as_bytes()[64] == b'"' && after[..64].bytes().all(|b| b.is_ascii_hexdigit()) {
                cut.push_str(&rest[..i + 1]);
                rest = &after[65..];
            } else {
                cut.push_str(&rest[..i + 3]);
                rest = after;
            }
        }
        cut.push_str(rest);
        let read = wb_run::WorkbenchRecord::from_json(&wb_base::parse(&cut).unwrap());
        match (refused, read) {
            (true, Err(why)) => assert!(why.contains("$.instants["), "names the step: {why}"),
            (false, Ok(_)) => {}
            (refused, read) => panic!("{hash_every:?}: refused {refused}, got {:?}", read.map(|_| ())),
        }
    }
}

#[test]
fn a_sparse_record_whose_final_step_keeps_no_hash_does_not_replay() {
    let mut record = seeded_run(HashEvery::Checkpoints, EngineKind::Tree).record();
    record.hashes.last_mut().unwrap().hash = None;
    let e = replay(ck(), &record, Default::default())
        .unwrap()
        .diverged
        .expect("refused");
    assert_eq!(e.code, "N005");
    assert!(e.message.contains("final step"), "{}", e.message);
    // a per-step record is judged step by step, as before
    let ok = seeded_run(HashEvery::Step, EngineKind::Tree).record();
    assert!(replay(ck(), &ok, Default::default()).unwrap().diverged.is_none());
}

#[test]
fn a_sparse_composed_record_whose_part_keeps_no_final_hash_does_not_replay() {
    let mut record = camera_tapped(HashEvery::Checkpoints).record();
    let last = record.instants.last_mut().unwrap();
    last.parts[0].1 = None;
    let e = crate::composed_rebuild::replay_camera_record(&record)
        .diverged
        .expect("refused");
    assert_eq!(e.code, "N005");
    assert!(e.message.contains("final step"), "{}", e.message);
}
