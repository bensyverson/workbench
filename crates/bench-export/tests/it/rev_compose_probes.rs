//! Independent review probes of the composed schedule (commit 6816a3df), held to WorkbenchRun like
//! compose.rs does: four new non-game workbenches (a fan-out, a delayed value wire beside a flooded
//! event wire, a three-part chain, a param-wire feedback), extreme inputs, a long run and the buffer
//! minimum. (Two wires into one input are refused by the checker, S112, so that case cannot arise.)

use crate::compose::{Arg, Kind, Op, PIPE, Rng, build, call, composed, parity, run_c, seed_base, workbench};
use crate::fixtures::Fixture;
use wb_run::composed::Composed;

// ---- the fixtures ----

/// One output fanned out to two readers (event and value wire), the two readers of different bursts
/// and of different set constants: the same Program as two parts with different params.
pub const FAN: &str = r#"bench 1
use workbench { Workbench }
use pipe { Pipe, Mode }
let gain = param(1.0, in: 0.0...100.0)
let a = Pipe().burst(1).gain(gain)
let b = Pipe().gain(gain)
let c = Pipe().burst(3).gain(gain)
pub let fan = Workbench()
  .part(a)
  .part(b)
  .part(c)
  .wire(from: a.out.sent, to: b.in.beats, overflow: .keepLast)
  .rename(a.out.sent.n, b.in.beats.k)
  .set(b.in.beats.mode, Mode.fast)
  .wire(from: a.out.sent, to: c.in.beats, overflow: .keepLast)
  .rename(a.out.sent.n, c.in.beats.k)
  .set(c.in.beats.mode, Mode.slow)
  .wire(from: a.out.level, to: b.in.warm)
  .wire(from: a.out.level, to: c.in.warm)
  .show(.row(items: [(1, a), (1, b), (1, c)]))
"#;

/// A delayed value wire beside a flooded event wire: the value wire's newer value a millisecond late,
/// the event wire under keepFirst dropping what one step cannot take. (Two wires into ONE input are
/// refused by the checker, S112, so that case cannot arise from a checked composition.)
pub const TWIN: &str = r#"bench 1
use workbench { Workbench }
use pipe { Pipe }
let gain = param(1.0, in: 0.0...100.0)
let a = Pipe().gain(gain)
let b = Pipe().gain(gain)
let c = Pipe().gain(gain)
pub let twin = Workbench()
  .part(a)
  .part(b)
  .part(c)
  .wire(from: a.out.level, to: b.in.warm, delay: true)
  .wire(from: a.out.sent, to: c.in.hits, overflow: .keepFirst)
  .show(.row(items: [(1, a), (1, b), (1, c)]))
"#;

/// A chain of three event hops (two mm-to-m conversions, one plain), a value wire, and a param wire
/// whose slider two parts read.
pub const CHAIN: &str = r#"bench 1
use workbench { Workbench }
use pipe { Pipe, Mode }
let gain = param(1.0, in: 0.0...100.0)
let drive = param(1.0, in: 0.0...100.0)
let a = Pipe().gain(gain)
let b = Pipe().gain(gain)
let c = Pipe().gain(drive)
let d = Pipe().gain(gain)
let e = Pipe().gain(drive)
pub let chain = Workbench()
  .part(a)
  .part(b)
  .part(c)
  .part(d)
  .part(e)
  .wire(from: a.out.sent, to: b.in.beats, overflow: .keepLast)
  .rename(a.out.sent.n, b.in.beats.k)
  .set(b.in.beats.mode, Mode.fast)
  .wire(from: b.out.sent, to: c.in.beats, overflow: .keepLast)
  .rename(b.out.sent.n, c.in.beats.k)
  .set(c.in.beats.mode, Mode.slow)
  .wire(from: c.out.sent, to: d.in.hits, overflow: .keepFirst)
  .wire(from: a.out.level, to: e.in.warm)
  .wire(from: d.out.level, to: drive)
  .show(.row(items: [(1, a), (1, b), (1, c), (1, d), (1, e)]))
"#;

/// A param wire whose value outgrows the slider's range: `b` feeds `drive`, which `c` reads; `b`'s
/// level passes 100, so the wire's delivery must be refused at both ends (N008), and the run goes on.
pub const EDGES: &str = r#"bench 1
use workbench { Workbench }
use pipe { Pipe }
let gain = param(1.0, in: 0.0...100.0)
let drive = param(1.0, in: 0.0...100.0)
let five = param(50.0, in: 0.0...100.0)
let a = Pipe().burst(2).gain(gain)
let b = Pipe().gain(five)
let c = Pipe().gain(drive)
pub let edges = Workbench()
  .part(a)
  .part(b)
  .part(c)
  .wire(from: b.out.level, to: drive)
  .wire(from: a.out.level, to: c.in.warm)
  .show(.row(items: [(1, a), (1, b), (1, c)]))
"#;

fn fixture(entry: &str) -> (Fixture, Composed) {
    let mut fix = workbench(entry, &[("pipe", PIPE)]);
    let name = entry
        .split_once("pub let ")
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap();
    let c = composed(&mut fix, name);
    (fix, c)
}

fn built(entry: &str, tag: &str) -> Option<(&'static bench_check::Checked, Composed, crate::compose::Built)> {
    let (mut fix, c) = fixture(entry);
    let b = build(&mut fix, &c, tag, &["-O0"])?;
    Some((fix.ck, c, b))
}

fn poke(part: &str, prefix: &str, n: i64) -> Op {
    call(
        &format!("{prefix}_give_{part}_poke"),
        &format!("{part}.poke"),
        Kind::Event,
        &["n"],
        vec![Arg::I(n)],
    )
}

/// A seeded log of the fixtures' inputs: integer pokes on every part, a slider move, and steps.
fn log_of_probes(prefix: &str, parts: &[&str], seed: u64, len: usize) -> Vec<Op> {
    let mut r = Rng::new(seed);
    let mut script = vec![Op::Step];
    for _ in 0..len {
        match r.below(10) {
            0..=5 => script.push(poke(
                parts[r.below(parts.len() as u64) as usize],
                prefix,
                r.below(12) as i64,
            )),
            6 => script.push(call(
                &format!("{prefix}_adjust_gain"),
                "gain",
                Kind::Slider,
                &[],
                vec![Arg::F(r.unit() * 100.0)],
            )),
            7 => script.push(call(
                &format!("{prefix}_give_a_hits"),
                "a.hits",
                Kind::Event,
                &["n", "w", "on"],
                vec![
                    Arg::I(r.below(6) as i64 - 2),
                    Arg::F(r.unit() * 9.0),
                    Arg::B(r.below(2) == 1),
                ],
            )),
            _ => script.push(Op::Step),
        }
    }
    script.push(Op::Step);
    script.push(Op::Step);
    script
}

// ---- the probes ----

/// A fan-out: one event output and one value output each reach two readers; a trap in the producer
/// stops it, and both readers go on with what they hold.
#[test]
fn fan_out_one_output_reaches_two_readers_and_a_trap_stops_only_the_producer() {
    let Some((ck, c, b)) = built(FAN, "rev-fan") else {
        return;
    };
    let script = vec![
        Op::Step,
        poke("a", "fan", 3),
        Op::Step,
        Op::Step,
        poke("a", "fan", 7),
        poke("b", "fan", 2),
        Op::Step,
        Op::Step,
    ];
    let r = parity(ck, &c, &b, &script, 0, 1 << 24);
    assert_eq!(r.stopped, ["a"], "only the producer stopped");
    // both readers took the record before the trap: b's beats and c's beats each hold one
    for p in ["b", "c"] {
        let st = crate::compose::state_of(&r, p);
        assert_eq!(
            st.get("beats").and_then(|v| v.as_f64()),
            Some(1.0),
            "part {p} took the record: {st:?}"
        );
    }
}

/// A delayed value wire and a flooded event wire under keepFirst: the value arrives a millisecond
/// late and wakes its reader alone; the flood drops what one step cannot take, the same records on
/// both sides.
#[test]
fn a_delayed_value_wire_and_a_flooded_event_wire_agree() {
    let Some((ck, c, b)) = built(TWIN, "rev-twin") else {
        return;
    };
    let mut script = vec![Op::Step];
    for n in [1, 2, 3, 4] {
        script.push(poke("a", "twin", n));
    }
    script.extend([Op::Step, Op::Step, Op::Step, Op::Step, Op::Step]);
    let r = parity(ck, &c, &b, &script, 0, 1 << 24);
    let over = r.overflowed.clone();
    assert!(over.iter().any(|n| *n > 0), "keepFirst dropped records: {over:?}");
    // b, whose only input is the delayed value wire, stepped two milliseconds after the run began:
    // a sent the changed value at 1 ms, so the wire delivered it at 2 ms
    assert!(
        r.instants
            .iter()
            .any(|(ms, parts)| *ms == 2 && parts.iter().any(|p| p == "b")),
        "{:?}",
        r.instants
    );
}

/// A chain of three parts: two mm-to-m conversions along the chain, a value wire, and a param wire
/// into a slider two parts read. Extremes cross the wires: the widest and narrowest ints, and floats
/// at the ends of the range.
#[test]
fn a_chain_of_three_parts_carries_extremes_without_losing_them() {
    let Some((ck, c, b)) = built(CHAIN, "rev-chain") else {
        return;
    };
    let mut script = vec![Op::Step];
    // the ends of the field's own type: Bench's `int` is an i32, and both sides must take its extremes
    for n in [i32::MAX as i64, i32::MIN as i64, 0, 3, -1] {
        script.push(poke("a", "chain", n));
    }
    // extremes on a direct give too: the ends of the f64 range and a subnormal
    for (n, w) in [(1i64, f64::MAX), (-2, -f64::MAX), (0, 5e-324), (3, -5e-324)] {
        script.push(call(
            "chain_give_a_hits",
            "a.hits",
            Kind::Event,
            &["n", "w", "on"],
            vec![Arg::I(n), Arg::F(w), Arg::B(n % 2 == 0)],
        ));
    }
    script.extend((0..4).map(|_| Op::Step));
    let r = parity(ck, &c, &b, &script, 0, 1 << 24);
    assert!(r.stopped.is_empty());
}

/// A slider's acceptance at its extremes: exactly the bounds and a hair past, and -0.0. The parity
/// itself is the acceptance check (C's verdict must equal the oracle's for every move).
#[test]
fn a_slider_takes_its_extremes_and_refuses_what_is_past_them() {
    let Some((ck, c, b)) = built(FAN, "rev-fan-edges") else {
        return;
    };
    let mut script = vec![Op::Step];
    for x in [0.0f64, 100.0, -0.0, 100.0 + f64::from_bits(1), -f64::from_bits(1), 50.0] {
        script.push(call("fan_adjust_gain", "gain", Kind::Slider, &[], vec![Arg::F(x)]));
        script.push(Op::Step);
    }
    let r = parity(ck, &c, &b, &script, 0, 1 << 24);
    assert!(r.stopped.is_empty());
}

/// A param wire whose value passes the slider's range: the delivery is refused (N008) on both sides
/// and the run goes on; if C took what the oracle refuses, `c`'s state would diverge and parity would
/// catch it. `b` is poked every instant, so it keeps stepping and its level keeps growing.
#[test]
fn a_param_wire_that_outgrows_its_slider_is_refused_at_both_ends() {
    let Some((ck, c, b)) = built(EDGES, "rev-edges") else {
        return;
    };
    let mut script = vec![Op::Step];
    for _ in 0..12 {
        script.push(poke("b", "edges", 1));
        script.push(Op::Step);
    }
    let r = parity(ck, &c, &b, &script, 0, 1 << 24);
    assert!(
        !r.notes.is_empty(),
        "the level outgrew the range, so a param delivery was refused: {:?}",
        r.notes
    );
}

/// A long run of the five-part chain, poked every instant so the parts keep stepping, every part's hash
/// at every instant. At 100,000 instants the instant reaches 100 s (whole ms, far from zero for a
/// double). The cost grows superlinearly (measured 2026-12-12: 30,000 instants about 10 s, 100,000
/// about 135 s), so the default suite runs 3,000 and the full run is a prerelease test.
fn a_long_run_of_the_chain(instants: usize, label: &'static str) {
    // on one stack, as `wb` runs: a call made anywhere else starts a thread of its own, and this makes millions
    bench_eval::run_on_stack(bench_eval::NATIVE_STACK_CAP + (64 << 20), move || {
        the_chain_agrees(instants, label);
    });
}

fn the_chain_agrees(instants: usize, label: &str) {
    let Some((ck, c, b)) = built(CHAIN, label) else {
        return;
    };
    let mut script = vec![Op::Step];
    for _ in 0..instants {
        script.push(poke("a", "chain", 1));
        script.push(Op::Step);
    }
    let r = parity(ck, &c, &b, &script, 0, 1 << 24);
    assert!(
        r.instants.len() >= instants - instants / 100,
        "the parts kept stepping: {}",
        r.instants.len()
    );
}

#[test]
fn a_long_run_of_the_chain_agrees() {
    a_long_run_of_the_chain(3_000, "rev-chain-long");
}

#[test]
#[ignore = "prerelease"]
fn a_hundred_thousand_instants_of_the_chain_agree() {
    a_long_run_of_the_chain(100_000, "rev-chain-100k");
}

/// The buffer at exactly the header's minimum opens (the parts' minimums plus the schedule's own);
/// the parts' minimums alone, without the schedule's overhead, refuse.
#[test]
fn the_minimum_buffer_exactly_opens_and_the_parts_alone_refuse() {
    let Some((_, _, b)) = built(FAN, "rev-fan-min") else {
        return;
    };
    let min: usize = b
        .comp
        .header
        .split("_MEMORY_MIN ")
        .nth(1)
        .and_then(|t| t.split('u').next())
        .and_then(|t| t.parse().ok())
        .expect("the minimum");
    assert_eq!(run_c(&b, &[], 0, min).open, 0, "the minimum opens");
    // the parts' own minimums without the schedule's overhead are not enough
    let parts: usize = b.comp.parts.iter().map(|p| p.memory_min as usize).sum();
    assert_eq!(run_c(&b, &[], 0, parts).open, 5, "the parts' minimums alone refuse");
}

/// Seeded logs of the three wire fixtures: pokes, a slider, hits and steps.
#[test]
fn seeded_logs_of_the_new_fixtures_agree() {
    let base = seed_base();
    let cases: [(&str, &str, &str, &[&str]); 3] = [
        (FAN, "rev-fan-log", "fan", &["a", "b", "c"]),
        (TWIN, "rev-twin-log", "twin", &["a", "b", "c"]),
        (CHAIN, "rev-chain-log", "chain", &["a", "b", "c", "d", "e"]),
    ];
    for (entry, tag, prefix, parts) in cases {
        let Some((ck, c, b)) = built(entry, tag) else { continue };
        for k in 0..3u64 {
            parity(
                ck,
                &c,
                &b,
                &log_of_probes(prefix, parts, base + k, 24),
                k as u32,
                1 << 24,
            );
        }
    }
}
