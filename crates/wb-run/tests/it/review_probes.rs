//! Reviewer probes (rev53a) for commit 67323f2e.
use crate::common;
use bench_check::{MemorySources, check};
use common::{json, s};
use wb_run::{Input, Run, RunOptions};

fn prog(port: &str, extra: &str) -> String {
    format!(
        r#"
record Note {{ pitch: int }}
{extra}
pub builder B {{ x: int = 0 }}
record State {{ got: [int] = [int]() }}
pub language B {{
  fn clock(p: B) -> Clock {{ return .tick(seconds: 1.0) }}
  fn init(p: B) -> State {{ return State() }}
  fn step(st: inout State, p: B, notes: {port}) {{
    for n in notes {{ st.got.push(n.pitch) }}
  }}
}}
pub let b = B()
"#
    )
}

fn got(src: &str, n: i64) -> Result<String, String> {
    let text = format!("bench 1\n{src}\n");
    let ck = check("main.bench", &text, &MemorySources::new());
    if !ck.ok() {
        return Err(format!(
            "check: {:?}",
            ck.diagnostics
                .iter()
                .map(|d| d.diagnostic.message.clone())
                .collect::<Vec<_>>()
        ));
    }
    let ck: &'static _ = Box::leak(Box::new(ck));
    let mut run = Run::start(ck, "b", RunOptions::default()).map_err(|e| format!("{e:?}"))?;
    for i in 0..n {
        run.input(Input::event(s(1, 2), "notes", json(&format!(r#"{{"pitch": {i}}}"#))))
            .map_err(|e| format!("{e:?}"))?;
    }
    run.run_until(s(6, 1)).map_err(|e| format!("{e:?}"))?;
    Ok(wb_base::canonical(&run.state_json()))
}

#[test]
fn probe_max_forms() {
    let all = Ok(r#"{"got":[0,1,2,3,4]}"#.to_string());
    let latest = Ok(r#"{"got":[3,4]}"#.to_string());
    for (port, extra, want) in [
        ("[Note max 2]", "", Some(all.clone())),
        ("[Note max N]", "let N: int = 2", Some(all)),
        ("[Note last 2]", "", Some(latest.clone())),
        ("[Note last N]", "let N: int = 2", Some(latest)),
        // Not forms of a limit: the checker refuses them, so no limit is read as 0 by mistake
        // (`max 0` itself is refused as A081: an input that can never queue).
        ("[Note max 0]", "", None),
        ("[Note max 1 + 1]", "", None),
        ("[Note]", "", None),
        ("[Note last N * 1]", "let N: int = 2", None),
    ] {
        let r = got(&prog(port, extra), 5);
        match want {
            Some(w) => assert_eq!(r, w, "{port}"),
            None => assert!(r.as_ref().is_err_and(|e| e.starts_with("check:")), "{port}: {r:?}"),
        }
    }
}

/// Exactly `max` records on a demand clock: one step takes them all and no carry instant follows.
#[test]
fn probe_exactly_max_records_make_one_step_on_demand() {
    let src = r#"
record Note { pitch: int }
pub builder B { x: int = 0 }
record State { got: [int] = [int]() }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, notes: [Note max 2]) {
    for n in notes { st.got.push(n.pitch) }
  }
}
pub let b = B()
"#;
    let ck = common::checked(src);
    for (n, steps) in [(2, 1), (3, 2), (4, 2), (5, 3)] {
        let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
        for i in 0..n {
            run.input(Input::event(s(1, 2), "notes", json(&format!(r#"{{"pitch": {i}}}"#))))
                .unwrap();
        }
        run.run_until(s(10, 1)).unwrap();
        assert_eq!(run.hashes().len(), steps, "{n} records");
        let want: Vec<String> = (0..n).map(|i| i.to_string()).collect();
        assert_eq!(
            wb_base::canonical(&run.state_json()),
            format!(r#"{{"got":[{}]}}"#, want.join(","))
        );
    }
}

/// A value input's default that reads a param is evaluated at each step, so it reads the param's
/// live value (`[param.id]`), not its build-time one (issue dYcFzo).
#[test]
fn a_value_default_reads_the_live_param() {
    let src = r#"
let boost = param(10, in: 0...100)
pub builder B { x: int = 0 }
record State { g: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, gain: int = boost.value) { st.g = gain }
}
pub let b = B()
"#;
    let ck = common::checked(src);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.input(Input::param(s(1, 2), "boost", json("50"))).unwrap();
    run.run_until(s(1, 1)).unwrap();
    assert_eq!(wb_base::canonical(&run.state_json()), r#"{"g":50}"#);
}

/// A default that traps stops the run as a trap in that default (N015), not as a missing value
/// (N023); a value input set by an input does not run its default at all.
#[test]
fn a_trapping_value_default_is_reported_as_itself() {
    let src = r#"
let pick = param(0, in: 0...5)
pub builder B { x: int = 0 }
record State { g: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, gain: int = [7, 8][pick.value]) { st.g = gain }
}
pub let b = B()
"#;
    let ck = common::checked(src);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.run_until(s(1, 1)).unwrap();
    assert_eq!(wb_base::canonical(&run.state_json()), r#"{"g":7}"#);
    run.input(Input::param(s(3, 2), "pick", json("4"))).unwrap();
    let e = run.run_until(s(2, 1)).unwrap_err();
    assert_eq!(e.code, "N015", "{e:?}");
    assert!(e.message.contains("`gain`"), "{}", e.message);
    assert_eq!(e.t, Some(s(2, 1)));
    // Set by an input, the value input never runs its trapping default.
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.input(Input::param(s(0, 1), "pick", json("4"))).unwrap();
    run.input(Input::value(s(0, 1), "gain", json("3"))).unwrap();
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(wb_base::canonical(&run.state_json()), r#"{"g":3}"#);
}

const TICK: &str = r#"
record Note { pitch: int }
union Edit { add(n: int), reset }
pub builder B { x: int = 0 }
record State { got: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, edits: [Edit max 2]) { st.got += 1 }
}
pub let b = B()
"#;

/// A forged record's `T` makes a replay run every tick up to it, however few hashes the record
/// holds: a few bytes of JSON ask for billions of steps.
#[test]
fn probe_replay_stops_at_a_forged_t() {
    let ck = common::checked(TICK);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.run_until(s(1, 1)).unwrap();
    let mut record = run.record();
    record.t = s(200_000, 1); // 800,000 ticks
    let r = wb_run::replay(ck, &record, Default::default()).unwrap();
    assert!(r.diverged.is_some());
    assert!(
        r.run.hashes().len() <= record.hashes.len() + 1,
        "{} steps",
        r.run.hashes().len()
    );
}

#[test]
fn probe_hostile_inputs_are_refused_not_panics() {
    let ck = common::checked(TICK);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    for (name, v) in [
        ("nope", "null"),
        ("add", "5"),
        ("add", r#"{"n": "x"}"#),
        ("add", r#"{"n": 1, "n": 2}"#),
        ("add", r#"[1]"#),
        ("reset", r#"{"n": 1}"#),
        ("edits", r#""reset""#),
        ("edits", r#"{"zzz": {}}"#),
        ("add", r#"{"n": 1e400}"#),
        ("add", r#"{"n": 9223372036854775808}"#),
        ("add", r#"{"n": 1.5}"#),
        ("add", r#"{"n": -0}"#),
    ] {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = wb_base::parse(v).map(|j| run.input(Input::event(s(1, 8), name, j)).map_err(|e| e.code));
        }));
        assert!(r.is_ok(), "{name} {v} panicked");
    }
    run.run_until(s(1, 1)).unwrap();
}

#[test]
fn probe_hostile_records_do_not_panic() {
    let ck = common::checked(TICK);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    run.input(Input::event(s(1, 8), "add", json(r#"{"n": 1}"#))).unwrap();
    run.run_until(s(1, 1)).unwrap();
    let good = run.record().to_json();
    let text = wb_base::canonical(&good);
    for (from, to) in [
        ("\"T\":\"1/8\"", "\"T\":\"-1/8\""),
        ("\"T\":\"1/8\"", "\"T\":\"1/0\""),
        ("\"T\":\"1/8\"", "\"T\":\"99999999999999999999/1\""),
        ("\"T\":\"1/8\"", "\"T\":\"9223372036854775807/9223372036854775806\""),
        ("\"seed\":0", "\"seed\":4294967296"),
        ("\"name\":\"add\"", "\"name\":\"zzz\""),
        ("\"kind\":\"event\"", "\"kind\":\"param\""),
        ("\"kind\":\"event\"", "\"kind\":\"value\""),
        ("\"program\":\"b\"", "\"program\":\"\""),
        ("\"inputs\":[0]", "\"inputs\":[1e300]"),
        ("\"T\":\"1/1\"", "\"T\":\"9223372036854775807/1\""),
    ] {
        assert!(text.contains(from), "{from} not in {text}");
        let bad = text.replacen(from, to, 1);
        let r = std::panic::catch_unwind(|| {
            let Ok(j) = wb_base::parse(&bad) else { return };
            let Ok(rec) = wb_run::RunRecord::from_json(&j) else {
                return;
            };
            if rec.t.as_f64() > 1e6 {
                return; // see red_probe_replay_runs_to_a_forged_t
            }
            let _ = wb_run::replay(ck, &rec, Default::default());
        });
        assert!(r.is_ok(), "{to} panicked");
    }
}

/// Records are delivered once each, in stamp-then-log order, never more than `max` a step, on
/// a demand clock and a tick clock, however the run is chunked and inputs interleave with it.
#[test]
#[ignore = "prerelease"]
fn probe_events_none_lost_in_order_under_chunking() {
    for clock in ["", "fn clock(p: B) -> Clock { return .tick(seconds: 0.1) }"] {
        let src = format!(
            r#"
record Note {{ pitch: int }}
pub builder B {{ x: int = 0 }}
record State {{ got: [int] = [int](), sizes: [int] = [int]() }}
pub language B {{
  {clock}
  fn init(p: B) -> State {{ return State() }}
  fn step(st: inout State, p: B, notes: [Note max 3]) {{
    st.sizes.push(notes.count)
    for n in notes {{ st.got.push(n.pitch) }}
  }}
}}
pub let b = B()
"#
        );
        let ck = common::checked(&src);
        for seed in 0..40u32 {
            let mut g = wb_base::Rng::new(seed);
            let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
            let mut sent: Vec<(i64, i64)> = Vec::new(); // (stamp ms, id)
            let mut now = 0i64;
            let mut id = 0;
            for _ in 0..30 {
                let burst = g.int(0, 7);
                for _ in 0..burst {
                    let stamp = now + g.int(1, 30);
                    let r = run.input(Input::event(
                        wb_run::Seconds::new(stamp, 1000).unwrap(),
                        "notes",
                        json(&format!(r#"{{"pitch": {id}}}"#)),
                    ));
                    if r.is_ok() {
                        sent.push((stamp, id));
                        id += 1;
                    }
                }
                now += g.int(0, 40);
                run.run_until(wb_run::Seconds::new(now, 1000).unwrap()).unwrap();
            }
            run.run_until(s(100, 1)).unwrap();
            let rec = run.record();
            let rep = wb_run::replay(ck, &rec, Default::default()).unwrap();
            assert!(rep.diverged.is_none(), "replay diverged: clock {clock:?} seed {seed}");
            // stamp order, then log order
            sent.sort_by_key(|(t, i)| (*t, *i));
            let want: Vec<String> = sent.iter().map(|(_, i)| i.to_string()).collect();
            let state = run.state_json();
            let got: Vec<String> = state
                .get("got")
                .and_then(|v| v.as_array())
                .unwrap()
                .iter()
                .map(wb_base::canonical)
                .collect();
            assert_eq!(got, want, "clock {clock:?} seed {seed}");
            let max = state
                .get("sizes")
                .and_then(|v| v.as_array())
                .unwrap()
                .iter()
                .filter_map(|v| v.as_f64())
                .fold(0.0, f64::max);
            assert!(max <= 3.0);
        }
    }
}

/// An input value of a ranged type reads from JSON unchecked, so the state holds a number its own
/// type forbids (bench-rt's `json_to_val` checks ranges only for package data files).
#[test]
fn probe_ranged_input_is_range_checked() {
    let src = r#"
type Vol = int in 0...10
record Hit { v: Vol }
pub builder B { x: int = 0 }
record State { got: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, gain: Vol = 1, hits: [Hit max 2]) {
    st.got = gain
    for h in hits { st.got += h.v }
  }
}
pub let b = B()
"#;
    let ck = common::checked(src);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    let a = run.input(Input::value(s(1, 2), "gain", json("99")));
    let b = run.input(Input::event(s(1, 2), "hits", json(r#"{"v": 99}"#)));
    assert!(a.is_err(), "a value input of 99 for 0...10 was accepted");
    assert!(b.is_err(), "an event record of 99 for 0...10 was accepted");
}

const PARAMS: &str = r#"
let MAX: f64 = 10.0
let q = param(1.0, in: 0.0...MAX)
let r = param(1, in: 0...5)
let w = param(1, in: 0...10)
pub builder B { x: int = 0 }
record State { v: f64 = 0.0, rv: int = 0, wv: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.v = q.value
    st.rv = r.value
    st.wv = w.value }
}
pub let b = B()
"#;

#[test]
fn probe_param_range_forms() {
    let ck = common::checked(PARAMS);
    let mut run = Run::start(ck, "b", RunOptions::default()).unwrap();
    let ranges: Vec<_> = run.params().iter().map(|p| (p.name.clone(), p.range)).collect();
    assert_eq!(
        ranges,
        [
            ("q".to_string(), Some((0.0, 10.0))),
            ("r".to_string(), Some((0.0, 5.0))),
            ("w".to_string(), Some((0.0, 10.0)))
        ]
    );
    for (name, v) in [("q", "99"), ("r", "99"), ("w", "99"), ("w", "1e30")] {
        let e = run.input(Input::param(s(1, 1), name, json(v))).expect_err(name);
        assert_eq!(e.code, "N008", "{name}={v}");
    }
    run.input(Input::param(s(1, 1), "q", json("10"))).unwrap();
}

/// A demand Program whose event input has `max 0` could never deliver its records, so the
/// held-back records would make an instant a millisecond later, forever: the checker now refuses
/// the input (A081), so the run never sees it.
#[test]
fn probe_demand_max_zero_is_refused_by_the_checker() {
    let src = r#"
record Note { pitch: int }
pub builder B { x: int = 0 }
record State { got: [int] = [int]() }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, notes: [Note max 0]) {
    for n in notes { st.got.push(n.pitch) }
  }
}
pub let b = B()
"#;
    let text = format!("bench 1\n{src}\n");
    let ck = bench_check::check("main.bench", &text, &MemorySources::new());
    assert!(
        ck.diagnostics.iter().any(|d| d.diagnostic.code == "A081"),
        "{:?}",
        ck.diagnostics
    );
}
