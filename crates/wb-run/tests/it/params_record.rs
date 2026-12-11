//! Leaf io4G2y (issue EWZCld): a record carries the params in force at the start, by name, and one
//! hash of the params after each landed rebuild; a replay compares them before `init`. A param no
//! state hook reads (a `text` hook, a view) moves no hash, so only the record's params show it.

use crate::common::{checked, json, s};
use crate::composed::{CAMERA, LENSBENCH, SCENE, camera_inputs};
use crate::rebuild::{TICK, source, start, text};
use bench_check::MemorySources;
use std::collections::BTreeMap;
use wb_run::{
    EngineKind, Input, Later, Phase, Run, RunOptions, RunRecord, WorkbenchRecord, WorkbenchRun, replay, replay_source,
    replay_workbench,
};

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

const NO_PARAMS: &str = r#"
pub builder B { x: int = 0 }
record State { total: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.total += 1 }
}
pub let b = B()
"#;

fn with_default(src: &str, n: i64) -> String {
    src.replace("param(1, in", &format!("param({n}, in"))
}

fn record_of(src: &str, until: i64) -> RunRecord {
    let mut run = Run::start(checked(src), "b", RunOptions::default()).unwrap();
    run.run_until(s(until, 1)).unwrap();
    run.record()
}

fn read(text: &str) -> RunRecord {
    RunRecord::from_json(&wb_base::parse(text).unwrap()).unwrap()
}

fn params(pairs: &[(&str, f64)]) -> Option<BTreeMap<String, f64>> {
    Some(pairs.iter().map(|(n, x)| (n.to_string(), *x)).collect())
}

#[test]
fn a_replay_on_another_default_of_a_param_only_text_reads_diverges_and_names_it() {
    let rec = record_of(&with_default(GAIN_IN_TEXT_ONLY, 3), 1);
    assert_eq!(rec.params, params(&[("gain", 3.0)]));
    let r = replay(checked(GAIN_IN_TEXT_ONLY), &rec, RunOptions::default()).unwrap();
    let e = r.diverged.expect("the params differ");
    assert_eq!(e.code, "N005");
    assert_eq!(e.message, "the param `gain` is 1 in the replay and 3 in the record");
    assert_eq!(e.t, None);
}

#[test]
fn the_same_default_replays_ok() {
    let rec = record_of(GAIN_IN_TEXT_ONLY, 1);
    let r = replay(checked(GAIN_IN_TEXT_ONLY), &rec, RunOptions::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
}

#[test]
fn the_start_value_is_compared_not_the_one_an_input_set() {
    let mut run = Run::start(checked(&with_default(GAIN_IN_TEXT_ONLY, 3)), "b", RunOptions::default()).unwrap();
    run.input(Input::param(s(1, 2), "gain", json("1"))).unwrap();
    run.run_until(s(1, 1)).unwrap();
    let rec = run.record();
    assert_eq!(rec.params, params(&[("gain", 3.0)]), "the default, not the set value");
    let r = replay(checked(GAIN_IN_TEXT_ONLY), &rec, RunOptions::default()).unwrap();
    assert!(r.diverged.is_some_and(|e| e.message.contains("`gain`")));
    let same = replay(
        checked(&with_default(GAIN_IN_TEXT_ONLY, 3)),
        &rec,
        RunOptions::default(),
    )
    .unwrap();
    assert!(same.diverged.is_none(), "{:?}", same.diverged);
}

#[test]
fn a_record_round_trips() {
    let mut rec = record_of(&with_default(GAIN_IN_TEXT_ONLY, 3), 1);
    rec.rebuild_params = Some(vec![[7; 32]]);
    assert_eq!(read(&rec.to_text()), rec);
}

#[test]
fn a_record_without_the_params_loads_is_not_compared_and_writes_back_the_same_bytes() {
    let rec = record_of(&with_default(GAIN_IN_TEXT_ONLY, 3), 1);
    let text = rec.to_text();
    // A record from before the params (and before the rebuild marks): neither key.
    let start = text.find("\"params\":{").expect("written");
    let end = start + text[start..].find("},").unwrap() + 2;
    let mut old = format!("{}{}", &text[..start], &text[end..]);
    let start = old.find("\"rebuildInits\":[").expect("written");
    let end = start + old[start..].find("],").unwrap() + 2;
    old = format!("{}{}", &old[..start], &old[end..]);
    assert!(!old.contains("params") && !old.contains("rebuildInits"), "{old}");
    let loaded = read(&old);
    assert_eq!(loaded.params, None);
    assert_eq!(loaded.rebuild_inits, None);
    assert_eq!(loaded.to_text(), old, "no key it never had, null included");
    let r = replay(checked(GAIN_IN_TEXT_ONLY), &loaded, RunOptions::default()).unwrap();
    assert!(r.diverged.is_none(), "not compared: {:?}", r.diverged);
}

#[test]
fn a_record_with_no_rebuild_marks_writes_no_null_for_them() {
    let mut rec = record_of(GAIN_IN_TEXT_ONLY, 1);
    rec.rebuild_inits = None;
    assert!(!rec.to_text().contains("rebuildInits"), "{}", rec.to_text());
}

#[test]
fn a_malformed_params_is_refused() {
    let text = record_of(&with_default(GAIN_IN_TEXT_ONLY, 3), 1).to_text();
    for bad in [r#""params":[]"#, r#""params":{"gain":"x"}"#] {
        let t = text.replace(r#""params":{"gain":3}"#, bad);
        assert_ne!(t, text);
        let e = RunRecord::from_json(&wb_base::parse(&t).unwrap()).expect_err("refused");
        assert!(e.starts_with("$.params"), "{e}");
    }
}

#[test]
fn a_program_that_gained_or_lost_a_param_is_a_difference() {
    // the record has no param the replay has
    let rec = record_of(NO_PARAMS, 1);
    assert_eq!(
        rec.params,
        params(&[]),
        "a Program with no params writes an empty object"
    );
    assert!(rec.to_text().contains(r#""params":{}"#));
    let r = replay(checked(GAIN_IN_TEXT_ONLY), &rec, RunOptions::default()).unwrap();
    assert_eq!(
        r.diverged.expect("diverged").message,
        "the replay has a param `gain` the record lacks"
    );
    // the replay lacks one the record has
    let rec = record_of(GAIN_IN_TEXT_ONLY, 1);
    let r = replay(checked(NO_PARAMS), &rec, RunOptions::default()).unwrap();
    assert_eq!(
        r.diverged.expect("diverged").message,
        "the record has a param `gain` the replay lacks"
    );
}

#[test]
fn a_rewind_keeps_the_start_params_and_the_record_replays() {
    let src = with_default(GAIN_IN_TEXT_ONLY, 3);
    for later in [Later::Drop, Later::Keep] {
        let mut run = Run::start(checked(&src), "b", RunOptions::default()).unwrap();
        run.input(Input::param(s(1, 2), "gain", json("5"))).unwrap();
        run.run_until(s(1, 1)).unwrap();
        run.rewind(s(1, 4), later).unwrap();
        let rec = run.record();
        assert_eq!(rec.params, params(&[("gain", 3.0)]), "{later:?}");
        let r = replay(checked(&src), &rec, RunOptions::default()).unwrap();
        assert!(r.diverged.is_none(), "{later:?}: {:?}", r.diverged);
    }
}

#[test]
fn a_build_time_param_rebuild_leaves_the_start_params_and_the_run_replays() {
    let src = source(&text(TICK, 1, "0...100"));
    let mut run = start(&src, s(1, 2));
    run.input(Input::param(s(5, 4), "boost", json("20"))).unwrap();
    run.run_until(s(3, 2)).unwrap();
    assert_eq!(
        run.revision(),
        2,
        "boost is read by a constant: the Program was built again"
    );
    let rec = run.record();
    assert_eq!(rec.params, params(&[("boost", 10.0), ("gain", 1.0)]));
    assert_eq!(rec.rebuild_params.as_ref().map(Vec::len), Some(1));
    let r = replay_source(&src, &rec, RunOptions::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
}

fn edited() -> String {
    text(TICK, 1, "0...100").replace("State(total: base)", "State(total: base + 7)")
}

#[test]
fn a_hash_of_the_params_is_kept_for_each_landed_rebuild() {
    let src = source(&text(TICK, 1, "0...100"));
    let mut run = start(&src, s(1, 2));
    assert_eq!(run.record().rebuild_params, None, "no rebuild, no key");
    assert!(!run.record().to_text().contains("rebuildParams"));
    // a drag's preview lands as a rebuild too
    run.input(Input::rebuild(s(1, 8), &edited())).unwrap();
    run.input(Input::rebuild(s(3, 8), &edited().replace("base + 7", "base + 9")).with_phase(Phase::Preview))
        .unwrap();
    run.input(Input::rebuild(s(5, 8), &edited().replace("base + 7", "base + 11")))
        .unwrap();
    run.run_until(s(3, 4)).unwrap();
    let rec = run.record();
    let marks = rec.rebuild_inits.as_ref().unwrap().len();
    assert_eq!(marks, 3);
    assert_eq!(
        rec.rebuild_params.as_ref().map(Vec::len),
        Some(marks),
        "one per landed rebuild"
    );
    assert_eq!(read(&rec.to_text()), rec);
    let r = replay_source(&src, &rec, RunOptions::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
}

#[test]
fn a_rebuild_mark_that_differs_is_n005_naming_the_rebuild() {
    let src = source(&text(TICK, 1, "0...100"));
    let mut run = start(&src, s(1, 2));
    run.input(Input::rebuild(s(1, 8), &edited())).unwrap();
    run.run_until(s(1, 4)).unwrap();
    let mut rec = run.record();
    rec.rebuild_params = Some(vec![[9; 32]]);
    let e = replay_source(&src, &rec, RunOptions::default())
        .unwrap()
        .diverged
        .expect("diverged");
    assert_eq!(e.code, "N005");
    assert_eq!(e.message, "the params in force after the rebuild at 1/8 differ");
    // a record without the marks is not compared
    rec.rebuild_params = None;
    let r = replay_source(&src, &rec, RunOptions::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
}

#[test]
fn a_record_made_on_the_tree_replays_with_the_same_params_on_every_engine() {
    let src = with_default(GAIN_IN_TEXT_ONLY, 3);
    let rec = record_of(&src, 1);
    for engine in [EngineKind::Ir, EngineKind::Lir, EngineKind::C] {
        let options = RunOptions {
            engine,
            c: Some(crate::common::c_backend()),
            ..RunOptions::default()
        };
        let r = replay(checked(&src), &rec, options).unwrap();
        assert!(r.diverged.is_none(), "{engine:?}: {:?}", r.diverged);
        assert_eq!(r.run.engine().used, engine, "{:?}", r.run.engine().reason);
        let r = replay(checked(GAIN_IN_TEXT_ONLY), &rec, options).unwrap();
        assert_eq!(r.run.engine().used, engine, "{:?}", r.run.engine().reason);
        assert!(r.diverged.is_some(), "{engine:?}");
    }
}

// ---- a workbench: each part's params ----

fn camera_with(fnumber: &str) -> crate::composed::Fixture {
    let m = MemorySources::new()
        .with_package("lensbench", LENSBENCH)
        .with_package("scene", SCENE);
    let entry = CAMERA.replace("fnumber = param(2.0,", &format!("fnumber = param({fnumber},"));
    assert_ne!(entry, CAMERA);
    crate::composed::fixture(&m, &entry, "camera")
}

fn camera_record(f: &crate::composed::Fixture) -> WorkbenchRecord {
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap();
    for i in camera_inputs() {
        run.input(i).expect("logged");
    }
    run.run_until(s(2, 1));
    run.record()
}

#[test]
fn a_workbench_record_carries_each_parts_params_and_a_changed_default_names_the_part() {
    let was = camera_with("5.6");
    let rec = camera_record(&was);
    let params = rec.params.clone().expect("a new record carries them");
    assert_eq!(params.len(), was.composed.parts.len());
    assert!(params.values().any(|p| p.get("fnumber") == Some(&5.6)), "{params:?}");
    assert_eq!(WorkbenchRecord::from_json(&rec.to_json()).unwrap(), rec);
    let now = camera_with("2.1");
    let e = replay_workbench(&now.ck, &now.composed, &rec, RunOptions::default())
        .unwrap()
        .diverged
        .expect("diverged");
    assert_eq!(e.code, "N005");
    assert!(
        e.message.starts_with("part `")
            && e.message
                .contains("the param `fnumber` is 2.1 in the replay and 5.6 in the record"),
        "{}",
        e.message
    );
    // an old record (no key) replays and writes back as it was
    let mut old = rec.clone();
    old.params = None;
    assert!(!old.to_text().contains("\"params\""));
    let r = replay_workbench(&was.ck, &was.composed, &old, RunOptions::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    let r = replay_workbench(&was.ck, &was.composed, &rec, RunOptions::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
}

// ---- a workbench that is not a founding example: the Lens Bench ----

const LENS_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/lens-bench/");

fn lens_sources() -> MemorySources {
    let mut m = MemorySources::new();
    for pkg in ["lensbench", "scene"] {
        let mut files: Vec<(String, String)> = std::fs::read_dir(format!("{LENS_ROOT}packages/{pkg}"))
            .expect("the package")
            .map(|e| e.expect("an entry").path())
            .filter(|p| p.extension().is_some_and(|x| x == "bench"))
            .map(|p| {
                let text = std::fs::read_to_string(&p).expect("a file");
                (p.file_name().expect("a name").to_string_lossy().into_owned(), text)
            })
            .collect();
        files.sort();
        let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        m = m.with_package_files(pkg, &refs);
    }
    m
}

fn lens_fixture(entry: &str) -> crate::composed::Fixture {
    crate::composed::fixture(&lens_sources(), entry, "lensBench")
}

#[test]
fn the_lens_benchs_object_distance_default_changing_between_record_and_replay_is_seen() {
    let entry = std::fs::read_to_string(format!("{LENS_ROOT}lens-bench.bench")).expect("the workbench");
    let was = lens_fixture(&entry);
    let rec = {
        let mut run = WorkbenchRun::start(&was.ck, &was.composed, RunOptions::default()).unwrap();
        run.run_until(s(1, 2));
        run.record()
    };
    let now = lens_fixture(&entry.replace("param(1000000.0,", "param(900000.0,"));
    let e = replay_workbench(&now.ck, &now.composed, &rec, RunOptions::default())
        .unwrap()
        .diverged
        .expect("the f-number differs");
    assert_eq!(e.code, "N005");
    // (this build's state reads `objdist` too, so `init` differs as well: the param is named first)
    assert!(
        e.message.starts_with("part `design`: ")
            && e.message
                .contains("the param `objdist` is 900000 in the replay and 1000000 in the record"),
        "{}",
        e.message
    );
    let r = replay_workbench(&was.ck, &was.composed, &rec, RunOptions::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
}
