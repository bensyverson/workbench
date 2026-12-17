//! The `target` entry (project/2026-12-16-live-to-controls-design.md): a value an app's run takes for one place in its
//! builder, which the page writes into the text instead. Its meaning is held to the page's `rebuild` of that literal.

use crate::common::{c_backend, json, s};
use crate::composed::{self, relay};
use bench_check::MemorySources;
use std::cell::RefCell;
use wb_run::{
    CompilerRef, EngineKind, HashEvery, Input, InputKind, Later, Liveness, NotLive, Run, RunOptions, RunRecord, Source,
    WorkbenchRun, replay_source, replay_workbench,
};
use wb_sweep::Sweep;

const ENGINES: [EngineKind; 5] = [
    EngineKind::Tree,
    EngineKind::Ir,
    EngineKind::Lir,
    EngineKind::Wasm,
    EngineKind::C,
];

/// Demand, no `step`: `init` computes everything, as the loan explorer's does.
const SUMS: &str = "bench 1
pub enum Mode { up, down }
record Look { zoom: f64 in 1...16 = 1.0, comb: bool = false }
record Item { r: int in 0...99 = 0 }
pub builder B {
  x: int in 0...9 = 3,
  rate: f64 = 2.0,
  pay: f64?,
  mode: Mode = .up,
  title: String = \"a\",
  at: vec2 = vec2(0.0, 0.0),
  look: Look = Look(),
  d: int = 1,
}
record State { out: String = \"\", runs: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State {
    let q = 10 / p.d
    return State(out: \"{p.x} {p.rate} {p.pay ?? -1.0} {p.mode} {p.title} {p.at.x} {p.look.zoom} {p.look.comb} {q}\", runs: 1)
  }
  fn text(st: State, p: B) -> String { return st.out }
}
pub let b = B().x(3).rate(2.0).pay(none).mode(.up).title(\"a\").at(vec2(0.0, 0.0)).look(zoom: 1.0, comb: false).d(1)
";

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn source_of(text: &str) -> Source<'static> {
    let provider = Box::leak(Box::new(MemorySources::new()));
    Source::new(provider, "main.bench", leak(text.to_string()))
}

thread_local! {
    static COMPILER: &'static RefCell<bench_wasm::engine::Compiler> =
        Box::leak(Box::new(RefCell::new(bench_wasmi::compiler())));
}

fn options(engine: EngineKind) -> RunOptions<'static> {
    RunOptions {
        engine,
        c: Some(c_backend()),
        compiler: Some(CompilerRef(COMPILER.with(|c| *c))),
        ..RunOptions::default()
    }
}

fn start_on(src: &Source<'static>, name: &str, engine: EngineKind) -> Run<'static> {
    let run = Run::start_source(src, name, options(engine)).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
    run
}

fn start(text: &str) -> Run<'static> {
    start_on(&source_of(text), "b", EngineKind::Tree)
}

fn target(t: wb_run::Seconds, name: &str, value: &str) -> Input {
    Input::target(t, name, json(value))
}

fn text_of(run: &mut Run) -> String {
    run.text().expect("text")
}

fn state_of(run: &Run) -> String {
    wb_base::canonical(&run.state_json())
}

// --- the entry and its record ---

#[test]
fn a_target_entry_is_written_as_the_record_writes_any_input() {
    let e = target(s(31, 60), "feed", "0.0301");
    assert_eq!(e.kind, InputKind::Target);
    let mut run = start(SUMS);
    run.input(target(s(1, 1000), "rate", "7.5")).unwrap();
    run.run_until(s(1, 1000)).unwrap();
    let text = run.record().to_text();
    assert!(
        text.contains(r#"{"T":"1/1000","kind":"target","name":"rate","value":7.5}"#),
        "{text}"
    );
    let back = RunRecord::from_json(&wb_base::parse(&text).unwrap()).unwrap();
    assert_eq!(back.to_text(), text);
}

/// A record made before the `target` kind, with every other kind a single Program's run logs.
const OLD_RECORD: &str = concat!(
    r#"{"T":"3/10","catchUp":"1/15","format":"wb-run-record","hashes":[{"T":"0/1","hash":"204d0aa4b57310caf5d4ba7125c5e0eb36ea9d946f59bf9a96d87dfefc50accd","inputs":[]},{"T":"1/10","hash":"1171c77543496202a2663d9c5c564f6a1b62b54c4cf0cd1e8232997659743b83","inputs":[0,1,2,3]},{"T":"3/10","hash":"3c887b9220edcdfaad7ed645e86908bfa55b3644e9a7e29b38f1abe98e7fb950","inputs":[5]}],"init":"c84ed5900758e3af3e671408173009cf6cdc9a2f6ae56a8fd1fad063d20724d1","log":{"format":"wb-run-log","inputs":[{"T":"1/10","kind":"event","name":"poke","value":{"n":1}},{"T":"1/10","kind":"value","name":"held","value":2},{"T":"1/10","kind":"param","name":"gain","value":3},{"T":"1/10","kind":"frame","name":"","value":null},{"T":"1/5","kind":"rebuild","name":"","value":"bench 1\nlet gain = param(1, in: 0...9)\npub builder B { k: int = 2 }\nrecord Poke { n: int }\nrecord State { n: int = 0 }\npub language B {\n  fn clock(p: B) -> Clock { return .frame }\n  fn init(p: B) -> State { return State() }\n  fn step(st: inout State, p: B, poke: [Poke max 4], held: int = 0) { st.n += p.k + held + int(gain.value) }\n}\npub let b = B()\n"},{"T":"3/10","kind":"frame","name":"","value":null}],"program":"b","seed":0},"pacing":"display","params":{"gain":1},"rebuildInits":["1171c77543496202a2663d9c5c564f6a1b62b54c4cf0cd1e8232997659743b83"],"rebuildParams":["0c696d08981c5ab7a0d6d4e6aa60379015e14f5f17c086d937e0bcc9261fea8c"],"stopped":null}"#,
    "\n"
);

#[test]
fn a_record_written_before_the_target_kind_reads_and_writes_back_byte_for_byte() {
    let record = RunRecord::from_json(&wb_base::parse(OLD_RECORD).unwrap()).unwrap();
    assert_eq!(record.to_text(), OLD_RECORD);
}

#[test]
fn a_kind_no_reader_knows_is_refused_naming_the_kinds_with_target_among_them() {
    let text = OLD_RECORD.replacen("\"kind\":\"param\"", "\"kind\":\"later\"", 1);
    let e = RunRecord::from_json(&wb_base::parse(&text).unwrap()).unwrap_err();
    assert!(
        e.ends_with(".kind: expected event, value, param, target, rebuild or frame"),
        "{e}"
    );
}

// --- what a target means on demand ---

#[test]
fn a_target_on_an_init_only_program_makes_an_instant_that_runs_init_again() {
    for engine in ENGINES {
        let mut run = start_on(&source_of(SUMS), "b", engine);
        assert_eq!(run.next_instant(), None, "{engine:?}");
        run.input(target(s(1, 1000), "rate", "7.5")).unwrap();
        assert_eq!(run.step().unwrap(), Some(s(1, 1000)), "{engine:?}");
        assert_eq!(run.step().unwrap(), None);
        let mut edited = start_on(&source_of(&SUMS.replace(".rate(2.0)", ".rate(7.5)")), "b", engine);
        assert_eq!(state_of(&run), state_of(&edited), "{engine:?}");
        assert_eq!(text_of(&mut run), text_of(&mut edited), "{engine:?}");
        let h = run.record().hashes;
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].t, h[0].inputs.clone()), (s(1, 1000), vec![0]));
        assert_eq!(h[0].hash, Some(edited.record().init), "{engine:?}");
        assert!(run.record().rebuild_inits.is_none_or(|m| m.is_empty()));
    }
}

#[test]
fn targets_of_one_instant_apply_in_log_order_and_init_runs_once_on_them_all() {
    let mut run = start(SUMS);
    run.input(target(s(1, 1000), "x", "5")).unwrap();
    run.input(target(s(1, 1000), "rate", "7.5")).unwrap();
    run.input(target(s(1, 1000), "x", "6")).unwrap();
    run.run_until(s(1, 1000)).unwrap();
    assert!(text_of(&mut run).starts_with("6 7.5 "));
    assert_eq!(run.record().hashes.len(), 1);
}

#[test]
fn every_kind_of_place_takes_a_value_of_its_own_type() {
    for engine in ENGINES {
        let mut run = start_on(&source_of(SUMS), "b", engine);
        for (name, value) in [
            ("x", "9"),
            ("pay", "1800"),
            ("mode", "\"down\""),
            ("title", "\"b c\""),
            ("at", "[4, 5]"),
            ("look.zoom", "2"),
            ("look.comb", "true"),
        ] {
            run.input(target(s(1, 1000), name, value))
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
        run.run_until(s(1, 1000)).unwrap();
        assert_eq!(text_of(&mut run), "9 2 1800 down b c 4 2 true 10", "{engine:?}");
        run.input(target(s(2, 1000), "pay", "null")).unwrap();
        run.run_until(s(2, 1000)).unwrap();
        assert_eq!(text_of(&mut run), "9 2 -1 down b c 4 2 true 10", "{engine:?}");
    }
}

#[test]
fn a_value_the_place_does_not_hold_is_refused_and_nothing_is_logged() {
    let mut run = start(SUMS);
    for (name, value, code, says) in [
        ("x", "10", "N008", "the target `x` cannot take"),
        ("x", "1.5", "N008", "the target `x` cannot take"),
        ("x", "\"3\"", "N008", "the target `x` cannot take"),
        ("look.zoom", "17", "N008", "the target `look.zoom` cannot take"),
        ("mode", "\"sideways\"", "N008", "the target `mode` cannot take"),
        ("rate", "null", "N008", "the target `rate` cannot take"),
        ("nothing", "1", "N011", "no place"),
        ("look.zoom.more", "1", "N011", "no place"),
        ("x[0]", "1", "N011", "no place"),
        ("", "1", "N011", "no place"),
    ] {
        let e = run.input(target(s(1, 1000), name, value)).unwrap_err();
        assert_eq!(e.code, code, "{name} {value}: {}", e.message);
        assert!(e.message.contains(says), "{name} {value}: {}", e.message);
    }
    assert_eq!(run.next_instant(), None);
    run.input(target(s(1, 1000), "x", "4")).unwrap();
}

#[test]
fn a_param_in_a_field_is_set_by_a_param_entry_not_a_target() {
    let src = "bench 1
let gain = param(1.0, in: 0...9)
pub builder B { g: Param<f64> = gain }
record State { n: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State() }
}
pub let b = B()
";
    let mut run = start(src);
    for name in ["g", "g.value"] {
        let e = run.input(target(s(1, 1000), name, "2")).unwrap_err();
        assert_eq!(e.code, "N011", "{name}: {}", e.message);
    }
}

#[test]
fn keep_fields_cross_the_init_a_target_runs_and_the_step_runs_only_when_woken() {
    let src = "bench 1
record State { keep seen: int = 0, n: int = 0, from: int = 0 }
pub builder B { k: int = 1 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State(from: p.k) }
  fn step(st: inout State, p: B, held: int = 0, poke: [Poke max 4]) {
    st.seen += poke.count
    st.n += held + p.k
  }
}
record Poke { n: int = 0 }
pub let b = B().k(1)
";
    for engine in ENGINES {
        let mut run = start_on(&source_of(src), "b", engine);
        run.input(Input::event(s(1, 1000), "poke", json("{}"))).unwrap();
        run.run_until(s(1, 1000)).unwrap();
        assert_eq!(state_of(&run), r#"{"from":1,"n":1,"seen":1}"#);
        // nothing is held and nothing waits: `init` again, no step
        run.input(target(s(2, 1000), "k", "5")).unwrap();
        run.run_until(s(2, 1000)).unwrap();
        assert_eq!(state_of(&run), r#"{"from":5,"n":0,"seen":1}"#, "{engine:?}");
        // a held value the new state has not read wakes it
        run.input(Input::value(s(3, 1000), "held", json("100"))).unwrap();
        run.run_until(s(3, 1000)).unwrap();
        run.input(target(s(4, 1000), "k", "2")).unwrap();
        run.run_until(s(4, 1000)).unwrap();
        assert_eq!(state_of(&run), r#"{"from":2,"n":102,"seen":1}"#, "{engine:?}");
        assert_eq!(run.record().hashes.len(), 4);
    }
}

// --- what a clocked Program does ---

const CLOCKED: &str = "bench 1
record State { total: int = 0, from: int = 0 }
pub builder B { k: int = 1, period: f64 = 0.25 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: p.period) }
  fn init(p: B) -> State { return State(from: p.k) }
  fn step(st: inout State, p: B) { st.total += p.k }
}
pub let b = B().k(1).period(0.25)
";

#[test]
fn a_clocked_state_stands_and_the_step_at_the_stamp_reads_the_new_value() {
    for engine in ENGINES {
        let mut run = start_on(&source_of(CLOCKED), "b", engine);
        run.input(target(s(1, 2), "k", "10")).unwrap();
        run.run_until(s(3, 4)).unwrap();
        assert_eq!(state_of(&run), r#"{"from":1,"total":22}"#, "{engine:?}");
    }
}

#[test]
fn a_target_the_clock_reads_is_dropped_at_its_entry_with_a_note() {
    for engine in ENGINES {
        let mut run = start_on(&source_of(CLOCKED), "b", engine);
        run.input(target(s(1, 2), "period", "0.125")).unwrap();
        run.run_until(s(1, 1)).unwrap();
        assert_eq!(run.clock(), wb_run::Clock::Tick(s(1, 4)));
        let notes: Vec<_> = run.notes().iter().map(|n| (n.code, n.t)).collect();
        assert_eq!(notes, vec![("N029", s(1, 2))], "{engine:?}");
        assert!(
            run.notes()[0].message.contains("the clock reads it"),
            "{}",
            run.notes()[0].message
        );
        assert_eq!(state_of(&run), r#"{"from":1,"total":5}"#);
    }
}

#[test]
fn liveness_names_the_targets_the_clock_reads_and_the_ones_no_place_answers() {
    let run = start(CLOCKED);
    assert_eq!(run.target_liveness("k"), Liveness::Live);
    assert_eq!(run.target_liveness("period"), Liveness::NotLive(NotLive::Clock));
    assert_eq!(run.target_liveness("none"), Liveness::NotLive(NotLive::NoPlace));
}

/// The clock reads it only away from the value the Program was built with.
#[test]
fn liveness_samples_a_range_past_the_value_built() {
    let src = CLOCKED
        .replace(
            "period: f64 = 0.25",
            "period: f64 = 0.25, fast: bool = false, gear: int in 0...4 = 0",
        )
        .replace(
            ".tick(seconds: p.period)",
            ".tick(seconds: if p.fast || p.gear > 3 { 0.5 } else { 0.25 })",
        );
    let run = start(&src);
    assert_eq!(run.target_liveness("fast"), Liveness::NotLive(NotLive::Clock));
    assert_eq!(run.target_liveness("gear"), Liveness::NotLive(NotLive::Clock));
    assert_eq!(run.target_liveness("k"), Liveness::Live);
    assert_eq!(run.target_liveness("period"), Liveness::Live);
}

#[test]
fn a_constant_that_reads_the_programs_let_leaves_no_target_live() {
    let src = format!("{CLOCKED}fn twice(p: B) -> int {{ return p.k * 2 }}\nlet doubled: int = twice(b)\n");
    let mut run = start(&src);
    for name in ["k", "period"] {
        assert_eq!(
            run.target_liveness(name),
            Liveness::NotLive(NotLive::Constant("doubled".to_string())),
            "{name}"
        );
    }
    run.input(target(s(1, 2), "k", "10")).unwrap();
    run.run_until(s(3, 4)).unwrap();
    assert_eq!(run.notes().iter().map(|n| n.code).collect::<Vec<_>>(), vec!["N029"]);
    assert_eq!(state_of(&run), r#"{"from":1,"total":4}"#);
}

// --- a trap ---

#[test]
fn a_trap_in_the_init_a_target_runs_stops_the_run_there_and_the_record_replays_to_it() {
    for engine in ENGINES {
        let src = source_of(SUMS);
        let mut run = start_on(&src, "b", engine);
        run.input(target(s(1, 1000), "x", "5")).unwrap();
        run.input(target(s(2, 1000), "d", "0")).unwrap();
        run.run_until(s(1, 1000)).unwrap();
        let before = state_of(&run);
        let e = run.run_until(s(2, 1000)).unwrap_err();
        assert_eq!((e.code, e.t), ("N015", Some(s(2, 1000))), "{engine:?}: {}", e.message);
        assert!(e.message.contains("`init` trapped"), "{}", e.message);
        assert_eq!(state_of(&run), before, "{engine:?}");
        let record = run.record();
        assert_eq!(record.stopped, Some(s(2, 1000)));
        let r = replay_source(&src, &record, options(engine)).unwrap();
        assert!(r.diverged.is_none(), "{engine:?}: {:?}", r.diverged);
        assert_eq!(r.run.stopped().and_then(|e| e.t), Some(s(2, 1000)));
    }
}

#[test]
fn a_changed_value_in_a_target_entry_diverges_at_its_instant() {
    let src = source_of(SUMS);
    let mut run = start_on(&src, "b", EngineKind::Tree);
    run.input(target(s(1, 1000), "x", "5")).unwrap();
    run.run_until(s(1, 1000)).unwrap();
    let text = run.record().to_text();
    for engine in ENGINES {
        let read = |t: &str| RunRecord::from_json(&wb_base::parse(t).unwrap()).unwrap();
        let same = replay_source(&src, &read(&text), options(engine)).unwrap();
        assert!(same.diverged.is_none(), "{engine:?}: {:?}", same.diverged);
        let other = replay_source(
            &src,
            &read(&text.replace("\"value\":5", "\"value\":6")),
            options(engine),
        )
        .unwrap();
        let e = other.diverged.expect("diverges");
        assert_eq!((e.code, e.t), ("N005", Some(s(1, 1000))), "{engine:?}");
    }
}

// --- rewind and rebuild ---

#[test]
fn a_rewind_restores_the_value_in_force() {
    for engine in ENGINES {
        for src in [CLOCKED, SUMS] {
            let src = source_of(src);
            let run_of = || {
                let mut o = options(engine);
                o.checkpoint_every = s(1, 1000);
                Run::start_source(&src, "b", o).unwrap()
            };
            let name = if src.entry_text.contains("period") { "k" } else { "x" };
            let mut run = run_of();
            run.input(target(s(1, 2), name, "4")).unwrap();
            run.input(target(s(3, 2), name, "7")).unwrap();
            run.run_until(s(2, 1)).unwrap();
            let (end, hashes) = (state_of(&run), run.record().hashes);
            // between the two: the first is in force, and playing on takes the second again
            run.rewind(s(1, 1), Later::Keep).unwrap();
            let mut fresh = run_of();
            fresh.input(target(s(1, 2), name, "4")).unwrap();
            fresh.run_until(s(1, 1)).unwrap();
            assert_eq!(state_of(&run), state_of(&fresh), "{engine:?}");
            assert_eq!(text_of(&mut run), text_of(&mut fresh), "{engine:?}");
            run.run_until(s(2, 1)).unwrap();
            assert_eq!((state_of(&run), run.record().hashes), (end, hashes), "{engine:?}");
            // before both: the built value
            run.rewind(s(1, 4), Later::Drop).unwrap();
            let mut fresh = run_of();
            fresh.run_until(s(1, 4)).unwrap();
            assert_eq!(state_of(&run), state_of(&fresh), "{engine:?}");
            assert_eq!(text_of(&mut run), text_of(&mut fresh), "{engine:?}");
        }
    }
}

#[test]
fn a_target_stays_in_force_through_a_rebuild_and_is_dropped_when_the_path_no_longer_reads() {
    for engine in ENGINES {
        for (program, name) in [(CLOCKED, "k"), (SUMS, "x")] {
            let mut run = start_on(&source_of(program), "b", engine);
            run.input(target(s(1, 4), name, "4")).unwrap();
            run.run_until(s(1, 4)).unwrap();
            let comment = format!("{program}// the same Program, another text\nlet unused: int = 1\n");
            run.input(Input::rebuild(s(1, 2), &comment)).unwrap();
            run.run_until(s(1, 1)).unwrap();
            let shown = state_of(&run);
            let expect = if name == "k" { r#"{"from":1,"total":17}"# } else { "" };
            if name == "k" {
                assert_eq!(shown, expect, "{engine:?}");
            } else {
                assert!(text_of(&mut run).starts_with("4 "), "{engine:?}: {shown}");
            }
            assert!(run.notes().is_empty(), "{:?}", run.notes());
            // the path is gone
            let gone = comment
                .replace("x: int in 0...9 = 3", "y: int in 0...9 = 3")
                .replace(".x(3)", ".y(3)");
            let gone = gone
                .replace("p.x}", "p.y}")
                .replace("k: int = 1", "j: int = 1")
                .replace("p.k", "p.j")
                .replace(".k(1)", ".j(1)");
            run.input(Input::rebuild(s(2, 1), &gone)).unwrap();
            run.run_until(s(2, 1)).unwrap();
            let codes: Vec<_> = run.notes().iter().map(|n| n.code).collect();
            assert_eq!(codes, vec!["N011"], "{engine:?}: {:?}", run.notes());
        }
    }
}

// --- the steps around one ---

#[test]
fn an_instant_that_only_took_a_target_is_no_step_for_the_next_ones_dt() {
    let src = "bench 1
record Poke { n: int = 0 }
record State { dt: f64 = 0.0 }
pub builder B { k: int = 1 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, poke: [Poke max 4], t: Time) { st.dt = t.dt }
}
pub let b = B().k(1)
";
    let src = source_of(src);
    let mut a = start_on(&src, "b", EngineKind::Tree);
    let mut b = start_on(&src, "b", EngineKind::Tree);
    let edited = src.entry_text.replace(".k(1)", ".k(2)");
    b.input(Input::rebuild(s(1, 1), &edited)).unwrap();
    a.input(target(s(1, 1), "k", "2")).unwrap();
    for run in [&mut a, &mut b] {
        run.input(Input::event(s(2, 1), "poke", json("{}"))).unwrap();
        run.run_until(s(2, 1)).unwrap();
    }
    assert_eq!(state_of(&a), state_of(&b));
}

/// The steps a trapped step is restored from ran on one builder: a target starts them again.
#[test]
fn a_step_that_traps_after_a_target_gives_back_the_state_before_it() {
    let src = CLOCKED.replace("st.total += p.k", "st.total += p.k let q = 100 / (20 - st.total)");
    let src = src.replace("p.k let", "p.k\n    let");
    for engine in ENGINES {
        let mut run = start_on(&source_of(&src), "b", engine);
        run.input(target(s(1, 2), "k", "9")).unwrap();
        let e = run.run_until(s(1, 1)).unwrap_err();
        assert_eq!(e.code, "N015", "{engine:?}: {}", e.message);
        assert_eq!(state_of(&run), r#"{"from":1,"total":11}"#, "{engine:?}");
    }
}

#[test]
fn a_record_that_hashes_sparsely_keeps_the_hash_at_a_target_and_replays() {
    for every in [HashEvery::Checkpoints, HashEvery::End] {
        for program in [CLOCKED, SUMS] {
            let src = source_of(program);
            let mut o = options(EngineKind::Tree);
            o.hash_every = every;
            let mut run = Run::start_source(&src, "b", o).unwrap();
            let name = if program == CLOCKED { "k" } else { "x" };
            run.input(target(s(1, 2), name, "4")).unwrap();
            run.input(target(s(3, 2), name, "7")).unwrap();
            run.run_until(s(2, 1)).unwrap();
            let record = run.record();
            let at = |t| record.hashes.iter().find(|h| h.t == t).expect("an instant").hash;
            assert!(at(s(1, 2)).is_some() && at(s(3, 2)).is_some(), "{every:?}");
            let r = replay_source(&src, &record, options(EngineKind::Tree)).unwrap();
            assert!(r.diverged.is_none(), "{every:?}: {:?}", r.diverged);
        }
    }
}

// --- the meaning, held to the page's edit ---

/// The files of an example's package. The reaction dish is cut from 256 to 32 cells a side: the same Program at a
/// sixty-fourth of the work.
fn package(sources: MemorySources, dir: &str, pkg: &str) -> MemorySources {
    let at = format!("{}/../../examples/{dir}/packages/{pkg}", env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<(String, String)> = std::fs::read_dir(&at)
        .expect("the package")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "bench"))
        .map(|p| {
            let text = std::fs::read_to_string(&p)
                .expect("a file")
                .replace("let SIDE: int = 256", "let SIDE: int = 32")
                .replace("let CELLS: int = 65536", "let CELLS: int = 1024");
            (p.file_name().expect("a name").to_string_lossy().into_owned(), text)
        })
        .collect();
    files.sort();
    let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    sources.with_package_files(pkg, &refs)
}

fn entry_of(file: &str) -> String {
    let at = format!("{}/../../examples/{file}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(at).expect("the example")
}

/// One target of an example: its name, the literal in the Program's text that is it (and how often the text before
/// `after` holds it: once), and the values it may take, each as the log writes it and as the text writes it.
struct Knob {
    name: &'static str,
    literal: (&'static str, &'static str),
    values: Vec<(String, String)>,
}

fn numbers(
    sweep: &Sweep,
    salt: u32,
    lo: i64,
    hi: i64,
    sample: usize,
    show: impl Fn(i64) -> String,
) -> Vec<(String, String)> {
    sweep
        .ints_salted(salt, lo, hi, &[lo, hi], sample)
        .into_iter()
        .map(|n| (show(n), show(n)))
        .collect()
}

fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
    of.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

fn dec(n: i64, per: i64) -> String {
    format!("{:?}", n as f64 / per as f64)
}

/// The engines the property names.
const HELD: [EngineKind; 4] = [EngineKind::Tree, EngineKind::Lir, EngineKind::Wasm, EngineKind::C];

/// Runs each value of each knob both ways, on every engine of the property: the target entry, and the page's rebuild
/// with the literal written.
fn holds((dir, pkg, program): (&str, &str, &str), entry: &str, knobs: Vec<Knob>, stamps: &[(i64, i64)]) {
    let provider: &'static MemorySources = Box::leak(Box::new(package(MemorySources::new(), dir, pkg)));
    let entry = leak(entry.to_string());
    let src = Source::new(provider, "main.bench", entry);
    let mut unedited = start_on(&src, program, EngineKind::Tree);
    unedited
        .run_until(s(stamps.last().unwrap().0, stamps.last().unwrap().1))
        .unwrap();
    let unedited = unedited.builder().show_ids();
    for knob in knobs {
        let mut shows = false;
        for (logged, written) in &knob.values {
            let (was, is) = knob.literal;
            assert_eq!(entry.matches(was).count(), 1, "{was}");
            let edited = entry.replacen(was, &is.replace("{}", written), 1);
            for engine in HELD {
                let at = format!("{dir} {} = {logged} on {engine:?}", knob.name);
                let mut a = start_on(&src, program, engine);
                let mut b = start_on(&src, program, engine);
                let t = s(stamps[0].0, stamps[0].1);
                a.input(target(t, knob.name, logged))
                    .unwrap_or_else(|e| panic!("{at}: {e:?}"));
                b.input(Input::rebuild(t, &edited)).unwrap();
                for &(n, d) in stamps {
                    a.run_until(s(n, d)).unwrap();
                    b.run_until(s(n, d)).unwrap();
                    assert_eq!(state_of(&a), state_of(&b), "{at}, at {n}/{d}");
                    assert_eq!(text_of(&mut a), text_of(&mut b), "{at}, at {n}/{d}");
                    assert_eq!(a.builder().show_ids(), b.builder().show_ids(), "{at}, at {n}/{d}");
                }
                assert!(a.notes().is_empty(), "{at}: {:?}", a.notes());
                shows |= a.builder().show_ids() != unedited;
            }
        }
        // a property that no value could break holds nothing
        assert!(shows, "{dir} {}: no value changes anything", knob.name);
    }
}

#[test]
fn a_target_on_the_loan_explorer_means_the_rebuild_of_its_literal() {
    let sweep = Sweep::new();
    let entry = entry_of("loan-explorer/loan-explorer.bench");
    // the first Program's arguments, told apart from `payoff`'s by what follows them
    let entry = entry.replacen(".principal(350000.0)", ".principal(350000.00)", 1);
    let entry = entry.replacen(".rate(6.5)", ".rate(6.50)", 1);
    let entry = entry.replacen(".years(30)", ".years( 30)", 1);
    let knobs = vec![
        Knob {
            name: "principal",
            literal: (".principal(350000.00)", ".principal({})"),
            values: numbers(&sweep, 1, 1, 30, 1, |n| dec(n * 50_000, 1)),
        },
        Knob {
            name: "rate",
            literal: (".rate(6.50)", ".rate({})"),
            values: numbers(&sweep, 2, 0, 300, 1, |n| dec(n, 20)),
        },
        Knob {
            name: "years",
            literal: (".years( 30)", ".years({})"),
            values: numbers(&sweep, 3, 1, 40, 1, |n| n.to_string()),
        },
        Knob {
            name: "extra",
            literal: (".extra(0.0)", ".extra({})"),
            values: numbers(&sweep, 4, 0, 80, 1, |n| dec(n * 25, 1)),
        },
        Knob {
            name: "biweekly",
            literal: (".biweekly(false)", ".biweekly({})"),
            values: pairs(&[("true", "true"), ("false", "false")]),
        },
        Knob {
            name: "payment",
            literal: (".biweekly(false)\n  .payment(none)", ".biweekly(false)\n  .payment({})"),
            values: pairs(&[("1800", "1800.0"), ("null", "none")]),
        },
    ];
    holds(("loan-explorer", "loan", "first"), &entry, knobs, &[(1, 1000), (1, 1)]);
}

#[test]
fn a_target_on_the_dish_means_the_rebuild_of_its_literal_and_keeps_the_state() {
    let sweep = Sweep::new();
    let entry = entry_of("reaction-diffusion/reaction.bench").replace(".speed(8)", ".speed(1)");
    let knobs = vec![
        Knob {
            name: "feed",
            literal: (".feed(0.0545)", ".feed({})"),
            values: numbers(&sweep, 5, 0, 100, 0, |n| dec(n, 1000)),
        },
        Knob {
            name: "brush",
            literal: (".brush(5)", ".brush({})"),
            values: numbers(&sweep, 6, 1, 20, 0, |n| n.to_string()),
        },
        Knob {
            name: "seed[1].r",
            literal: ("y: 80, r: 6)", "y: 80, r: {})"),
            values: pairs(&[("9", "9")]),
        },
        Knob {
            name: "sowing",
            literal: (".sowing(0)", ".sowing({})"),
            values: pairs(&[("3", "3")]),
        },
    ];
    holds(
        ("reaction-diffusion", "reaction", "dish"),
        &entry,
        knobs,
        &[(1, 30), (1, 15)],
    );
}

#[test]
fn a_target_on_grotesks_close_up_zoom_means_the_rebuild_of_its_literal() {
    let sweep = Sweep::new();
    let entry = entry_of("grotesk/grotesk.bench").replace(".look(chars: \"Rag\")", ".look(chars: \"Rag\", zoom: 1.0)");
    let knobs = vec![Knob {
        name: "look.zoom",
        literal: ("zoom: 1.0)", "zoom: {})"),
        values: numbers(&sweep, 7, 1, 16, 0, |n| dec(n, 1)),
    }];
    holds(("grotesk", "grotesk", "regular"), &entry, knobs, &[(1, 1000)]);
}

// --- a workbench ---

#[test]
fn a_workbench_routes_a_parts_target_to_its_run() {
    let f = relay(
        "let a = Relay().gain(gain).burst(2)\nlet b = Relay().gain(gain).burst(2)",
        &["a", "b"],
        "",
    );
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let t = composed::s(1, 1000);
    for (name, code) in [("burst", "N009"), ("nosuch.burst", "N009"), ("a.zzz", "N011")] {
        assert_eq!(run.input(target(t, name, "3")).unwrap_err().code, code, "{name}");
    }
    run.input(target(t, "a.burst", "3")).unwrap();
    run.run_until(t);
    let steps = |run: &WorkbenchRun, part: &str| run.state_json(part).unwrap().get("steps").unwrap().as_f64();
    // `a` ran `init` again and, holding no value input, did not step after it; `b` is as the instant at 0 left it.
    // The workbench's own constant, which names both parts, keeps neither from being live.
    assert_eq!((steps(&run, "a"), steps(&run, "b")), (Some(0.0), Some(1.0)));
    let at = run.hashes().iter().find(|h| h.t == t).expect("an instant");
    assert_eq!(at.parts.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), ["a"]);
    let record = run.record();
    let r = replay_workbench(&f.ck, &f.composed, &record, RunOptions::default()).unwrap();
    assert!(r.diverged.is_none(), "{:?}", r.diverged);
    // `rate` is the part's clock
    run.input(target(composed::s(2, 1000), "a.rate", "0.5")).unwrap();
    run.run_until(composed::s(2, 1000));
    assert!(run.part("a").unwrap().notes().iter().any(|n| n.code == "N029"));
}
