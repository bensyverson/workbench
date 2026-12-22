//! Probes from the review of 2aa66114: what a replay lets through for an input stamped at or after a rebuild.
//! A forged record is made self-consistent by replaying it once and taking the replay's own record, so the hash
//! comparison cannot be what refuses it.

use bench_check::MemorySources;
use wb_base::Value;
use wb_run::{Input, InputKind, RunOptions, Seconds, Source};

fn text(hi: i64) -> String {
    format!(
        "bench 1
pub builder B {{ g: Param<f64> }}
record Note {{ n: int }}
record State {{ n: f64 = 0.0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: B) -> State {{ return State() }}
  fn step(st: inout State, p: B, hit: [Note max 4]) {{ st.n += p.g.value }}
}}
let g = param(1.0, in: 0.0...{hi}.0)
pub let b = B().g(g)
"
    )
}

fn ms(n: i64) -> Seconds {
    Seconds::new(n, 1000).unwrap()
}

fn json(s: &str) -> Value {
    wb_base::parse(s).unwrap()
}

/// Replays a record of a run that rebuilt at 500 ms with `forged` added to its log, then replays the replay's own record.
/// Returns whether that second replay was refused or noted or diverged (it should be, for a forged input).
fn second_replay_objects(forged: Input) -> bool {
    let provider: &'static MemorySources = Box::leak(Box::new(MemorySources::new()));
    let first: &'static str = Box::leak(text(100).into_boxed_str());
    let src = Source::new(provider, "main.bench", first);
    let mut run = wb_run::Run::start_source(&src, "b", RunOptions::default()).expect("starts");
    run.run_until(ms(500)).expect("runs");
    run.rebuild_now(&text(200)).expect("takes it");
    run.run_until(ms(1500)).expect("runs");
    let mut rec = run.record();
    rec.log.inputs.push(forged);
    let Ok(once) = wb_run::replay_source(&src, &rec, RunOptions::default()) else {
        return true;
    };
    let consistent = once.run.record();
    match wb_run::replay_source(&src, &consistent, RunOptions::default()) {
        Err(_) => true,
        Ok(r) => r.diverged.is_some() || !r.run.notes().is_empty(),
    }
}

#[test]
fn a_forged_input_for_no_control_is_dropped_with_a_note() {
    assert!(second_replay_objects(Input::event(ms(1000), "nope", json("{\"n\":1}"))));
}

#[test]
fn red_probe_a_forged_frame_in_a_ticking_run_is_not_silent() {
    assert!(second_replay_objects(Input {
        t: ms(1000),
        kind: InputKind::Frame,
        name: String::new(),
        payload: wb_run::Payload::Value(json("null")),
        phase: wb_run::Phase::Commit,
        replayed: Vec::new(),
        told: Default::default(),
    }));
}
