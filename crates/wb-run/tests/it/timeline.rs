//! The timeline (the retired JS run module's README, "Checkpoints", "The later history", "A demand part's wake test
//! survives a rewind"): checkpoints, a rewind to an instant, the later history a rewind keeps, and
//! the invariant that a rewind followed by the same inputs reaches the same state hashes.

use crate::common;
use common::{checked, json, s};
use wb_run::{EngineKind, Input, InputKind, Later, Run, RunError, RunOptions, Seconds, replay};
use wb_sweep::Sweep;

/// A Program with an event input (a union), a value input with a default, a param, `Time`, `Rng`
/// and an event output. A `level` of 3 traps (an index past the list), so a run can stop.
fn program(clock: &str) -> String {
    format!(
        r#"
record Note {{ pitch: int }}
union Edit {{ add(n: int), reset }}
let boost = param(10, in: 0...100)
pub builder B {{ x: int = 0 }}
record State {{ total: int = 0, steps: int = 0, now: f64 = 0.0, r: f64 = 0.0 }}
pub language B {{
  {clock}
  fn init(p: B) -> State {{ return State() }}
  fn step(st: inout State, p: B, edits: [Edit max 2], level: int = 1, t: Time, rng: inout Rng, sent: inout [Note max 2]) {{
    st.steps += 1
    st.now = t.now
    st.r = rng.next()
    st.total += [0, 1, 2][level]
    for e in edits {{
      match e {{
        .add(n) => {{
          st.total += n * level + boost.value
          sent.push(Note(pitch: n))
        }}
        .reset => {{ st.total = 0 }}
      }}
    }}
  }}
}}
pub let b = B()
"#
    )
}

const TICK: &str = "fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }";
const FAST_TICK: &str = "fn clock(p: B) -> Clock { return .tick(seconds: 0.05) }";

fn start(src: &str, every: Seconds) -> Run<'static> {
    start_on(src, every, EngineKind::Tree)
}

/// A run on `engine`, which must not have fallen back.
fn start_on(src: &str, every: Seconds, engine: EngineKind) -> Run<'static> {
    let run = Run::start(
        checked(src),
        "b",
        RunOptions {
            checkpoint_every: every,
            engine,
            ..RunOptions::default()
        },
    )
    .unwrap();
    assert_eq!(run.engine().used, engine, "{:?}", run.engine().reason);
    run
}

/// Each instant that stepped, with its hash.
fn th(hashes: &[wb_run::StepHash]) -> Vec<(Seconds, [u8; 32])> {
    hashes
        .iter()
        .map(|h| (h.t, h.hash.expect("hashed every step")))
        .collect()
}

fn boost(run: &Run) -> String {
    run.param_value("boost").map(|v| v.show()).unwrap_or_default()
}

fn state(run: &Run) -> String {
    wb_base::canonical(&run.state_json())
}

fn add(t: Seconds, n: i64) -> Input {
    Input::event(t, "add", json(&format!(r#"{{"n": {n}}}"#)))
}

/// A tick run with an add at 1/2, a param at 1, a level at 3/2 and an add at 5/2, run to 3.
fn ticked(every: Seconds) -> Run<'static> {
    let mut run = start(&program(TICK), every);
    run.input(add(s(1, 2), 2)).unwrap();
    run.input(Input::param(s(1, 1), "boost", json("50"))).unwrap();
    run.input(Input::value(s(3, 2), "level", json("2"))).unwrap();
    run.input(add(s(5, 2), 3)).unwrap();
    run.run_until(s(3, 1)).unwrap();
    run
}

#[test]
fn a_checkpoint_is_taken_at_the_start_and_every_interval_of_instants() {
    let run = ticked(s(1, 1));
    assert_eq!(
        run.checkpoints(),
        [None, Some(s(0, 1)), Some(s(1, 1)), Some(s(2, 1)), Some(s(3, 1))]
    );
    // An interval of 0 takes one at every instant.
    let run = ticked(Seconds::ZERO);
    assert_eq!(run.checkpoints().len(), 1 + 13);
}

#[test]
fn a_rewind_restores_what_a_straight_run_to_that_instant_has() {
    let mut run = ticked(s(1, 1));
    let emitted_before = run.emitted().len();
    run.rewind(s(5, 4), Later::Drop).unwrap();
    let mut straight = start(&program(TICK), s(1, 1));
    straight.input(add(s(1, 2), 2)).unwrap();
    straight.input(Input::param(s(1, 1), "boost", json("50"))).unwrap();
    straight.run_until(s(5, 4)).unwrap();
    assert_eq!(run.t(), s(5, 4));
    assert_eq!(state(&run), state(&straight));
    assert_eq!(th(run.hashes()), th(straight.hashes()));
    assert_eq!(run.emitted().len(), straight.emitted().len());
    assert!(run.emitted().len() < emitted_before);
    assert_eq!(boost(&run), boost(&straight));
    assert_eq!(run.checkpoints(), [None, Some(s(0, 1)), Some(s(1, 1))]);
    assert_eq!(run.log(), straight.log(), "the inputs after the target are dropped");
    assert_eq!(run.later(), None);
    // The restored run takes an input after its last instant, though the run had passed it.
    run.input(Input::value(s(4, 3), "level", json("0"))).unwrap();
    assert_eq!(run.input(add(s(5, 4), 1)).unwrap_err().code, "N021");
}

#[test]
fn a_rewind_takes_a_param_back_to_its_value_then() {
    let mut run = ticked(s(1, 1));
    let built = boost(&start(&program(TICK), s(1, 1)));
    assert_ne!(boost(&run), built);
    run.rewind(s(1, 2), Later::Drop).unwrap();
    assert_eq!(boost(&run), built);
}

#[test]
fn the_same_inputs_after_a_rewind_reach_the_same_hashes() {
    let straight = ticked(s(1, 1));
    for every in [Seconds::ZERO, s(1, 2), s(1, 1), s(10, 1)] {
        let mut run = ticked(every);
        run.rewind(s(3, 4), Later::Drop).unwrap();
        run.input(Input::param(s(1, 1), "boost", json("50"))).unwrap();
        run.input(Input::value(s(3, 2), "level", json("2"))).unwrap();
        run.input(add(s(5, 2), 3)).unwrap();
        run.run_until(s(3, 1)).unwrap();
        assert_eq!(th(run.hashes()), th(straight.hashes()), "every {}", every.text());
        assert_eq!(state(&run), state(&straight));
        assert!(
            replay(run_ck(), &run.record(), Default::default())
                .unwrap()
                .diverged
                .is_none()
        );
    }
}

fn run_ck() -> &'static bench_check::Checked {
    checked(&program(TICK))
}

#[test]
fn a_rewind_takes_a_stop_back_and_a_rewind_past_it_stops_again() {
    let mut run = start(&program(TICK), s(1, 1));
    run.input(Input::value(s(3, 2), "level", json("3"))).unwrap();
    let e = run.run_until(s(3, 1)).unwrap_err();
    assert_eq!((e.code, e.t), ("N015", Some(s(3, 2))));
    run.rewind(s(5, 4), Later::Drop).unwrap();
    assert!(run.stopped().is_none());
    assert_eq!(
        run.next_instant(),
        Some(s(3, 2)),
        "the input before the stop is dropped"
    );
    let mut run = start(&program(TICK), s(1, 1));
    run.input(Input::value(s(3, 2), "level", json("3"))).unwrap();
    let _ = run.run_until(s(3, 1));
    let again: RunError = run.rewind(s(2, 1), Later::Drop).unwrap_err();
    assert_eq!((again.code, again.t), ("N015", Some(s(3, 2))));
    assert_eq!(run.stopped().and_then(|e| e.t), Some(s(3, 2)));
}

#[test]
fn a_kept_later_history_plays_again_as_the_run_moves_forward() {
    let straight = ticked(s(1, 1));
    let mut run = ticked(s(1, 1));
    run.rewind(s(3, 4), Later::Keep).unwrap();
    assert_eq!(run.later(), Some(s(3, 1)));
    assert!(
        run.log().inputs.iter().all(|i| i.t <= s(3, 4)),
        "what is held is not in the log"
    );
    assert!(
        replay(run_ck(), &run.record(), Default::default())
            .unwrap()
            .diverged
            .is_none(),
        "a record taken inside the history replays"
    );
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(run.later(), Some(s(3, 1)));
    run.run_until(s(3, 1)).unwrap();
    assert_eq!(run.later(), None);
    assert_eq!(th(run.hashes()), th(straight.hashes()));
    assert_eq!(run.log(), straight.log());
}

#[test]
fn a_step_plays_the_held_history_on_a_demand_clock() {
    let mut run = start(&program(""), s(1, 1));
    run.input(add(s(1, 2), 2)).unwrap();
    run.input(add(s(3, 2), 4)).unwrap();
    run.input(Input::param(s(2, 1), "boost", json("30"))).unwrap();
    run.run_until(s(3, 1)).unwrap();
    let straight = th(run.hashes());
    run.rewind(s(1, 1), Later::Keep).unwrap();
    assert_eq!(run.next_instant(), None, "next_instant reads none of what is held");
    assert_eq!(run.step().unwrap(), Some(s(3, 2)));
    assert_eq!(run.step().unwrap(), Some(s(2, 1)));
    assert_eq!(run.step().unwrap(), None);
    assert_eq!(th(run.hashes()), straight);
    assert_eq!(
        run.later(),
        Some(s(3, 1)),
        "the history lasts to the T the run had reached"
    );
    run.run_until(s(3, 1)).unwrap();
    assert_eq!(run.later(), None);
}

/// What a branch from a scrubbed moment would discard: the held inputs, in order, and none once dropped.
#[test]
fn later_inputs_are_the_held_history_in_order_and_none_once_dropped() {
    let straight = ticked(s(1, 1));
    let mut run = ticked(s(1, 1));
    run.rewind(s(3, 4), Later::Keep).unwrap();
    let held: Vec<Input> = straight.log().inputs.into_iter().filter(|i| i.t > s(3, 4)).collect();
    assert!(!held.is_empty());
    assert_eq!(run.later_inputs(), held);
    run.drop_later();
    assert!(run.later_inputs().is_empty());
}

#[test]
fn drop_later_discards_the_history_and_a_dropping_rewind_does_too() {
    let mut run = ticked(s(1, 1));
    run.rewind(s(3, 4), Later::Keep).unwrap();
    run.drop_later();
    assert_eq!(run.later(), None);
    run.run_until(s(3, 1)).unwrap();
    assert!(run.log().inputs.iter().all(|i| i.t <= s(3, 4)));
    let mut run = ticked(s(1, 1));
    run.rewind(s(2, 1), Later::Keep).unwrap();
    run.rewind(s(1, 1), Later::Drop).unwrap();
    assert_eq!(run.later(), None);
    run.run_until(s(3, 1)).unwrap();
    assert!(run.log().inputs.iter().all(|i| i.t <= s(1, 1)));
}

#[test]
fn a_keeping_rewind_with_nothing_to_go_back_over_leaves_what_waits_in_the_log() {
    let mut run = ticked(s(1, 1));
    run.input(add(s(4, 1), 1)).unwrap();
    run.rewind(s(3, 1), Later::Keep).unwrap();
    assert_eq!(run.later(), None);
    assert_eq!(run.log().inputs.len(), 5);
}

/// `[lang.clock]`'s demand wake test reads what the inputs were at the last step, and a rewind
/// restores it: a value input set again to the value it had wakes nothing, after a rewind too.
#[test]
fn the_demand_wake_test_survives_a_rewind() {
    let script = |run: &mut Run| {
        run.input(Input::value(s(1, 1), "level", json("2"))).unwrap();
        run.input(Input::value(s(2, 1), "level", json("2"))).unwrap();
        run.input(Input::value(s(3, 1), "level", json("0"))).unwrap();
        run.input(Input::param(s(4, 1), "boost", json("10"))).unwrap();
    };
    let mut straight = start(&program(""), Seconds::ZERO);
    script(&mut straight);
    straight.run_until(s(5, 1)).unwrap();
    let ts: Vec<String> = straight.hashes().iter().map(|h| h.t.text()).collect();
    assert_eq!(
        ts,
        ["1/1", "3/1", "4/1"],
        "the same value at 2 wakes nothing; a param input does"
    );
    for back in [s(1, 1), s(2, 1), s(5, 2), s(3, 1)] {
        let mut run = start(&program(""), Seconds::ZERO);
        script(&mut run);
        run.run_until(s(5, 1)).unwrap();
        run.rewind(back, Later::Keep).unwrap();
        run.run_until(s(5, 1)).unwrap();
        assert_eq!(th(run.hashes()), th(straight.hashes()), "back to {}", back.text());
    }
}

// The seeded property: random logs, random rewinds, hash equality.

enum Op {
    In(Input),
    Until(Seconds),
    Step,
}

fn ms(n: i64) -> Seconds {
    Seconds::new(n, 1000).unwrap()
}

/// A random script of inputs, chunked runs and single steps. A `level` of 3, which traps, is rare.
fn script(seed: u32, rounds: usize) -> Vec<Op> {
    let mut g = wb_base::Rng::new(seed);
    let mut ops = Vec::new();
    let mut now = 0;
    for _ in 0..rounds {
        for _ in 0..g.int(0, 3) {
            let t = ms(now + g.int(0, 120));
            let input = match g.int(0, 9) {
                0..=3 => add(t, g.int(0, 9)),
                4 => Input::event(t, "reset", json("null")),
                5..=6 => {
                    let level = if g.chance(0.04) { 3 } else { g.int(0, 2) };
                    Input::value(t, "level", json(&level.to_string()))
                }
                _ => Input::param(t, "boost", json(&g.int(0, 100).to_string())),
            };
            ops.push(Op::In(input));
        }
        if g.chance(0.2) {
            ops.push(Op::Step);
        } else {
            now += g.int(0, 90);
            ops.push(Op::Until(ms(now)));
        }
    }
    ops
}

/// Plays a script; refused inputs (N021) and a stop are part of the run.
fn play(run: &mut Run, ops: &[Op]) {
    for op in ops {
        match op {
            Op::In(i) => {
                let _ = run.input(i.clone());
            }
            Op::Until(t) => {
                let _ = run.run_until(*t);
            }
            Op::Step => {
                let _ = run.step();
            }
        }
    }
}

fn whole_ms(t: Seconds) -> i64 {
    (t.as_f64() * 1000.0).round() as i64
}

fn replays(src: &str, run: &Run, what: &str, engine: EngineKind) {
    let options = RunOptions {
        engine,
        ..RunOptions::default()
    };
    let r = replay(checked(src), &run.record(), options).unwrap();
    assert!(r.diverged.is_none(), "{what}: {:?}", r.diverged);
}

/// One seed: a straight run; a dropping rewind and the dropped inputs again; a keeping rewind run
/// forward in chunks; then a chain of random rewinds, inputs and runs, each record replaying.
fn rewinds_reach_the_original(src: &str, seed: u32, rounds: usize, engine: EngineKind) {
    let mut g = wb_base::Rng::new(seed ^ 0x5eed);
    let every = *g.pick(&[Seconds::ZERO, ms(50), ms(250), s(1, 1)]);
    let ops = script(seed, rounds);
    let mut a = start_on(src, every, engine);
    play(&mut a, &ops);
    let end = a.t();
    let target = ms(g.int(0, whole_ms(end)));
    let what = format!("seed {seed}, back to {}", target.text());

    // Drop: the same inputs again reach the same hashes.
    let mut b = start_on(src, every, engine);
    play(&mut b, &ops);
    let back = b.rewind(target, Later::Drop);
    let before: Vec<_> = th(a.hashes()).into_iter().filter(|(t, _)| *t <= target).collect();
    assert_eq!(th(b.hashes()), before, "{what}: drop");
    match a.stopped().and_then(|e| e.t) {
        Some(at) if at <= target => assert_eq!(back.unwrap_err().t, Some(at), "{what}"),
        _ => assert!(back.is_ok(), "{what}: {back:?}"),
    }
    let mut straight = start_on(src, every, engine);
    for i in a.log().inputs.iter().filter(|i| i.t <= target) {
        straight.input(i.clone()).unwrap();
    }
    let _ = straight.run_until(target);
    assert_eq!(state(&b), state(&straight), "{what}: the state at the target");
    replays(src, &b, &what, engine);
    for i in a.log().inputs.iter().filter(|i| i.t > target) {
        b.input(i.clone()).unwrap();
    }
    let _ = b.run_until(end);
    assert_eq!(th(b.hashes()), th(a.hashes()), "{what}: the same inputs again");
    assert_eq!(b.stopped().and_then(|e| e.t), a.stopped().and_then(|e| e.t), "{what}");
    replays(src, &b, &what, engine);

    // Keep: running forward plays the history again.
    let mut k = start_on(src, every, engine);
    play(&mut k, &ops);
    let _ = k.rewind(target, Later::Keep);
    replays(src, &k, &what, engine);
    let mut at = whole_ms(target);
    while at < whole_ms(end) {
        at = (at + g.int(1, 200)).min(whole_ms(end));
        let _ = k.run_until(ms(at));
    }
    assert_eq!(th(k.hashes()), th(a.hashes()), "{what}: keep");
    assert_eq!(k.later(), None, "{what}");
    let sorted = |run: &Run| {
        let mut xs: Vec<String> = run
            .log()
            .inputs
            .iter()
            .map(|i| format!("{}{:?}", i.t.text(), i))
            .collect();
        xs.sort();
        xs
    };
    assert_eq!(sorted(&k), sorted(&a), "{what}: the log is what it was");

    // A chain of rewinds, kept or dropped, with new inputs between: every record replays.
    let mut c = start_on(src, every, engine);
    play(&mut c, &ops);
    for _ in 0..4 {
        let to = ms(g.int(0, whole_ms(c.t())));
        let later = if g.chance(0.5) { Later::Keep } else { Later::Drop };
        let _ = c.rewind(to, later);
        replays(src, &c, &what, engine);
        if g.chance(0.5) {
            let t = ms(whole_ms(c.t()) + g.int(1, 80));
            let kind = if g.chance(0.5) {
                InputKind::Event
            } else {
                InputKind::Param
            };
            let _ = match kind {
                InputKind::Event => c.input(add(t, g.int(0, 9))),
                _ => c.input(Input::param(t, "boost", json(&g.int(0, 100).to_string()))),
            };
        }
        if g.chance(0.3) {
            c.drop_later();
        }
        let _ = c.run_until(ms(whole_ms(c.t()) + g.int(0, 300)));
        replays(src, &c, &what, engine);
    }
}

#[test]
fn seeded_rewinds_reach_the_original_hashes() {
    for (clock, seeds) in [("", 0..30u32), (FAST_TICK, 0..20u32)] {
        let src = program(clock);
        for seed in seeds {
            rewinds_reach_the_original(&src, seed, 12, EngineKind::Tree);
        }
    }
}

#[test]
fn seeded_rewinds_reach_the_original_hashes_on_the_ir_interpreter() {
    for (clock, seeds) in [("", 0..30u32), (FAST_TICK, 0..20u32)] {
        let src = program(clock);
        for seed in seeds {
            rewinds_reach_the_original(&src, seed, 12, EngineKind::Ir);
        }
    }
}

#[test]
#[ignore = "prerelease"]
fn seeded_rewinds_reach_the_original_hashes_long() {
    // Seeds 0..600 and 0..300 in full; else both ends of each and a seeded sample of the rest (a seed is a script).
    let sweep = Sweep::new();
    for (clock, last, sample) in [("", 599, 38), (FAST_TICK, 299, 18), (TICK, 299, 18)] {
        let src = program(clock);
        for seed in sweep.ints(0, last, &[], sample) {
            let seed = seed as u32;
            rewinds_reach_the_original(&src, seed, 40, EngineKind::Tree);
            rewinds_reach_the_original(&src, seed, 40, EngineKind::Ir);
        }
    }
}
