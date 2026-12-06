//! MODULES.md's run-time rules, each with a passing (`ok!`) and a refusing (`bad!`) test, named by
//! the rule id: bench-check's `tests/coverage_modules.rs` reads these marks.

use crate::common;
use common::{checked, json, s};
use wb_run::{Clock, Input, Run, RunOptions, replay};

macro_rules! ok {
    ($name:ident, $id:literal, $body:block) => {
        #[test]
        fn $name() $body
    };
}

macro_rules! bad {
    ($name:ident, $id:literal, $body:block) => {
        #[test]
        fn $name() $body
    };
}

/// A language with `step` and no `clock`, whose step keeps each `Time` it is handed.
const NO_CLOCK: &str = r#"
pub builder B { n: int = 0 }
record Seen { now: f64, dt: f64, n: int }
record S { seen: [Seen] = [Seen]() }
record Poke { n: int }
pub language B {
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B, poke: [Poke max 4], t: Time) {
    for k in poke { st.seen.push(Seen(now: t.now, dt: t.dt, n: k.n)) }
  }
}
pub let b = B()
"#;

fn state(run: &Run) -> String {
    wb_base::canonical(&run.state_json())
}

ok!(a_step_and_no_clock_steps_on_demand, "decide.default-clock", {
    let mut run = Run::start(checked(NO_CLOCK), "b", RunOptions::default()).unwrap();
    assert_eq!(run.clock(), Clock::Demand);
    assert_eq!(run.next_instant(), None, "nothing waits: no instant, not even at 0");
    run.input(Input::event(s(3, 2), "poke", json(r#"{"n": 1}"#))).unwrap();
    assert_eq!(run.next_instant(), Some(s(3, 2)));
    run.run_until(s(10, 1)).unwrap();
    let ts: Vec<String> = run.hashes().iter().map(|h| h.t.text()).collect();
    assert_eq!(ts, ["3/2"]);
});

bad!(
    a_tick_of_zero_negative_or_non_finite_stops_the_run_before_it_starts,
    "decide.default-clock",
    {
        let src = |x: &str| {
            format!(
                "pub builder B {{ n: int = 0 }}\nrecord S {{ k: int = 0 }}\nlet period: f64 = {x}\n\
             pub language B {{\n  fn clock(p: B) -> Clock {{ return .tick(seconds: period) }}\n\
               fn init(p: B) -> S {{ return S() }}\n  fn step(st: inout S, p: B) {{ st.k += 1 }}\n}}\npub let b = B()\n"
            )
        };
        for x in ["0.0", "-0.5", "nan", "inf", "0.0000001"] {
            let e = Run::start(checked(&src(x)), "b", RunOptions::default()).err().expect(x);
            assert_eq!(e.code, "N006", "{x}: {e:?}");
        }
        let run = Run::start(checked(&src("0.5")), "b", RunOptions::default()).unwrap();
        assert_eq!(run.clock(), Clock::Tick(s(1, 2)));
    }
);

/// A ticking Program that draws three numbers each step.
const DRAWS: &str = r#"
pub builder B { n: int = 0 }
record S { xs: [f64] = [f64]() }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B, rng: inout Rng) {
    for _ in 0 ..< 3 { st.xs.push(rng.next()) }
  }
}
pub let b = B()
"#;

ok!(the_rng_is_mulberry32_seeded_per_run, "decide.rng", {
    let mut run = Run::start(
        checked(DRAWS),
        "b",
        RunOptions {
            seed: 42,
            ..RunOptions::default()
        },
    )
    .unwrap();
    run.run_until(s(1, 1)).unwrap();
    let mut expected = wb_base::Rng::new(42);
    let want: Vec<f64> = (0..6).map(|_| expected.next_f64()).collect();
    let Some(wb_base::Value::Array(xs)) = run.state_json().get("xs").cloned() else {
        panic!("{}", state(&run));
    };
    let got: Vec<f64> = xs.iter().map(|x| x.as_f64().unwrap()).collect();
    assert_eq!(got, want, "one stream across the steps, the wb-base generator's");
    // Another run with the same seed draws the same.
    let mut again = Run::start(
        checked(DRAWS),
        "b",
        RunOptions {
            seed: 42,
            ..RunOptions::default()
        },
    )
    .unwrap();
    again.run_until(s(1, 1)).unwrap();
    assert_eq!(again.hashes(), run.hashes());
});

bad!(a_log_replayed_under_another_seed_diverges, "decide.rng", {
    let ck = checked(DRAWS);
    let mut run = Run::start(
        ck,
        "b",
        RunOptions {
            seed: 7,
            ..RunOptions::default()
        },
    )
    .unwrap();
    run.run_until(s(2, 1)).unwrap();
    let mut record = run.record();
    assert!(replay(ck, &record, Default::default()).unwrap().diverged.is_none());
    record.log.seed = 8;
    let e = replay(ck, &record, Default::default())
        .unwrap()
        .diverged
        .expect("diverges");
    assert_eq!((e.code, e.t), ("N005", Some(s(0, 1))), "{e:?}");
});

ok!(
    on_demand_time_is_the_inputs_stamp_and_dt_the_time_since_the_last_step,
    "decide.time",
    {
        let mut run = Run::start(checked(NO_CLOCK), "b", RunOptions::default()).unwrap();
        run.input(Input::event(s(1, 2), "poke", json(r#"{"n": 1}"#))).unwrap();
        run.input(Input::event(s(2, 1), "poke", json(r#"{"n": 2}"#))).unwrap();
        run.run_until(s(3, 1)).unwrap();
        assert_eq!(
            state(&run),
            r#"{"seen":[{"dt":0,"n":1,"now":0.5},{"dt":1.5,"n":2,"now":2}]}"#
        );
    }
);

bad!(
    time_never_goes_back_an_input_before_the_last_step_is_refused,
    "decide.time",
    {
        let mut run = Run::start(checked(NO_CLOCK), "b", RunOptions::default()).unwrap();
        run.input(Input::event(s(1, 1), "poke", json(r#"{"n": 1}"#))).unwrap();
        run.run_until(s(1, 1)).unwrap();
        let e = run
            .input(Input::event(s(1, 2), "poke", json(r#"{"n": 2}"#)))
            .unwrap_err();
        assert_eq!(e.code, "N021");
        run.input(Input::event(s(3, 2), "poke", json(r#"{"n": 3}"#))).unwrap();
        run.run_until(s(2, 1)).unwrap();
        assert_eq!(run.hashes().len(), 2);
    }
);

/// A demand Program with a union input of at most 2 a step, and a `last 1` input.
const BURST: &str = r#"
pub builder B { n: int = 0 }
union Edit { add(n: int), clear }
record Level { v: int }
record S { log: [String] = [String](), level: int = 0, steps: int = 0 }
pub language B {
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B, edits: [Edit max 2], level: [Level last 1]) {
    st.steps += 1
    for e in edits {
      match e {
        .add(n) => { st.log.push("add {n}") }
        .clear => { st.log.push("clear") }
      }
    }
    for l in level { st.level = l.v }
  }
}
pub let b = B()
"#;

ok!(
    past_a_union_lists_max_the_rest_wait_for_the_next_step_in_order,
    "decide.event-overflow",
    {
        let mut run = Run::start(checked(BURST), "b", RunOptions::default()).unwrap();
        run.input(Input::event(s(1, 1), "add", json(r#"{"n": 1}"#))).unwrap();
        run.input(Input::event(s(1, 1), "clear", json("null"))).unwrap();
        run.input(Input::event(s(1, 1), "add", json(r#"{"n": 2}"#))).unwrap();
        run.input(Input::event(s(1, 1), "add", json(r#"{"n": 3}"#))).unwrap();
        run.input(Input::event(s(1, 1), "clear", json("null"))).unwrap();
        run.run_until(s(2, 1)).unwrap();
        // The waiting records make the next steps, a millisecond apart, on a demand clock.
        let ts: Vec<String> = run.hashes().iter().map(|h| h.t.text()).collect();
        assert_eq!(ts, ["1/1", "1001/1000", "501/500"]);
        assert_eq!(
            state(&run),
            r#"{"level":0,"log":["add 1","clear","add 2","add 3","clear"],"steps":3}"#
        );
    }
);

bad!(a_last_list_is_the_only_form_that_drops, "decide.event-overflow", {
    let mut run = Run::start(checked(BURST), "b", RunOptions::default()).unwrap();
    for v in 1..=3 {
        run.input(Input::event(s(1, 1), "level", json(&format!(r#"{{"v": {v}}}"#))))
            .unwrap();
    }
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(state(&run), r#"{"level":3,"log":[],"steps":1}"#);
    assert_eq!(run.dropped("level"), 2);
    assert_eq!(run.dropped("edits"), 0);
});

/// A ranged value input: in range is read by `step`; out of range is refused (N012), never
/// clamped, and the run is unchanged (`[port.value]`).
const RANGED: &str = r#"
pub builder B { n: int = 0 }
record S { whole: int = 0, part: f64 = 0.0 }
pub language B {
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B, pick: int in 1...24 = 1, level: f64 in 0...1 = 0.5) {
    st.whole = pick
    st.part = level
  }
}
pub let b = B()
"#;

ok!(a_ranged_value_input_in_range_is_read_by_step, "port.value", {
    let mut run = Run::start(checked(RANGED), "b", RunOptions::default()).unwrap();
    run.input(Input::value(s(1, 1), "pick", json("24"))).unwrap();
    run.input(Input::value(s(1, 1), "level", json("0.25"))).unwrap();
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(state(&run), r#"{"part":0.25,"whole":24}"#);
});

bad!(
    a_ranged_value_input_out_of_range_is_refused_not_clamped,
    "port.value",
    {
        let mut run = Run::start(checked(RANGED), "b", RunOptions::default()).unwrap();
        for (name, v) in [("pick", "25"), ("pick", "0"), ("level", "1.5"), ("level", "-0.1")] {
            let e = run.input(Input::value(s(1, 1), name, json(v))).unwrap_err();
            assert_eq!(e.code, "N012", "{name} {v}: {e:?}");
        }
        assert!(run.log().inputs.is_empty());
        run.run_until(s(2, 1)).unwrap();
        assert_eq!(state(&run), r#"{"part":0,"whole":0}"#, "no step ran");
    }
);

/// A union input with a total of 4 a step, at most 1 `add` and 2 `clear`; `note` has only the total.
const CASE_MAX: &str = r#"
pub builder B { n: int = 0 }
union Edit { add(n: int), clear, note(n: int) }
record S { log: [String] = [String](), batches: [String] = [String]() }
pub language B {
  fn init(p: B) -> S { return S() }
  fn step(st: inout S, p: B, edits: [Edit max 4, add max 1, clear max 2]) {
    st.batches.push("{edits.count}")
    for e in edits {
      match e {
        .add(n) => { st.log.push("add {n}") }
        .clear => { st.log.push("clear") }
        .note(n) => { st.log.push("note {n}") }
      }
    }
  }
}
pub let b = B()
"#;

fn send(run: &mut Run, name: &str, n: Option<i64>) {
    let v = match n {
        Some(n) => format!(r#"{{"n": {n}}}"#),
        None => "null".to_string(),
    };
    run.input(Input::event(s(1, 1), name, json(&v))).unwrap();
}

ok!(
    a_case_at_its_max_holds_back_the_records_after_it_in_order,
    "port.case-max",
    {
        let mut run = Run::start(checked(CASE_MAX), "b", RunOptions::default()).unwrap();
        send(&mut run, "add", Some(1));
        send(&mut run, "clear", None);
        send(&mut run, "add", Some(2));
        send(&mut run, "note", Some(3));
        send(&mut run, "clear", None);
        run.run_until(s(2, 1)).unwrap();
        // The second `add` is past `add max 1`: it waits, and the `note` and `clear` behind it wait too.
        let ts: Vec<String> = run.hashes().iter().map(|h| h.t.text()).collect();
        assert_eq!(ts, ["1/1", "1001/1000"]);
        assert_eq!(
            state(&run),
            r#"{"batches":["2","3"],"log":["add 1","clear","add 2","note 3","clear"]}"#
        );
    }
);

bad!(a_case_max_loses_no_record_across_steps, "port.case-max", {
    let mut run = Run::start(checked(CASE_MAX), "b", RunOptions::default()).unwrap();
    for n in 1..=3 {
        send(&mut run, "add", Some(n));
    }
    for _ in 0..3 {
        send(&mut run, "clear", None);
    }
    send(&mut run, "note", Some(9));
    run.run_until(s(2, 1)).unwrap();
    // add; add; add and two clears (the third waits); clear and note.
    assert_eq!(
        state(&run),
        r#"{"batches":["1","1","3","2"],"log":["add 1","add 2","add 3","clear","clear","clear","note 9"]}"#
    );
    assert_eq!(run.dropped("edits"), 0);
});

bad!(a_case_with_no_max_is_held_only_by_the_total, "port.case-max", {
    let mut run = Run::start(checked(CASE_MAX), "b", RunOptions::default()).unwrap();
    for n in 1..=5 {
        send(&mut run, "note", Some(n));
    }
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(
        state(&run),
        r#"{"batches":["4","1"],"log":["note 1","note 2","note 3","note 4","note 5"]}"#
    );
});
