//! The per-input log scan must not clone the whole log (leaf 3yEShi): `in_force_input` runs on every MIDI event and
//! `preview_in_force` on every slider write, so a CC's cost must not grow with the log's length. The red probe this
//! replaces was `red_probe_a_cc_costs_the_whole_log_clone` in `js_defects_timeline.rs` (that file is owned elsewhere).
//! Whether an up lands asks what the log holds on every key or note up (Nnfj9g), so an up's cost is bounded the same way.

use wb_abi::Event;
use wb_abi::schema::event;
use wb_core::live::Live;

/// The same control deck the timeline probes use: a number Control on MIDI CC 74, a slider over `p.n`.
const CONTROLS: &str = r#"bench 1
use view { Node, Box, View, el, text, slider, bind, col }

record Level { value: f64 in 0...8 = 2.0 }
record State { v: f64 }
pub builder Dev { n: f64 in -2...4 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev, level: [Level max 4]) {
    for l in level { st.v = l.value }
  }
}
pub let dev = Dev().n(0.5)

pub ui Dev {
  control level = .number(step: 0.5, midi: .(cc: 74))
  /// Readout
  /// The last level played.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("level {st.v:.1} n {p.n:.2}")]) }
  /// Tune
  /// A slider over n.
  fn tune(st: State, p: Dev, v: View) -> Box { return col(.(pad: 4.0), [slider(.(on: bind(p.n)))]) }
}
"#;

fn open_controls() -> Live {
    Live::open("dev.bench", CONTROLS).expect("opens").expect("has views")
}

fn ev(kind: u32, value: &str) -> Event {
    Event {
        node: 0,
        target: 0,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: vec![],
    }
}

fn midi(v: u8, t: u32) -> Event {
    ev(event::MIDI, &format!(r#"{{"t": {t}, "bytes": [176, 74, {v}]}}"#))
}

/// 200 CCs' time once the log holds `n` inputs, as an average.
fn cc_cost(live: &mut Live, n: u32, count: u32) -> std::time::Duration {
    let t0 = std::time::Instant::now();
    for k in 0..count {
        live.event(&midi(((k % 2) * 60 + 1) as u8, n + k));
    }
    t0.elapsed() / count
}

/// A CC at a 20k-input log costs no more than a small multiple of a CC at a 2k-input log: the log scans borrow from
/// the tail, so the per-event cost is flat in the log's length. Timing needs release mode; run it with
/// `cargo test -p wb-core --release --test it log_clone_cost -- --ignored --nocapture`.
#[test]
#[ignore = "prerelease"]
fn timed_a_cc_at_20k_inputs_costs_no_more_than_3x_a_cc_at_2k_inputs() {
    let mut live = open_controls();
    live.event(&ev(event::GESTURE, ""));
    let mut n = 0u32;
    while n < 2_000 {
        n += 1;
        live.event(&midi(((n % 126) + 1) as u8, n));
    }
    // alternate the two totals so a warm cache helps both alike
    let small = cc_cost(&mut live, n, 200).min(cc_cost(&mut live, n, 200));
    while n < 20_000 {
        n += 1;
        live.event(&midi(((n % 126) + 1) as u8, n));
    }
    let big = cc_cost(&mut live, n, 200).min(cc_cost(&mut live, n, 200));
    eprintln!("cc at {n} inputs: {small:?} small, {big:?} big");
    assert!(
        big <= small * 3,
        "a CC grew with the log: {big:?} at {n} inputs is more than 3x the {small:?} on the same log"
    );
}

/// Notes on keys A and S and on MIDI from note 60: what the up's cost bound plays.
const NOTES: &str = r#"bench 1
use view { Node, View, el, text }

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record State { held: int }
pub builder Synth { n: f64 in 0...1 = 0.5 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Synth) -> State { return State(held: 0) }
  fn step(st: inout State, p: Synth, notes: [Notes max 8]) {
    for n in notes {
      if n.on { st.held += 1 } else { st.held -= 1 }
    }
  }
}
pub let synth = Synth().n(0.5)

pub ui Synth {
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS], midi: .(channel: 1))
  /// Board
  /// A readout.
  fn board(st: State, p: Synth, v: View) -> Node { return el(.div, .(), [text("held {st.held}")]) }
}
"#;

fn note(on: bool, index: u8, t: u32) -> Event {
    ev(
        event::MIDI,
        &format!(
            r#"{{"t": {t}, "bytes": [{}, {index}, 100]}}"#,
            if on { 144 } else { 128 }
        ),
    )
}

/// `count` ups' time once the log holds `n` inputs, as an average: S's key up (a held place, logged) and a MIDI
/// note-off of a place nothing holds (swallowed), each asking what the log holds.
fn up_cost(live: &mut Live, n: u32, count: u32) -> std::time::Duration {
    let mut spent = std::time::Duration::ZERO;
    for k in 0..count {
        live.event(&ev(event::KEY_DOWN, "KeyS"));
        let t0 = std::time::Instant::now();
        live.event(&ev(event::KEY_UP, "KeyS"));
        live.event(&note(false, 63, n + k));
        spent += t0.elapsed();
    }
    spent / count
}

/// An up at a 20k-input log costs no more than a small multiple of one at a 2k-input log: whether it lands is read
/// from what the log holds, kept as the log grows, never from the whole log (Nnfj9g). Timing needs release mode; run
/// it with `cargo test -p wb-core --release --test it log_clone_cost -- --ignored --nocapture`.
#[test]
#[ignore = "timing: needs release mode, run with --release --ignored --nocapture"]
fn an_up_at_20k_inputs_costs_no_more_than_3x_an_up_at_2k_inputs() {
    let mut live = Live::open("n.bench", NOTES).expect("opens").expect("has views");
    live.show(0);
    live.event(&ev(event::GESTURE, ""));
    let mut n = 0u32;
    let mut grow = |live: &mut Live, to: u32| {
        while n < to {
            n += 1;
            live.event(&note(n % 2 == 1, 60, n));
        }
        n
    };
    let at = grow(&mut live, 2_000);
    let small = up_cost(&mut live, at, 200).min(up_cost(&mut live, at, 200));
    let at = grow(&mut live, 20_000);
    let big = up_cost(&mut live, at, 200).min(up_cost(&mut live, at, 200));
    eprintln!("up at {at} inputs: {small:?} small, {big:?} big");
    assert!(
        big <= small * 3,
        "an up grew with the log: {big:?} at {at} inputs is more than 3x the {small:?} on the same log"
    );
}
