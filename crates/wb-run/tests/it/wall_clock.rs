//! The wall clock (bench/HOST.md `[host.date]`, `[host.date-log]`): a `WallTime` parameter of `step`, found by its type;
//! the run logs the clock once at its start and again only when it drifts more than a second from start plus T, so a
//! replay sees the same `WallTime` at every step.

use crate::common;
use common::{checked, s};
use wb_host::DEFAULT_NOW_EPOCH_MS as DEFAULT_WALL_EPOCH_MS;
use wb_run::{InputKind, Later, Run, RunOptions, WALL_INPUT, WallReading, replay};

/// 2026-01-01T12:00:00Z.
const E0: i64 = 1_767_268_800_000;

fn reading(epoch_ms: i64, offset_minutes: i32) -> WallReading {
    WallReading {
        epoch_ms,
        offset_minutes,
    }
}

/// A program that keeps the local milliseconds each step read, and the offset of the last one.
fn program(clock: &str) -> String {
    format!(
        r#"
use host {{ WallTime, localMs }}
record State {{ seen: [i64 max 64] = [], offset: int = 0, steps: int = 0 }}
pub builder B {{ x: int = 0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return {clock} }}
  fn init(p: B) -> State {{ return State() }}
  fn step(st: inout State, p: B, w: WallTime) {{
    st.seen.push(localMs(w))
    st.offset = w.offsetMinutes
    st.steps += 1
  }}
}}
pub let b = B()
"#
    )
}

fn start(clock: &str) -> Run<'static> {
    Run::start(checked(&program(clock)), "b", RunOptions::default()).unwrap()
}

fn seen(run: &Run) -> Vec<i64> {
    let state = run.state_json();
    let list = state.get("seen").and_then(|v| v.as_array()).expect("seen");
    // a 64-bit integer is a string of digits in the kit's JSON
    list.iter()
        .map(|v| v.as_str().expect("digits").parse::<i64>().expect("i64"))
        .collect()
}

fn wall_entries(run: &Run) -> Vec<wb_run::Input> {
    run.log_from(0)
        .into_iter()
        .filter(|i| i.kind == InputKind::Value && i.name == WALL_INPUT)
        .collect()
}

#[test]
fn a_run_given_no_clock_reads_the_fixed_date_advancing_with_t() {
    let mut run = start(".tick(seconds: 1.0)");
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(
        seen(&run),
        [
            DEFAULT_WALL_EPOCH_MS,
            DEFAULT_WALL_EPOCH_MS + 1000,
            DEFAULT_WALL_EPOCH_MS + 2000
        ]
    );
    assert!(wall_entries(&run).is_empty(), "nothing is logged without a clock");
}

#[test]
fn the_clock_is_logged_once_at_the_start_and_then_advances_with_t() {
    let mut run = start(".tick(seconds: 1.0)");
    assert!(run.observe_wall(reading(E0, 0)).unwrap(), "the first reading is logged");
    assert!(
        !run.observe_wall(reading(E0, 0)).unwrap(),
        "the same reading again is not logged twice, though no instant has run"
    );
    run.run_until(s(2, 1)).unwrap();
    // the host reads the clock again, a second and a half per two seconds of T: well within a second of start plus T
    assert!(!run.observe_wall(reading(E0 + 2000 + 400, 0)).unwrap());
    run.run_until(s(3, 1)).unwrap();
    assert_eq!(seen(&run), [E0, E0 + 1000, E0 + 2000, E0 + 3000]);
    assert_eq!(wall_entries(&run).len(), 1);
}

#[test]
fn a_drift_past_a_second_is_logged_and_a_replay_sees_the_same_wall_time_at_every_step() {
    let mut run = start(".tick(seconds: 1.0)");
    run.observe_wall(reading(E0, 0)).unwrap();
    run.run_until(s(2, 1)).unwrap();
    // a laptop slept for ten minutes
    let slept = E0 + 2000 + 600_000;
    assert!(run.observe_wall(reading(slept, 0)).unwrap(), "past a second is a drift");
    run.run_until(s(4, 1)).unwrap();
    // 900 ms off is not a drift; 1500 ms is
    assert!(!run.observe_wall(reading(slept + 2000 + 900, 0)).unwrap());
    run.run_until(s(5, 1)).unwrap();
    assert!(run.observe_wall(reading(slept + 3000 + 1500, 0)).unwrap());
    run.run_until(s(7, 1)).unwrap();

    let entries = wall_entries(&run);
    assert_eq!(entries.len(), 3, "one at the start plus the two drifts: {entries:?}");
    let want = seen(&run);
    assert_eq!(want.len(), 8);
    // the step at 2 s is the last of the first stretch; the sleep shows from the next instant on
    assert_eq!(want[2], E0 + 2000);
    assert!(want[3] >= slept, "{want:?}");

    // a replay of the record reads the log only: the same value at every step
    let record = run.record();
    let again = replay(checked(&program(".tick(seconds: 1.0)")), &record, RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(seen(&again.run), want);
    assert_eq!(again.run.hashes(), run.hashes());
    assert_eq!(wall_entries(&again.run), entries);
}

#[test]
fn the_logged_entry_is_the_clock_at_its_stamp_in_the_programs_own_type() {
    let mut run = start(".tick(seconds: 1.0)");
    run.observe_wall(reading(E0, -300)).unwrap();
    let entries = wall_entries(&run);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].t, s(0, 1));
    assert_eq!(
        wb_base::canonical(&entries[0].json_value()),
        format!(r#"{{"epochMs":"{E0}","offsetMinutes":-300}}"#)
    );
    run.run_until(s(1, 1)).unwrap();
    assert_eq!(seen(&run), [E0 - 300 * 60_000, E0 - 300 * 60_000 + 1000]);
}

#[test]
fn a_change_of_zone_is_logged_though_the_instant_has_not_moved() {
    let mut run = start(".tick(seconds: 1.0)");
    run.observe_wall(reading(E0, 0)).unwrap();
    run.run_until(s(1, 1)).unwrap();
    assert!(
        run.observe_wall(reading(E0 + 1000, 60)).unwrap(),
        "the person flew east"
    );
    run.run_until(s(3, 1)).unwrap();
    let state = run.state_json();
    assert_eq!(state.get("offset").and_then(|v| v.as_f64()), Some(60.0));
    assert_eq!(wall_entries(&run).len(), 2);
}

#[test]
fn an_entry_stamped_after_an_instant_that_already_ran_lands_a_millisecond_later() {
    let mut run = start(".tick(seconds: 1.0)");
    run.observe_wall(reading(E0, 0)).unwrap();
    run.run_until(s(1, 1)).unwrap();
    // the instant at 1 s ran: the entry cannot be stamped at it (N021 otherwise)
    run.observe_wall(reading(E0 + 1000 + 5000, 0)).unwrap();
    assert_eq!(wall_entries(&run)[1].t, s(1001, 1000));
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(seen(&run)[2], E0 + 6000 + 1000);
}

#[test]
fn a_run_with_no_wall_time_port_logs_nothing() {
    let src = "record State { n: int = 0 }\npub builder B { x: int = 0 }\npub language B {\n  fn clock(p: B) -> Clock { return .tick(seconds: 1.0) }\n  fn init(p: B) -> State { return State() }\n  fn step(st: inout State, p: B) { st.n += 1 }\n}\npub let b = B()\n";
    let mut run = Run::start(checked(src), "b", RunOptions::default()).unwrap();
    assert!(!run.observe_wall(reading(E0, 0)).unwrap());
    assert!(run.log_from(0).is_empty());
}

#[test]
fn the_clock_never_wakes_a_demand_program() {
    let mut run = start(".demand");
    run.observe_wall(reading(E0, 0)).unwrap();
    run.run_until(s(5, 1)).unwrap();
    run.observe_wall(reading(E0 + 5000 + 60_000, 0)).unwrap();
    run.run_until(s(6, 1)).unwrap();
    assert!(
        run.hashes().is_empty(),
        "a demand step runs for an input, not for the clock"
    );
}

/// A host steps once after it logs an event. The clock's entry makes no instant of its own, so that step is the event's.
#[test]
fn the_first_event_of_a_demand_program_with_a_clock_steps_it_at_once() {
    let src = "use host { WallTime, localMs }\nrecord Go { n: int = 0 }\nrecord State { ms: i64 = 0, steps: int = 0 }\npub builder B { x: int = 0 }\npub language B {\n  fn init(p: B) -> State { return State() }\n  fn step(st: inout State, p: B, w: WallTime, go: [Go max 4]) {\n    st.ms = localMs(w)\n    for g in go { st.steps += 1 }\n  }\n}\npub let b = B()\n";
    let ck = checked(src);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.observe_wall(reading(E0, 0)).unwrap();
    assert_eq!(run.next_instant(), None, "the clock's entry is no input to step on");
    run.input(wb_run::Input::event(s(1, 1000), "go", common::json("{}")))
        .unwrap();
    assert_eq!(run.step().unwrap(), Some(s(1, 1000)));
    let state = wb_base::canonical(&run.state_json());
    assert!(state.contains(r#""steps":1"#), "{state}");
    assert!(state.contains(&format!(r#""ms":"{}""#, E0 + 1)), "{state}");
    let again = replay(ck, &run.record(), RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
}

#[test]
fn a_rewind_brings_back_the_wall_time_the_moment_had() {
    let mut run = start(".tick(seconds: 1.0)");
    run.observe_wall(reading(E0, 0)).unwrap();
    run.run_until(s(2, 1)).unwrap();
    run.observe_wall(reading(E0 + 2000 + 60_000, 0)).unwrap();
    run.run_until(s(4, 1)).unwrap();
    let before = seen(&run);
    run.rewind(s(1, 1), Later::Keep).unwrap();
    assert_eq!(seen(&run), &before[..2]);
    run.run_until(s(4, 1)).unwrap();
    assert_eq!(seen(&run), before);
}

// ---- a workbench's parts ----

const DATED: &str = r#"bench 1
use host { WallTime, localMs }
export record Seen { ms: i64 }
record State { last: i64 = 0, steps: int = 0 }
export builder Dated { x: int = 0 }
pub language Dated {
  fn clock(p: Dated) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: Dated) -> State { return State() }
  fn step(st: inout State, p: Dated, w: WallTime) {
    st.last = localMs(w)
    st.steps += 1
  }

  fn text(st: State, p: Dated) -> String {
    return "{st.last}"
  }
}
"#;

#[test]
fn a_workbench_logs_the_clock_under_the_part_and_a_replay_agrees() {
    use crate::composed::{self, fixture};
    let m = bench_check::MemorySources::new().with_package("dated", DATED);
    let entry = "bench 1\nuse workbench { Workbench }\nuse dated { Dated }\nlet d = Dated()\npub let w = Workbench()\n  .part(d)\n  .show(d)\n";
    let f = fixture(&m, entry, "w");
    let mut run = wb_run::WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap();
    assert!(run.observe_wall(reading(E0, 0)).unwrap());
    assert!(!run.observe_wall(reading(E0, 0)).unwrap(), "once");
    run.run_until(s(2, 1));
    let last = |run: &wb_run::WorkbenchRun| {
        run.state_json("d")
            .and_then(|v| v.get("last").and_then(|l| l.as_str().map(str::to_string)))
            .expect("last")
    };
    assert_eq!(last(&run), (E0 + 2000).to_string());
    assert_eq!(run.log().len(), 1);
    assert_eq!(run.log()[0].name, "d.host.date");
    assert_eq!(run.log()[0].kind, InputKind::Value);

    let record = run.record();
    let again = wb_run::replay_workbench(&f.ck, &f.composed, &record, RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(last(&again.run), (E0 + 2000).to_string());
    let _ = composed::LENSBENCH;
}

// ---- review probes (revclk87) ----

const BEAT: &str = r#"bench 1
record State { n: int = 0 }
export builder Beat { x: int = 0 }
pub language Beat {
  fn clock(p: Beat) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: Beat) -> State { return State() }
  fn step(st: inout State, p: Beat) { st.n += 1 }
  fn text(st: State, p: Beat) -> String { return "{st.n}" }
}
"#;

#[test]
fn a_workbench_logs_a_drift_though_another_part_ran_an_instant_at_that_t() {
    use crate::composed::fixture;
    let dated = DATED.replace("seconds: 1.0", "seconds: 3.0");
    let m = bench_check::MemorySources::new()
        .with_package("dated", &dated)
        .with_package("beat", BEAT);
    let entry = "bench 1\nuse workbench { Workbench }\nuse dated { Dated }\nuse beat { Beat }\nlet d = Dated()\nlet b = Beat()\npub let w = Workbench()\n  .part(d)\n  .part(b)\n  .show(d)\n";
    let f = fixture(&m, entry, "w");
    let mut run = wb_run::WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap();
    run.observe_wall(reading(E0, 0)).unwrap();
    run.run_until(s(2, 1));
    // the laptop slept; Beat's instant at 2 s already ran
    let logged = run.observe_wall(reading(E0 + 2000 + 600_000, 0));
    assert!(matches!(logged, Ok(true)), "{logged:?}");
    run.run_until(s(7, 1));
    let record = run.record();
    let again = wb_run::replay_workbench(&f.ck, &f.composed, &record, RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(again.run.state_json("d"), run.state_json("d"));
    assert!(again.run.state_json("d").is_some());
}

#[test]
fn a_rebuild_that_drops_and_regains_the_wall_time_replays_and_rewinds() {
    use wb_run::{Seconds, Source};
    let with = program(".tick(seconds: 1.0)");
    let without = "record State { seen: [i64 max 64] = [], offset: int = 0, steps: int = 0 }\npub builder B { x: int = 0 }\npub language B {\n  fn clock(p: B) -> Clock { return .tick(seconds: 1.0) }\n  fn init(p: B) -> State { return State() }\n  fn step(st: inout State, p: B) { st.steps += 1 }\n}\npub let b = B()\n";
    let src = |t: &str| {
        let provider = Box::leak(Box::new(bench_check::MemorySources::new()));
        Source::new(
            provider,
            "main.bench",
            Box::leak(format!("bench 1\n{t}").into_boxed_str()),
        )
    };
    let mut run = Run::start_source(&src(&with), "b", RunOptions::default()).unwrap();
    run.observe_wall(reading(E0, 0)).unwrap();
    run.run_until(s(2, 1)).unwrap();
    run.rebuild_now(&format!("bench 1\n{without}")).unwrap();
    run.run_until(s(4, 1)).unwrap();
    run.rebuild_now(&format!("bench 1\n{with}")).unwrap();
    run.observe_wall(reading(E0 + 4000, 0)).unwrap();
    run.run_until(s(7, 1)).unwrap();
    let want = run.hashes().to_vec();
    let record = run.record();
    let again = wb_run::replay_source(&src(&with), &record, RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(again.run.hashes(), &want[..]);
    let mut run = again.run;
    run.rewind(Seconds::new(1, 1).unwrap(), wb_run::Later::Keep).unwrap();
    run.run_until(s(7, 1)).unwrap();
    assert_eq!(run.hashes(), &want[..]);
}

#[test]
fn a_workbench_rewind_restores_each_parts_wall_time() {
    use crate::composed::fixture;
    let m = bench_check::MemorySources::new().with_package("dated", DATED);
    let entry = "bench 1\nuse workbench { Workbench }\nuse dated { Dated }\nlet d = Dated()\npub let w = Workbench()\n  .part(d)\n  .show(d)\n";
    let f = fixture(&m, entry, "w");
    let mut run = wb_run::WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap();
    run.observe_wall(reading(E0, 0)).unwrap();
    run.run_until(s(2, 1));
    run.observe_wall(reading(E0 + 2000 + 90_000, 60)).unwrap();
    run.run_until(s(5, 1));
    let want = run.state_json("d");
    run.rewind(s(1, 1), wb_run::Later::Keep);
    run.run_until(s(5, 1));
    assert_eq!(run.state_json("d"), want);
    let again = wb_run::replay_workbench(&f.ck, &f.composed, &run.record(), RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(again.run.state_json("d"), want);
}

#[test]
fn a_record_read_back_from_its_text_replays_the_wall_time() {
    let mut run = start(".tick(seconds: 1.0)");
    run.observe_wall(reading(E0 - 86_400_000 * 40_000, -570)).unwrap();
    run.run_until(s(3, 1)).unwrap();
    let want = seen(&run);
    let record = run.record();
    let back = wb_run::RunRecord::from_json(&wb_base::parse(&record.to_text()).unwrap()).unwrap();
    let again = replay(checked(&program(".tick(seconds: 1.0)")), &back, RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(seen(&again.run), want);
}

#[test]
fn lag_the_run_itself_caused_is_no_drift_and_a_jump_past_it_is() {
    let mut run = start(".tick(seconds: 1.0)");
    run.observe_wall(reading(E0, 0)).unwrap();
    run.run_until(s(2, 1)).unwrap();
    // two seconds of T took the host ten: eight of them the run's own
    assert!(!run.observe_wall_behind(reading(E0 + 10_000, 0), 8_000).unwrap());
    assert!(!run.observe_wall_behind(reading(E0 + 10_900, 0), 8_000).unwrap());
    assert!(
        run.observe_wall_behind(reading(E0 + 11_500, 0), 8_000).unwrap(),
        "past the lag by over a second"
    );
    assert_eq!(wall_entries(&run).len(), 2);
}
