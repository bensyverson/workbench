//! The run log, the record, and replay by state hashes (the retired JS run module: "A run is a pure function of the
//! composed record, the params and the input log. Replay compares every instant's state hashes").

use crate::common;
use crate::seeded;
use common::{checked, json, s};
use wb_run::{Input, Run, RunOptions, RunRecord, replay};

const GOLDEN: &str = "tests/golden/seeded.txt";

fn seeded_run() -> Run<'static> {
    let ck = checked(seeded::SOURCE.trim_start_matches("bench 1\n"));
    let mut run = Run::start(
        ck,
        "walker",
        RunOptions {
            seed: 9,
            ..RunOptions::default()
        },
    )
    .unwrap();
    run.input(Input::event(s(1, 4), "push", json(r#"{"force": 1}"#)))
        .unwrap();
    run.input(Input::param(s(1, 2), "friction", json("0.25"))).unwrap();
    run.input(Input::value(s(3, 4), "wind", json("-1"))).unwrap();
    run.input(Input::event(s(1, 1), "stop", json("null"))).unwrap();
    run.run_until(s(3, 2)).unwrap();
    run
}

#[test]
fn a_seeded_runs_replay_gives_the_same_hash_at_every_instant() {
    let run = seeded_run();
    assert_eq!(run.hashes().len(), 13);
    let rp = replay(run_ck(), &run.record(), Default::default()).unwrap();
    assert!(rp.diverged.is_none(), "{:?}", rp.diverged);
    assert_eq!(rp.run.hashes(), run.hashes());
    assert_eq!(rp.run.t(), run.t());
}

fn run_ck() -> &'static bench_check::Checked {
    checked(seeded::SOURCE.trim_start_matches("bench 1\n"))
}

#[test]
fn the_record_reads_back_from_its_json_as_it_was() {
    let record = seeded_run().record();
    let back = RunRecord::from_json(&wb_base::parse(&record.to_text()).unwrap()).unwrap();
    assert_eq!(back, record);
    assert!(record.to_text().contains(r#""format":"wb-run-record""#));
}

#[test]
fn the_log_lists_each_instants_inputs_by_their_place_in_the_log() {
    let run = seeded_run();
    let at: Vec<(String, Vec<usize>)> = run
        .hashes()
        .iter()
        .filter(|h| !h.inputs.is_empty())
        .map(|h| (h.t.text(), h.inputs.clone()))
        .collect();
    assert_eq!(
        at,
        [
            ("1/4".to_string(), vec![0]),
            ("1/2".to_string(), vec![1]),
            ("3/4".to_string(), vec![2]),
            ("1/1".to_string(), vec![3]),
        ]
    );
}

#[test]
fn a_changed_hash_is_a_divergence_at_its_instant() {
    let mut record = seeded_run().record();
    record.hashes[5].hash.as_mut().expect("hashed")[0] ^= 1;
    let e = replay(run_ck(), &record, Default::default()).unwrap().diverged.unwrap();
    assert_eq!((e.code, e.t), ("N005", Some(s(5, 8))), "{e:?}");
    let mut record = seeded_run().record();
    record.init[0] ^= 1;
    let e = replay(run_ck(), &record, Default::default()).unwrap().diverged.unwrap();
    assert_eq!((e.code, e.t), ("N005", None), "{e:?}");
}

#[test]
fn a_changed_log_input_is_a_divergence_where_its_effect_shows() {
    let mut record = seeded_run().record();
    record.log.inputs[2].payload = wb_run::Payload::Value(json("-2"));
    let e = replay(run_ck(), &record, Default::default()).unwrap().diverged.unwrap();
    assert_eq!((e.code, e.t), ("N005", Some(s(3, 4))), "{e:?}");
}

#[test]
fn a_record_with_more_or_fewer_instants_diverges() {
    let mut record = seeded_run().record();
    record.hashes.pop();
    let e = replay(run_ck(), &record, Default::default()).unwrap().diverged.unwrap();
    assert_eq!(e.code, "N005");
    let mut record = seeded_run().record();
    record.t = s(2, 1);
    let e = replay(run_ck(), &record, Default::default()).unwrap().diverged.unwrap();
    assert_eq!(e.code, "N005");
}

#[test]
fn a_log_input_the_program_refuses_is_an_error_not_a_divergence() {
    let mut record = seeded_run().record();
    record.log.inputs[1].payload = wb_run::Payload::Value(json("7"));
    let e = replay(run_ck(), &record, Default::default()).err().unwrap();
    assert_eq!(e.code, "N008");
}

#[test]
fn a_run_that_stopped_replays_to_the_same_stop() {
    let src = r#"
pub builder B { n: int = 0 }
record S { xs: [int] = [int]() }
record Go { k: int }
pub language B {
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B, go: [Go max 1]) {
    for g in go { st.xs.push(st.xs[g.k]) }
    st.xs.push(1)
  }
}
pub let b = B()
"#;
    let ck = checked(src);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.input(Input::event(s(1, 1), "go", json(r#"{"k": 5}"#))).unwrap();
    assert!(run.run_until(s(2, 1)).is_err());
    let record = run.record();
    assert_eq!(record.stopped, Some(s(1, 1)));
    let rp = replay(ck, &record, Default::default()).unwrap();
    assert!(rp.diverged.is_none(), "{:?}", rp.diverged);
}

/// The scenario the wasm build runs too (`tests/wasm/replay.test.mjs`): its text is pinned, so the
/// wasm's text matching the golden shows the same hashes natively and in wasm.
#[test]
fn the_seeded_scenario_gives_its_golden_hashes() {
    let text = seeded::run_text();
    assert!(text.ends_with("replay: same hashes\n"), "{text}");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(GOLDEN);
    if std::env::var("WB_WRITE_GOLDEN").is_ok() {
        std::fs::write(&path, &text).unwrap();
    }
    let golden = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(text, golden, "rewrite with WB_WRITE_GOLDEN=1 after reading the diff");
}

/// Replay compares the inputs each instant applied, not only its hash (issue 2l5qzg): a record
/// whose step names other log entries than the run applied there diverges at that instant.
#[test]
fn a_changed_list_of_an_instants_inputs_is_a_divergence_at_its_instant() {
    let mut record = seeded_run().record();
    let k = record.hashes.iter().position(|h| h.inputs == [1]).unwrap();
    let at = record.hashes[k].t;
    record.hashes[k].inputs = vec![0, 1];
    let d = replay(run_ck(), &record, Default::default())
        .unwrap()
        .diverged
        .expect("diverges");
    assert_eq!((d.code, d.t), ("N005", Some(at)), "{d:?}");
    assert!(d.message.contains("inputs"), "{d:?}");
}
