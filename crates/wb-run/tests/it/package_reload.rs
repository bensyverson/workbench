//! A package's code reloads in place on the composed run's timeline (leaf `9fvyzh`, stage 3 of the
//! package-edits draft): an edit of one package's files restarts only the parts of that package, the
//! timeline keeps its past, an edit of a package's `ui` blocks alone restarts nothing, and a replay of a
//! log with such edits matches. A version of the packages is named in the rebuild input; the host holds
//! every version's files.

use crate::composed::*;
use bench_check::MemorySources;
use wb_run::{EngineKind, Input, InputKind, Later, RunOptions, Source, Taken, WorkbenchRun, replay_workbench_source};

/// The relay package with every `Relay` renamed `Relay2`: a second package of the same shape.
fn relay2(edit: &str) -> String {
    let text = RELAY.replace("Relay", "Relay2");
    if edit.is_empty() {
        text
    } else {
        text.replace("st.heard = warm", edit)
    }
}

const PAIR: &str = "bench 1
use workbench { Workbench }
use relay { Relay }
use relay2 { Relay2 }
let gain = param(1.0, in: 0.0...100.0)
let a = Relay().gain(gain).rate(1.0)
let b = Relay2().gain(gain).rate(1.0)
pub let w = Workbench()
  .part(a)
  .part(b)
  .show(a)
";

fn pair_sources(edit: &str) -> MemorySources {
    MemorySources::new()
        .with_package("relay", RELAY)
        .with_package("relay2", &relay2(edit))
}

/// A run of `PAIR` over the unedited packages, with the edited version `v2` held for the rebuild.
fn pair_run(engine: EngineKind) -> WorkbenchRun<'static> {
    let base: &'static MemorySources = Box::leak(Box::new(pair_sources("")));
    let v2: &'static MemorySources = Box::leak(Box::new(pair_sources("st.heard = warm + 7.0")));
    let f = fixture(base, PAIR, "w");
    let options = RunOptions {
        engine,
        ..RunOptions::default()
    };
    let mut run = WorkbenchRun::start_source(&Source::new(base, "main.bench", PAIR), &f.composed, options)
        .unwrap_or_else(|e| panic!("{e:?}"));
    run.add_version("v2", v2);
    run
}

fn heard(run: &WorkbenchRun, part: &str) -> f64 {
    run.state_json(part)
        .and_then(|s| s.get("heard").and_then(wb_base::Value::as_f64))
        .unwrap_or(f64::NAN)
}

fn steps(run: &WorkbenchRun, part: &str) -> f64 {
    run.state_json(part)
        .and_then(|s| s.get("steps").and_then(wb_base::Value::as_f64))
        .unwrap_or(f64::NAN)
}

fn composed_in(edit: &str) -> wb_run::Composed {
    fixture(&pair_sources(edit), PAIR, "w").composed
}

/// A code edit of one package: its parts rebuild, the other's keep their build, and the timeline keeps its past.
#[test]
fn a_code_edit_of_one_package_restarts_only_its_parts_and_keeps_the_past() {
    let mut run = pair_run(EngineKind::Tree);
    run.run_until(s(3, 1));
    let past = run.hashes().to_vec();
    let before = steps(&run, "b");
    assert!(before >= 3.0, "{before}");
    let composed = composed_in("st.heard = warm + 7.0");
    let taken = run.rebuild_now_in("v2", PAIR, &composed).expect("takes it");
    assert_eq!(taken, Taken::InPlace);
    // the log names the version the text was built against
    let logged = run.log().last().expect("a log entry");
    assert_eq!((logged.kind, logged.name.as_str()), (InputKind::Rebuild, "v2"));
    assert_eq!(
        run.part("a").expect("a part").revision(),
        1,
        "the other package's part keeps its build"
    );
    assert_eq!(
        run.part("b").expect("a part").revision(),
        2,
        "the edited package's part is built again"
    );
    // the past is intact, and the new code runs from the stamp: the state's type is the same, so it carries
    assert_eq!(&run.hashes()[..past.len()], past.as_slice());
    run.run_until(s(5, 1));
    assert!(steps(&run, "b") > before, "{}", steps(&run, "b"));
    assert!((heard(&run, "b") - 7.0).abs() < 1e-9, "{}", heard(&run, "b"));
    assert!(heard(&run, "a").abs() < 1e-9, "the other part runs the old code");
}

/// The same edit, then a text-only edit that names the same version, takes in place too.
#[test]
fn a_text_edit_after_a_code_edit_is_built_against_the_edited_version() {
    let mut run = pair_run(EngineKind::Tree);
    run.run_until(s(2, 1));
    let composed = composed_in("st.heard = warm + 7.0");
    run.rebuild_now_in("v2", PAIR, &composed).expect("takes it");
    run.run_until(s(3, 1));
    let text = PAIR.replace("let a = Relay()", "let a = Relay() // edited\n  ");
    let again = fixture(&pair_sources("st.heard = warm + 7.0"), &text, "w").composed;
    assert_eq!(
        run.rebuild_now_in("v2", &text, &again).expect("takes it"),
        Taken::InPlace
    );
    run.run_until(s(5, 1));
    assert!((heard(&run, "b") - 7.0).abs() < 1e-9, "{}", heard(&run, "b"));
}

/// A rewind to before a code edit puts the old code back; running forward applies the edit again.
#[test]
fn a_rewind_across_a_code_edit_runs_the_old_code_and_then_the_new_again() {
    let mut run = pair_run(EngineKind::Tree);
    run.run_until(s(2, 1));
    let composed = composed_in("st.heard = warm + 7.0");
    run.rebuild_now_in("v2", PAIR, &composed).expect("takes it");
    run.run_until(s(4, 1));
    let end = run.hashes().to_vec();
    run.rewind(s(1, 1), Later::Keep);
    assert!(
        heard(&run, "b").abs() < 1e-9,
        "the old code at 1 s: {}",
        heard(&run, "b")
    );
    run.run_until(s(4, 1));
    assert_eq!(run.hashes(), end.as_slice(), "forward again makes the same run");
    assert!(
        (heard(&run, "b") - 7.0).abs() < 1e-9,
        "the edit applied again: {}",
        heard(&run, "b")
    );
}

fn replays(run: &WorkbenchRun<'static>, engine: EngineKind) {
    let base: &'static MemorySources = Box::leak(Box::new(pair_sources("")));
    let v2: &'static MemorySources = Box::leak(Box::new(pair_sources("st.heard = warm + 7.0")));
    let f = fixture(base, PAIR, "w");
    let source = Source::new(base, "main.bench", PAIR).with_version("v2", v2);
    let r = replay_workbench_source(
        &source,
        &f.composed,
        &run.record(),
        RunOptions {
            engine,
            ..RunOptions::default()
        },
        &|version, text| {
            let m = if version == "v2" {
                pair_sources("st.heard = warm + 7.0")
            } else {
                pair_sources("")
            };
            Ok(fixture(&m, text, "w").composed)
        },
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    assert!(
        (heard(&r.run, "b") - 7.0).abs() < 1e-9,
        "the replay ran the edited code"
    );
}

/// A log with a code edit in it replays to the same hashes, on each engine.
#[test]
fn a_replay_of_a_log_with_a_code_edit_matches_on_the_tree_and_ir_engines() {
    for engine in [EngineKind::Tree, EngineKind::Ir] {
        let mut run = pair_run(engine);
        run.input(Input::event(s(1, 1), "a.poke", json(r#"{"n": 1}"#)))
            .expect("logged");
        run.run_until(s(2, 1));
        let composed = composed_in("st.heard = warm + 7.0");
        run.rebuild_now_in("v2", PAIR, &composed).expect("takes it");
        run.run_until(s(4, 1));
        replays(&run, engine);
        // and a record read back from its JSON keeps the version
        let record = run.record();
        let back = wb_run::WorkbenchRecord::from_json(&record.to_json()).expect("reads back");
        assert_eq!(back, record);
    }
}

/// A record carries the texts of the package files its rebuilds name (leaf CkayRv), and reads back with them; one with
/// none writes no `versions` field, so a record from before them and one with no package edit read as they always have.
#[test]
fn a_records_package_versions_read_back_and_a_record_without_them_is_unchanged() {
    let mut run = pair_run(EngineKind::Tree);
    run.run_until(s(1, 1));
    let plain = run.record();
    assert!(plain.versions.is_empty());
    assert!(!plain.to_text().contains("versions"), "{}", plain.to_text());
    let mut record = plain.clone();
    record.versions = vec![wb_run::RecordVersion {
        version: "v2".into(),
        files: vec![("pair/pair.bench".into(), "bench 1\n".into())],
    }];
    let back = wb_run::WorkbenchRecord::from_json(&record.to_json()).expect("reads back");
    assert_eq!(back, record);
    let old = wb_run::WorkbenchRecord::from_json(&plain.to_json()).expect("reads back");
    assert_eq!(old, plain);
    let mut bad = record.to_json();
    if let wb_base::Value::Object(o) = &mut bad {
        o.insert(
            "versions".into(),
            wb_base::Value::Array(vec![wb_base::Value::string("v2")]),
        );
    }
    assert!(wb_run::WorkbenchRecord::from_json(&bad).is_err());
}

const PADS: &str = r#"bench 1
use view { Node, View, el, text }

record Level { value: f64 in 0...1 }

export builder Pads {
  label: String = "",
}

record State {
  n: int,
  last: f64 = 0.0,
}

pub language Pads {
  fn init(p: Pads) -> State { return State(n: 0) }
  fn step(st: inout State, p: Pads, nudge: [Level max 4]) {
    for l in nudge {
      st.n += 1
      st.last = l.value
    }
  }
  fn text(st: State, p: Pads) -> String { return "{p.label} n={st.n} last={st.last}" }
}

pub ui Pads {
  /// Nudge
  control nudge = .number(look: .slider)
}
"#;

const PADS_ENTRY: &str = "bench 1
use workbench { Workbench }
use pads { Pads }
let left = Pads().label(\"left\")
pub let w = Workbench()
  .part(left)
  .clock(.none)
  .show(left)
";

/// An edit of a package's `ui` block alone keeps every part's build and its state, even a demand part's.
#[test]
fn an_edit_of_a_ui_block_alone_restarts_nothing_and_keeps_a_demand_parts_state() {
    let base: &'static MemorySources = Box::leak(Box::new(MemorySources::new().with_package("pads", PADS)));
    let edited_pads = PADS.replace(".number(look: .slider)", ".number(look: .knob)");
    assert_ne!(edited_pads, PADS);
    let v2: &'static MemorySources = Box::leak(Box::new(MemorySources::new().with_package("pads", &edited_pads)));
    let f = fixture(base, PADS_ENTRY, "w");
    let mut run = WorkbenchRun::start_source(
        &Source::new(base, "main.bench", PADS_ENTRY),
        &f.composed,
        RunOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    run.add_version("v2", v2);
    run.input(Input::event(s(1, 1), "left.nudge", json(r#"{"value": 0.5}"#)))
        .expect("logged");
    run.run_until(s(1, 1));
    assert_eq!(steps_n(&run), 1.0);
    let composed = fixture(v2, PADS_ENTRY, "w").composed;
    assert_eq!(
        run.rebuild_now_in("v2", PADS_ENTRY, &composed).expect("takes it"),
        Taken::InPlace
    );
    assert_eq!(
        run.part("left").expect("a part").revision(),
        1,
        "no part is built again"
    );
    assert_eq!(steps_n(&run), 1.0, "the state carries");
    // a code edit of the same package does restart the demand part (its `init` runs again)
    let coded = PADS.replace("st.n += 1", "st.n += 2");
    let v3: &'static MemorySources = Box::leak(Box::new(MemorySources::new().with_package("pads", &coded)));
    run.add_version("v3", v3);
    let composed = fixture(v3, PADS_ENTRY, "w").composed;
    assert_eq!(
        run.rebuild_now_in("v3", PADS_ENTRY, &composed).expect("takes it"),
        Taken::InPlace
    );
    assert_eq!(run.part("left").expect("a part").revision(), 2);
}

fn steps_n(run: &WorkbenchRun) -> f64 {
    run.state_json("left")
        .and_then(|s| s.get("n").and_then(wb_base::Value::as_f64))
        .unwrap_or(f64::NAN)
}

/// A package that changes which package a part is of is a structural edit: a new run.
#[test]
fn a_part_that_changes_package_is_a_new_run() {
    let mut run = pair_run(EngineKind::Tree);
    run.run_until(s(1, 1));
    let text = PAIR
        .replace("let b = Relay2()", "let b = Relay()")
        .replace("use relay2 { Relay2 }\n", "");
    let composed = fixture(&pair_sources(""), &text, "w").composed;
    match run.rebuild_now(&text, &composed).expect("answers") {
        Taken::NewRun(why) => assert!(why.contains("parts"), "{why}"),
        Taken::InPlace => panic!("a part of another package is a new run"),
    }
}

/// `relay2` reading a data file, whose number `init` puts in `level`.
fn relay2_with_data() -> String {
    relay2("")
        .replacen("bench 1\n", "bench 1\n\nfile g: f64 = \"data/g.json\"\n", 1)
        .replace("level: 0.0)", "level: g)")
}

/// A data file's edit is an edit of its package: its parts build again, the other package's do not.
#[test]
fn a_data_edit_of_one_package_restarts_only_its_parts() {
    let relay2 = relay2_with_data();
    let base: &'static MemorySources = Box::leak(Box::new(
        MemorySources::new()
            .with_package("relay", RELAY)
            .with_package("relay2", &relay2)
            .with_package_data_file("relay2", "data/g.json", b"1.5"),
    ));
    let v2: &'static MemorySources = Box::leak(Box::new(
        MemorySources::new()
            .with_package("relay", RELAY)
            .with_package("relay2", &relay2)
            .with_package_data_file("relay2", "data/g.json", b"2.5"),
    ));
    let f = fixture(base, PAIR, "w");
    let mut run = WorkbenchRun::start_source(
        &Source::new(base, "main.bench", PAIR),
        &f.composed,
        RunOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    run.add_version("data2", v2);
    run.run_until(s(2, 1));
    let composed = fixture(v2, PAIR, "w").composed;
    assert_eq!(
        run.rebuild_now_in("data2", PAIR, &composed).expect("takes it"),
        Taken::InPlace
    );
    assert_eq!(run.part("a").expect("a part").revision(), 1);
    assert_eq!(run.part("b").expect("a part").revision(), 2);
}
