//! One Program's run: build, clock, init, step with event and value ports, text, value outputs,
//! event outputs and params (the retired JS run module's invariants that carry over to one Program; MODULES.md
//! "Ports" and "Build time and run time").

use crate::common;
use common::{checked, json, s};
use wb_run::{Clock, Input, Run, RunOptions, Seconds};

/// A ticking Program with every kind of port: a union event input, a `last` input, a value input
/// with a default, `Time`, `Rng` and an event output; `out` fields, one derived.
const TICKER: &str = r#"
record Note { pitch: int }
union Edit { add(n: int), reset }

pub builder Counter {
  start: int = 0,
  period: f64 = 0.25,
}

record Clocked { now: f64, dt: f64 }

record State {
  out total: int,
  steps: int = 0,
  seen: [String] = [String](),
  times: [Clocked] = [Clocked](),
  lastNote: int = -1,
  out stepsOut = steps,
}

let gainDefault: int = 1

let boost = param(10, in: 0...100)

pub language Counter {
  fn clock(p: Counter) -> Clock { return .tick(seconds: p.period) }
  fn init(p: Counter) -> State { return State(total: p.start) }
  fn step(st: inout State, p: Counter, edits: [Edit max 2], notes: [Note last 1], gain: int = gainDefault, t: Time, sent: inout [Note max 4]) {
    st.steps += 1
    st.times.push(Clocked(now: t.now, dt: t.dt))
    for e in edits {
      match e {
        .add(n) => {
          st.total += n * gain
          st.seen.push("add {n}")
        }
        .reset => {
          st.total = 0
          st.seen.push("reset")
        }
      }
    }
    for n in notes {
      st.lastNote = n.pitch
      sent.push(Note(pitch: n.pitch + boost.value))
    }
  }
  fn text(st: State, p: Counter) -> String { return "total {st.total} after {st.steps} steps" }
}

pub let counter = Counter().start(5)
"#;

fn ticker() -> Run<'static> {
    Run::start(checked(TICKER), "counter", RunOptions::default()).expect("starts")
}

fn output(run: &Run, name: &str) -> String {
    wb_base::canonical(&run.output_json(name).unwrap_or_else(|| panic!("no output {name}")))
}

#[test]
fn a_run_builds_reads_its_clock_and_inits() {
    let run = ticker();
    assert_eq!(run.clock(), Clock::Tick(s(1, 4)));
    assert_eq!(run.t(), Seconds::ZERO);
    assert_eq!(output(&run, "total"), "5");
    assert_eq!(output(&run, "stepsOut"), "0");
    assert!(run.hashes().is_empty(), "init is no step");
}

#[test]
fn a_tick_steps_at_every_multiple_of_its_period_from_zero() {
    let mut run = ticker();
    run.run_until(s(3, 4)).unwrap();
    let ts: Vec<String> = run.hashes().iter().map(|h| h.t.text()).collect();
    assert_eq!(ts, ["0/1", "1/4", "1/2", "3/4"]);
    assert_eq!(run.t(), s(3, 4));
    assert_eq!(output(&run, "stepsOut"), "4");
}

#[test]
fn time_is_the_instant_and_the_time_since_the_previous_step() {
    let mut run = ticker();
    run.run_until(s(1, 2)).unwrap();
    let state = wb_base::canonical(&run.state_json());
    assert!(
        state.contains(r#""times":[{"dt":0,"now":0},{"dt":0.25,"now":0.25},{"dt":0.25,"now":0.5}]"#),
        "{state}"
    );
}

#[test]
fn records_on_a_merged_union_input_arrive_in_send_order() {
    let mut run = ticker();
    // Logged out of stamp order: the stamps decide, then the order of logging.
    run.input(Input::event(s(1, 10), "reset", json("null"))).unwrap();
    run.input(Input::event(s(1, 20), "add", json(r#"{"n": 2}"#))).unwrap();
    run.input(Input::event(s(1, 10), "add", json(r#"{"n": 3}"#))).unwrap();
    run.run_until(s(1, 4)).unwrap();
    let state = wb_base::canonical(&run.state_json());
    assert!(state.contains(r#""seen":["add 2","reset"]"#), "{state}");
    run.run_until(s(1, 2)).unwrap();
    let state = wb_base::canonical(&run.state_json());
    assert!(state.contains(r#""seen":["add 2","reset","add 3"]"#), "{state}");
    assert_eq!(output(&run, "total"), "3");
}

#[test]
fn past_a_union_inputs_max_the_rest_wait_for_the_next_step_in_order() {
    let mut run = ticker();
    for n in 1..=5 {
        run.input(Input::event(s(1, 10), "add", json(&format!(r#"{{"n": {n}}}"#))))
            .unwrap();
    }
    run.run_until(s(1, 4)).unwrap();
    assert_eq!(output(&run, "total"), "8", "5 + 1 + 2 at 1/4");
    run.run_until(s(1, 2)).unwrap();
    assert_eq!(output(&run, "total"), "15", "+ 3 + 4 at 1/2");
    run.run_until(s(3, 4)).unwrap();
    assert_eq!(output(&run, "total"), "20", "+ 5 at 3/4");
    let state = wb_base::canonical(&run.state_json());
    assert!(
        state.contains(r#""seen":["add 1","add 2","add 3","add 4","add 5"]"#),
        "{state}"
    );
}

#[test]
fn a_last_input_keeps_the_latest_records_and_counts_what_it_drops() {
    let mut run = ticker();
    for pitch in [60, 62, 64] {
        run.input(Input::event(
            s(1, 10),
            "notes",
            json(&format!(r#"{{"pitch": {pitch}}}"#)),
        ))
        .unwrap();
    }
    run.run_until(s(1, 4)).unwrap();
    let state = wb_base::canonical(&run.state_json());
    assert!(state.contains(r#""lastNote":64"#), "{state}");
    assert_eq!(run.dropped("notes"), 2);
}

#[test]
fn a_value_input_reads_its_default_until_set_then_the_latest_value() {
    let mut run = ticker();
    run.input(Input::event(s(0, 1), "add", json(r#"{"n": 1}"#))).unwrap();
    run.input(Input::value(s(1, 10), "gain", json("10"))).unwrap();
    run.input(Input::event(s(1, 10), "add", json(r#"{"n": 1}"#))).unwrap();
    run.run_until(s(1, 4)).unwrap();
    assert_eq!(output(&run, "total"), "16", "5 + 1 * 1 at 0, + 1 * 10 at 1/4");
}

#[test]
fn an_event_output_starts_empty_each_step_and_what_it_pushes_is_kept_with_its_instant() {
    let mut run = ticker();
    run.input(Input::event(s(1, 10), "notes", json(r#"{"pitch": 60}"#)))
        .unwrap();
    run.run_until(s(1, 2)).unwrap();
    let sent: Vec<(String, String, String)> = run
        .emitted()
        .iter()
        .map(|e| (e.t.text(), e.port.clone(), e.record.show()))
        .collect();
    assert_eq!(sent, [("1/4".to_string(), "sent".to_string(), "{70}".to_string())]);
}

#[test]
fn the_text_hook_describes_the_state_now() {
    let mut run = ticker();
    run.run_until(s(1, 4)).unwrap();
    assert_eq!(run.text().unwrap(), "total 5 after 2 steps");
}

#[test]
fn a_param_is_listed_with_its_range_and_an_input_changes_what_lambdas_and_hooks_read() {
    let mut run = ticker();
    let params: Vec<_> = run.params().iter().map(|p| (p.name.clone(), p.int, p.range)).collect();
    assert_eq!(params, [("boost".to_string(), true, Some((0.0, 100.0)))]);
    run.input(Input::param(s(1, 10), "boost", json("20"))).unwrap();
    run.input(Input::event(s(1, 10), "notes", json(r#"{"pitch": 60}"#)))
        .unwrap();
    run.run_until(s(1, 4)).unwrap();
    assert_eq!(run.emitted()[0].record.show(), "{80}");
    assert_eq!(run.param_value("boost").map(|v| v.show()), Some("{20}".into()));
}

#[test]
fn a_param_input_out_of_range_or_not_whole_is_refused_and_the_run_is_unchanged() {
    let mut run = ticker();
    for bad in ["101", "-1", "2.5", "\"x\""] {
        let e = run.input(Input::param(s(1, 10), "boost", json(bad))).unwrap_err();
        assert_eq!(e.code, "N008", "{bad}: {e:?}");
    }
    assert!(run.log().inputs.is_empty());
    run.input(Input::param(s(1, 10), "boost", json("100"))).unwrap();
}

#[test]
fn an_input_naming_no_input_or_of_the_wrong_kind_is_refused() {
    let mut run = ticker();
    let cases = [
        (Input::event(s(0, 1), "nope", json("{}")), "N011"),
        (Input::event(s(0, 1), "gain", json("1")), "N011"),
        (Input::event(s(0, 1), "sent", json(r#"{"pitch": 1}"#)), "N011"),
        (Input::value(s(0, 1), "notes", json(r#"{"pitch": 1}"#)), "N011"),
        (Input::param(s(0, 1), "gainDefault", json("1")), "N011"),
        (Input::event(s(0, 1), "add", json(r#"{"m": 1}"#)), "N012"),
        (Input::value(s(0, 1), "gain", json("1.5")), "N012"),
    ];
    for (input, code) in cases {
        let name = input.name.clone();
        assert_eq!(run.input(input).unwrap_err().code, code, "{name}");
    }
    assert!(run.log().inputs.is_empty());
    run.input(Input::event(s(0, 1), "add", json(r#"{"n": 1}"#))).unwrap();
}

#[test]
fn an_input_stamped_at_or_before_the_last_instant_run_is_refused() {
    let mut run = ticker();
    run.run_until(s(1, 4)).unwrap();
    let e = run.input(Input::event(s(1, 4), "reset", json("null"))).unwrap_err();
    assert_eq!(e.code, "N021");
    // Between the last instant and the place the run stands: still to come for the step.
    run.run_until(s(3, 10)).unwrap();
    run.input(Input::event(s(26, 100), "reset", json("null"))).unwrap();
}

#[test]
fn a_run_is_the_same_however_it_is_chunked() {
    let script = |run: &mut Run| {
        run.input(Input::event(s(1, 10), "add", json(r#"{"n": 4}"#))).unwrap();
        run.input(Input::value(s(3, 10), "gain", json("3"))).unwrap();
        run.input(Input::event(s(7, 10), "add", json(r#"{"n": 4}"#))).unwrap();
    };
    let mut whole = ticker();
    script(&mut whole);
    whole.run_until(s(2, 1)).unwrap();
    let mut chunked = ticker();
    script(&mut chunked);
    for k in 1..=20 {
        chunked.run_until(s(k, 10)).unwrap();
    }
    assert_eq!(whole.hashes(), chunked.hashes());
    assert_eq!(whole.hashes().len(), 9);
}

#[test]
fn a_program_name_the_files_lack_is_refused() {
    let e = Run::start(checked(TICKER), "nope", RunOptions::default())
        .err()
        .unwrap();
    assert_eq!(e.code, "N009");
}

#[test]
fn a_trap_in_a_step_stops_the_run_at_that_instant() {
    let src = r#"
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
    let mut run = Run::start(checked(src), "b", RunOptions::default()).unwrap();
    let e = run.run_until(s(5, 1)).unwrap_err();
    assert_eq!((e.code, e.t), ("N015", Some(s(2, 1))), "{e:?}");
    assert_eq!(run.stopped().map(|e| e.code), Some("N015"));
    assert_eq!(run.hashes().len(), 2);
    assert_eq!(run.step().unwrap(), None, "a stopped run has no next instant");
}

#[test]
fn a_frame_clock_steps_headless_at_every_sixtieth_of_a_second() {
    let src = r#"
pub builder B { n: int = 0 }
record S { k: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .frame }
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B) { st.k += 1 }
}
pub let b = B()
"#;
    let mut run = Run::start(checked(src), "b", RunOptions::default()).unwrap();
    assert_eq!(run.clock(), Clock::Frame);
    run.run_until(s(1, 20)).unwrap();
    let ts: Vec<String> = run.hashes().iter().map(|h| h.t.text()).collect();
    assert_eq!(ts, ["0/1", "1/60", "1/30", "1/20"]);
}

#[test]
fn a_program_of_data_with_no_init_cannot_be_played() {
    let src = r#"
pub builder B { n: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
}
pub let b = B()
"#;
    let e = Run::start(checked(src), "b", RunOptions::default()).err().unwrap();
    assert_eq!(e.code, "N022");
}

#[test]
fn a_value_input_with_no_default_must_have_a_value_before_the_first_step() {
    let src = r#"
pub builder B { n: int = 0 }
record S { k: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B, level: int) { st.k = level }
}
pub let b = B()
"#;
    let mut run = Run::start(checked(src), "b", RunOptions::default()).unwrap();
    assert_eq!(run.step().unwrap_err().code, "N023");
    let mut run = Run::start(checked(src), "b", RunOptions::default()).unwrap();
    run.input(Input::value(s(0, 1), "level", json("7"))).unwrap();
    run.run_until(s(1, 1)).unwrap();
    assert_eq!(wb_base::canonical(&run.state_json()), r#"{"k":7}"#);
}
