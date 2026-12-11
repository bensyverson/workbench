//! `persist` fields (bench/HOST.md `[host.persist]`, `[host.persist-rewind]`): the kept values replace the state's fields
//! after `init` as a logged input, a replay restores the same, and the run offers what to keep only from the live end.

use crate::common;
use crate::composed::*;
use bench_check::MemorySources;
use common::{checked, json, s};
use wb_run::{
    EngineKind, Input, InputKind, Later, Run, RunOptions, STORE_INPUT, Source, WorkbenchRun, replay, replay_workbench,
};

const COUNTER: &str = r#"
record Habit { name: String = "", days: [int max 8] = [] }
record Ev { add: int = 0, name: String = "" }
record State {
  persist total: int = 0,
  persist habits: [Habit max 4] = [],
  seen: int = 0,
}
pub builder B { x: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, ev: [Ev max 4]) {
    for e in ev {
      st.seen += 1
      st.total += e.add
      if e.name != "" { st.habits.push(Habit(name: e.name)) }
      if e.add > 100 { let boom = [int]()[0] }
    }
  }
}
pub let b = B()
"#;

fn start() -> Run<'static> {
    Run::start(checked(COUNTER), "b", RunOptions::default()).unwrap()
}

/// A first visit: the store was read and holds nothing.
fn visited_with(options: RunOptions<'static>) -> Run<'static> {
    let mut run = Run::start(checked(COUNTER), "b", options).unwrap();
    run.restore_kept(&json("{}")).unwrap();
    run
}

fn visited() -> Run<'static> {
    visited_with(RunOptions::default())
}

fn ev(t: i64, add: i64, name: &str) -> Input {
    Input::event(s(t, 1), "ev", json(&format!(r#"{{"add": {add}, "name": "{name}"}}"#)))
}

fn state(run: &Run) -> String {
    wb_base::canonical(&run.state_json())
}

fn send(run: &mut Run, t: i64, add: i64, name: &str) {
    run.input(ev(t, add, name)).unwrap();
    run.run_until(s(t, 1)).unwrap();
}

fn kept_text(k: Option<wb_base::Value>) -> Option<String> {
    k.map(|v| wb_base::canonical(&v))
}

const STORED: &str = r#"{"total": 7, "habits": [{"name": "run", "days": [1, 2]}]}"#;

#[test]
fn the_kept_values_replace_inits_before_any_instant_and_are_logged() {
    let mut run = start();
    assert!(run.restore_kept(&json(STORED)).unwrap());
    assert_eq!(
        state(&run),
        r#"{"habits":[{"days":[1,2],"name":"run"}],"seen":0,"total":7}"#
    );
    let log = run.log_from(0);
    assert_eq!(log.len(), 1);
    assert_eq!(
        (log[0].kind, log[0].name.as_str(), log[0].t),
        (InputKind::Value, STORE_INPUT, s(0, 1))
    );
    // every field the store was consulted for, and the values it held
    assert_eq!(
        wb_base::canonical(&log[0].json_value()),
        r#"{"kept":{"habits":[{"days":[1,2],"name":"run"}],"total":7},"read":["total","habits"]}"#
    );
    send(&mut run, 1, 1, "");
    assert!(state(&run).contains(r#""total":8"#), "{}", state(&run));
}

#[test]
fn a_store_with_nothing_for_the_program_is_logged_as_read() {
    for empty in ["{}", r#"{"other": 1}"#] {
        let mut run = start();
        assert!(run.restore_kept(&json(empty)).unwrap());
        let log = run.log_from(0);
        assert_eq!(
            wb_base::canonical(&log[0].json_value()),
            r#"{"kept":{},"read":["total","habits"]}"#
        );
        assert_eq!(state(&run), r#"{"habits":[],"seen":0,"total":0}"#);
        assert_eq!(run.take_kept(), None, "init's own values are not written");
        // a `.demand` Program's first visit keeps what its first input changes
        send(&mut run, 1, 2, "");
        assert_eq!(
            kept_text(run.take_kept()),
            Some(r#"{"habits":[],"total":2}"#.to_string())
        );
    }
}

#[test]
fn a_run_whose_log_has_no_read_of_the_store_offers_nothing() {
    let mut run = start();
    send(&mut run, 1, 1, "read");
    assert_eq!(run.take_kept(), None);
}

#[test]
fn only_the_fields_the_log_says_were_read_are_offered() {
    let mut run = start();
    run.input(Input::value(
        s(0, 1),
        STORE_INPUT,
        json(r#"{"read": ["total"], "kept": {}}"#),
    ))
    .unwrap();
    send(&mut run, 1, 1, "read");
    assert_eq!(kept_text(run.take_kept()), Some(r#"{"total":1}"#.to_string()));
}

#[test]
fn a_store_entry_of_another_shape_is_refused() {
    for bad in [
        r#"{"total": 1}"#,
        r#"{"read": [1], "kept": {}}"#,
        r#"{"read": [], "kept": 3}"#,
        "3",
    ] {
        let mut run = start();
        let e = run.input(Input::value(s(0, 1), STORE_INPUT, json(bad))).unwrap_err();
        assert_eq!(e.code, "N012", "{bad}: {e:?}");
    }
}

#[test]
fn a_program_with_no_persist_takes_nothing() {
    let ck = checked(
        "record S { n: int = 0 }\npub builder C { x: int = 0 }\npub language C {\n fn init(p: C) -> S { return S() }\n fn step(st: inout S, p: C) { }\n}\npub let c = C()",
    );
    let mut plain = Run::start(ck, "c", RunOptions::default()).unwrap();
    assert!(!plain.restore_kept(&json(r#"{"n": 5}"#)).unwrap());
    assert!(plain.log_from(0).is_empty());
    assert_eq!(plain.take_kept(), None);
}

#[test]
fn a_restore_after_an_instant_is_refused() {
    let mut run = start();
    send(&mut run, 1, 1, "");
    let e = run.restore_kept(&json(STORED)).unwrap_err();
    assert_eq!(e.code, "N021", "{e:?}");
    assert!(state(&run).contains(r#""total":1"#), "{}", state(&run));
}

#[test]
fn a_kept_value_of_another_shape_is_dropped_with_a_note_and_the_rest_restored() {
    for bad in [
        r#""seven""#,
        r#"[{"name": "a", "days": [], "extra": 1}]"#,
        r#"[{"name": "a"}, {"name": "b"}, {"name": "c"}, {"name": "d"}, {"name": "e"}]"#,
    ] {
        let mut run = start();
        let field = if bad.starts_with('[') { "habits" } else { "total" };
        let other = if field == "total" {
            r#""habits": [{"name": "run"}]"#
        } else {
            r#""total": 3"#
        };
        run.restore_kept(&json(&format!(r#"{{"{field}": {bad}, {other}}}"#)))
            .unwrap();
        let st = state(&run);
        assert!(
            st.contains(if field == "total" {
                r#""name":"run""#
            } else {
                r#""total":3"#
            }),
            "{st}"
        );
        assert!(
            st.contains(if field == "total" {
                r#""total":0"#
            } else {
                r#""habits":[]"#
            }),
            "{st}"
        );
        let notes = run.notes();
        assert_eq!(notes.len(), 1, "{bad}: {notes:?}");
        assert_eq!(notes[0].code, "N027");
        assert!(notes[0].message.contains(field), "{}", notes[0].message);
    }
}

#[test]
fn a_replay_restores_the_same_on_every_engine() {
    let mut run = start();
    run.restore_kept(&json(STORED)).unwrap();
    send(&mut run, 1, 2, "read");
    send(&mut run, 2, 3, "");
    let record = run.record();
    let text = record.to_text();
    let back = wb_run::RunRecord::from_json(&wb_base::parse(&text).unwrap()).unwrap();
    for engine in [EngineKind::Tree, EngineKind::Ir, EngineKind::Lir, EngineKind::C] {
        let options = RunOptions {
            engine,
            c: Some(crate::common::c_backend()),
            ..RunOptions::default()
        };
        let again = replay(checked(COUNTER), &back, options).unwrap();
        assert!(again.diverged.is_none(), "{engine:?}: {:?}", again.diverged);
        assert_eq!(again.run.engine().used, engine, "{:?}", again.run.engine().reason);
        assert_eq!(state(&again.run), state(&run), "{engine:?}");
        assert_eq!(again.run.hashes(), run.hashes(), "{engine:?}");
    }
    // the same inputs with no restore reach other hashes, so the restore is what a replay carries
    let mut plain = start();
    send(&mut plain, 1, 2, "read");
    send(&mut plain, 2, 3, "");
    assert_ne!(plain.hashes()[0].hash, run.hashes()[0].hash);
}

#[test]
fn what_to_keep_is_offered_once_when_it_changed() {
    let mut run = start();
    assert_eq!(run.take_kept(), None);
    run.restore_kept(&json(STORED)).unwrap();
    assert_eq!(run.take_kept(), None, "what was just read is not written back");
    send(&mut run, 1, 0, "");
    assert_eq!(run.take_kept(), None, "only `seen` changed");
    send(&mut run, 2, 1, "");
    send(&mut run, 3, 1, "");
    assert_eq!(
        kept_text(run.take_kept()),
        Some(r#"{"habits":[{"days":[1,2],"name":"run"}],"total":9}"#.to_string()),
        "the newest, coalesced"
    );
    assert_eq!(run.take_kept(), None);
}

#[test]
fn a_scrub_back_writes_nothing_and_playing_forward_again_writes_nothing() {
    let mut run = visited();
    send(&mut run, 1, 1, "");
    send(&mut run, 2, 1, "");
    send(&mut run, 3, 1, "");
    assert!(kept_text(run.take_kept()).unwrap().contains(r#""total":3"#));
    run.rewind(s(1, 1), Later::Keep).unwrap();
    assert!(state(&run).contains(r#""total":1"#));
    assert_eq!(run.take_kept(), None, "scrubbing is looking");
    run.run_until(s(3, 2)).unwrap();
    assert_eq!(run.take_kept(), None);
    // playing part of the way forward steps again, with values the store has passed
    run.run_until(s(2, 1)).unwrap();
    assert!(run.later().is_some());
    assert_eq!(run.take_kept(), None, "still behind the live end");
    run.run_until(s(3, 1)).unwrap();
    assert_eq!(
        run.take_kept(),
        None,
        "back at the live end with the values already kept"
    );
}

#[test]
fn a_resumed_branch_keeps_its_own_values() {
    let mut run = visited();
    send(&mut run, 1, 1, "");
    send(&mut run, 2, 10, "");
    assert!(kept_text(run.take_kept()).unwrap().contains(r#""total":11"#));
    run.rewind(s(1, 1), Later::Keep).unwrap();
    // the person acts at the scrubbed moment: a branch
    run.drop_later();
    assert_eq!(run.take_kept(), None, "the branch has not run yet");
    send(&mut run, 2, 0, "");
    assert!(
        kept_text(run.take_kept()).unwrap().contains(r#""total":1,"#) || state(&run).contains(r#""total":1"#),
        "the branch's own value"
    );
}

#[test]
fn a_dropping_rewind_writes_nothing_until_the_branch_steps() {
    // one checkpoint, so the rewind steps its way back: those steps are the replay's, not the person's
    let options = RunOptions {
        checkpoint_every: s(100, 1),
        ..RunOptions::default()
    };
    let mut run = visited_with(options);
    send(&mut run, 1, 1, "");
    send(&mut run, 2, 10, "");
    send(&mut run, 3, 100, "");
    assert!(run.take_kept().is_some());
    run.rewind(s(2, 1), Later::Drop).unwrap();
    assert!(state(&run).contains(r#""total":11"#));
    assert_eq!(run.take_kept(), None);
    send(&mut run, 3, 2, "");
    assert!(kept_text(run.take_kept()).unwrap().contains(r#""total":13"#));
}

#[test]
fn a_trapped_step_keeps_nothing_of_what_it_did() {
    let mut run = visited();
    send(&mut run, 1, 1, "");
    assert!(run.take_kept().is_some());
    run.input(ev(2, 500, "")).unwrap();
    assert!(run.run_until(s(2, 1)).is_err());
    assert_eq!(run.take_kept(), None);
}

#[test]
fn an_edit_that_rebuilds_a_demand_program_carries_the_kept_values() {
    let text = format!("bench 1\n{COUNTER}\n");
    let m: &'static MemorySources = Box::leak(Box::new(MemorySources::new()));
    let source = Source::new(m, "main.bench", Box::leak(text.clone().into_boxed_str()));
    let mut run = Run::start_source(&source, "b", RunOptions::default()).unwrap();
    run.restore_kept(&json(STORED)).unwrap();
    send(&mut run, 1, 1, "");
    run.rebuild_now(&text.replace("st.seen += 1", "st.seen += 2")).unwrap();
    assert!(state(&run).contains(r#""total":8"#), "{}", state(&run));
    assert!(state(&run).contains(r#""name":"run""#), "{}", state(&run));
    // another shape: dropped with a note, the field is init's
    run.rebuild_now(
        &text
            .replace("persist total: int = 0", "persist total: String = \"none\"")
            .replace("st.total += e.add", "st.total += \"x\""),
    )
    .unwrap();
    assert!(state(&run).contains(r#""total":"none""#), "{}", state(&run));
    assert!(
        run.notes()
            .iter()
            .any(|n| n.code == "N027" && n.message.contains("total")),
        "{:?}",
        run.notes()
    );
    let record = run.record();
    let again = wb_run::replay_source(&source, &record, RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(state(&again.run), state(&run));
}

/// Two parts, each with a kept field; the first's feeds the second over a value wire.
fn pair() -> Fixture {
    let m = MemorySources::new().with_package(
        "keep",
        "bench 1\nrecord St { persist level: int = 1, out shown = level, got: int = 0, persist taps: int = 0 }\n\
         record Tap { n: int }\nexport builder Knob { x: int = 0 }\npub language Knob {\n\
         fn init(p: Knob) -> St { return St() }\n\
         fn text(st: St, p: Knob) -> String { return \"{st.level}\" }\n\
         fn step(st: inout St, p: Knob, tap: [Tap max 4], level: int = 0) {\n\
         st.got = level\n  for e in tap { st.level += e.n\n  st.taps += 1 }\n  }\n}\n",
    );
    let entry = "bench 1\nuse workbench { Workbench }\nuse keep { Knob }\nlet a = Knob()\nlet c = Knob()\n\
        pub let w = Workbench()\n  .part(a)\n  .part(c)\n  .wire(from: a.out.shown, to: c.in.level)\n  .show(a)\n";
    fixture(&m, entry, "w")
}

fn part_state(run: &WorkbenchRun, part: &str) -> String {
    wb_base::canonical(&run.state_json(part).unwrap())
}

#[test]
fn a_workbench_keeps_each_parts_values_and_a_wire_carries_the_restored_one() {
    let f = pair();
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap();
    let parts = vec![
        ("a".to_string(), json(r#"{"level": 5}"#)),
        ("c".to_string(), json(r#"{"taps": 2}"#)),
    ];
    assert!(run.restore_kept(&parts).unwrap());
    run.run_until(s(0, 1));
    assert!(part_state(&run, "a").contains(r#""level":5"#));
    assert!(
        part_state(&run, "c").contains(r#""got":5"#),
        "{}",
        part_state(&run, "c")
    );
    assert!(part_state(&run, "c").contains(r#""taps":2"#));
    assert!(run.take_kept().is_empty(), "nothing changed");
    run.input(Input::event(s(1, 1), "a.tap", json(r#"{"n": 3}"#))).unwrap();
    run.run_until(s(1, 1));
    let kept: Vec<(String, String)> = run
        .take_kept()
        .into_iter()
        .map(|(p, v)| (p, wb_base::canonical(&v)))
        .collect();
    assert_eq!(kept, [("a".to_string(), r#"{"level":8,"taps":1}"#.to_string())]);

    let record = run.record();
    let again = replay_workbench(&f.ck, &f.composed, &record, RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(part_state(&again.run, "c"), part_state(&run, "c"));

    // a scrub to the start writes nothing and brings back the restored values, not init's
    run.rewind(s(0, 1), Later::Keep);
    assert!(
        part_state(&run, "a").contains(r#""level":5"#),
        "{}",
        part_state(&run, "a")
    );
    assert!(
        part_state(&run, "c").contains(r#""got":5"#),
        "{}",
        part_state(&run, "c")
    );
    assert!(run.take_kept().is_empty());
}

#[test]
fn a_workbench_dropping_rewind_writes_nothing_though_its_parts_step_again() {
    let f = pair();
    let options = RunOptions {
        checkpoint_every: s(100, 1),
        ..RunOptions::default()
    };
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, options).unwrap();
    // a first visit: the store was read and holds nothing for either part
    assert!(run.restore_kept(&[]).unwrap());
    for t in 1..4 {
        run.input(Input::event(s(t, 1), "a.tap", json(r#"{"n": 1}"#))).unwrap();
        run.run_until(s(t, 1));
    }
    assert!(!run.take_kept().is_empty());
    run.rewind(s(2, 1), Later::Drop);
    assert!(run.take_kept().is_empty(), "{:?}", part_state(&run, "a"));
}

#[test]
fn a_workbench_says_which_parts_kept_value_it_dropped() {
    let f = pair();
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap();
    run.restore_kept(&[("c".to_string(), json(r#"{"taps": "two"}"#))])
        .unwrap();
    let notes = run.notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].code == "N027" && notes[0].message.contains("part `c`"),
        "{notes:?}"
    );
}
