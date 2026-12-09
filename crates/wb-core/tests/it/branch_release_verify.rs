//! biv7So: an independent verifier's probes of the fail-closed release a branch from a scrubbed moment makes (rev78b's
//! F1, 1fb2332f), and of two edges rev78b suspected: the MIDI CC dedupe at the live head, and a lost drag's wake.

use wb_abi::schema::{event, hold_mark};
use wb_abi::{Event, Patch};
use wb_core::live::Live;
use wb_run::Seconds;

fn ev(kind: u32, node: u32, pointer: u32, under: Vec<u32>, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under,
    }
}

fn key(kind: u32, code: &str) -> Event {
    ev(kind, 0, 0, vec![], code)
}

fn at(t: f64) -> Seconds {
    Seconds::from_f64(t).expect("seconds")
}

fn said(patches: &[Patch]) -> Vec<String> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn said_has(patches: &[Patch], text: &str) -> bool {
    said(patches).iter().any(|s| s == text)
}

fn play(live: &mut Live, frames: usize) {
    for _ in 0..frames {
        live.frame(0.05);
    }
}

// ---- a chord's buttons, counted by their edges ------------------------------------------------------------------

/// A Program that reads each record as the state of both buttons and counts what changed: `ra`/`rb` each button's
/// releases, `pb` b's presses, and `lone` the releases of a that came while b was up.
const CHORD: &str = r#"bench 1
use view { Node, View, el, text }

record Pads { a: bool, b: bool }
record State { n: int, wa: bool, wb: bool, ra: int, rb: int, pb: int, lone: int }
pub builder Dev { n: f64 in 0...1 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Dev) -> State { return State(n: 0, wa: false, wb: false, ra: 0, rb: 0, pb: 0, lone: 0) }
  fn step(st: inout State, p: Dev, pads: [Pads max 4]) {
    for l in pads {
      st.n += 1
      if st.wa && !l.a {
        st.ra += 1
        if !l.b { st.lone += 1 }
      }
      if st.wb && !l.b { st.rb += 1 }
      if !st.wb && l.b { st.pb += 1 }
      st.wa = l.a
      st.wb = l.b
    }
  }
}
pub let dev = Dev().n(0.5)

pub ui Dev {
  control pads = .buttons(keys: [[.keyA], [.keyS]])
  /// Readout
  /// The edges taken.
  fn readout(st: State, p: Dev, v: View) -> Node {
    return el(.div, .(), [text("n {st.n} ra {st.ra} rb {st.rb} pb {st.pb} lone {st.lone}")])
  }
}
"#;

/// The main thread's case: a and b held in the kept log, the branch made by the person letting go of a while b stays
/// down, the record {a: false, b: true}. The record is a's release: the branch must not log a record letting go of a
/// before it (an all-up record, then the input, is a's release twice in the log, and a moment with nothing held that
/// the person never made).
#[test]
fn the_up_of_one_button_of_a_held_chord_that_branches_is_that_buttons_only_release() {
    let mut live = Live::open("c.bench", CHORD).expect("opens").expect("views");
    live.show(0);
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    play(&mut live, 4);
    live.event(&key(event::KEY_DOWN, "KeyA"));
    play(&mut live, 4);
    live.event(&key(event::KEY_DOWN, "KeyS"));
    play(&mut live, 10);
    live.seek(at(0.6));
    assert!(live.holds_later());
    let r = live.event(&key(event::KEY_UP, "KeyA"));
    assert!(!live.holds_later(), "the up branched the history");
    let said = said(&r.patches);
    // a goes up once, while b is down; b may be let go of and pressed again (a seek lets go of every hold, the
    // ruling the chord test holds), but a is never let go of on its own record before the person's
    let last = said.iter().rfind(|s| s.starts_with("n ")).cloned().unwrap_or_default();
    assert!(last.contains("ra 1 "), "a released once: {said:?}");
    assert!(last.ends_with("lone 0"), "a was let go of while b was up: {said:?}");
}

// ---- held triggers ----------------------------------------------------------------------------------------------

const HOLD: &str = r#"bench 1
use view { Node, View, el, text, hold }

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record State { held: int, played: int }
pub builder Synth { n: f64 in 0...1 = 0.5 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Synth) -> State { return State(held: 0, played: 0) }
  fn step(st: inout State, p: Synth, notes: [Notes max 8]) {
    for n in notes {
      if n.on { st.held += 1
        st.played += 1 } else { st.held -= 1 }
    }
  }
}
pub let synth = Synth().n(0.5)

pub ui Synth {
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS, .keyD, .keyF])
  /// Board
  /// Four keys and a readout.
  fn board(st: State, p: Synth, v: View) -> Node {
    return el(.div, .(), [
      el(.div, .(key: "a", on: hold(notes, 60)), [text("a")]),
      el(.div, .(key: "s", on: hold(notes, 61)), [text("s")]),
      el(.div, .(key: "r"), [text("held {st.held} played {st.played}")]),
    ])
  }
}
"#;

fn open_hold() -> (Live, Vec<u32>) {
    let mut live = Live::open("h.bench", HOLD).expect("opens").expect("has views");
    let mut keys: Vec<u32> = Vec::new();
    for p in live.show(0) {
        if let Patch::Attr { id, name, .. } = p
            && name == hold_mark::ATTR
            && !keys.contains(&id)
            && keys.len() < 2
        {
            keys.push(id);
        }
    }
    assert_eq!(keys.len(), 2);
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    (live, keys)
}

/// A key pressed in the later history and still down when the person scrubs back before its press: the kept log
/// does not hold it, so its up changes nothing in the kept world. It logs no release (a Program counting
/// `held -= 1` would go to -1) and, like any input that changes nothing, keeps the history (ruling of session 79).
#[test]
fn the_up_of_a_press_only_the_later_history_holds_logs_nothing_and_keeps_the_history() {
    let (mut live, _) = open_hold();
    play(&mut live, 20);
    live.event(&key(event::KEY_DOWN, "KeyA"));
    play(&mut live, 10);
    live.seek(at(0.5));
    assert!(live.holds_later());
    let r = live.event(&key(event::KEY_UP, "KeyA"));
    assert!(live.holds_later(), "an up that changes nothing branched the history");
    let said_up = said(&r.patches);
    assert!(
        !said_up.iter().any(|s| s.contains("held -1")),
        "a release with no press in the log: {said_up:?}"
    );
    // a fresh press of the key is real
    let again = live.event(&key(event::KEY_DOWN, "KeyA"));
    assert!(!live.holds_later());
    assert!(
        said_has(&again.patches, "held 1 played 1"),
        "{:?}",
        said(&again.patches)
    );
}

/// The same press, discarded by another key's branch: A's up, when it comes, has nothing in the log to let go of.
#[test]
fn a_later_up_of_a_press_the_branch_discarded_logs_nothing() {
    let (mut live, _) = open_hold();
    play(&mut live, 20);
    live.event(&key(event::KEY_DOWN, "KeyA"));
    play(&mut live, 10);
    live.seek(at(0.5));
    let down = live.event(&key(event::KEY_DOWN, "KeyS"));
    assert!(!live.holds_later());
    assert!(said_has(&down.patches, "held 1 played 1"), "{:?}", said(&down.patches));
    let up = live.event(&key(event::KEY_UP, "KeyA"));
    assert!(said(&up.patches).is_empty(), "A's up played: {:?}", said(&up.patches));
    let off = live.event(&key(event::KEY_UP, "KeyS"));
    assert!(said_has(&off.patches, "held 0 played 1"), "{:?}", said(&off.patches));
}

/// The discarded press's up comes after the person has played on and scrubbed back again: still nothing to let go
/// of, so it logs nothing and keeps the history the second scrub kept.
#[test]
fn an_up_of_a_discarded_press_after_a_second_scrub_logs_nothing_and_keeps_the_history() {
    let (mut live, _) = open_hold();
    play(&mut live, 20);
    live.event(&key(event::KEY_DOWN, "KeyA"));
    play(&mut live, 10);
    live.seek(at(0.5));
    live.event(&key(event::KEY_DOWN, "KeyS"));
    live.event(&key(event::KEY_UP, "KeyS"));
    play(&mut live, 20);
    live.seek(at(0.75));
    assert!(live.holds_later());
    let up = live.event(&key(event::KEY_UP, "KeyA"));
    assert!(live.holds_later(), "an up that changes nothing branched the history");
    assert!(said(&up.patches).is_empty(), "{:?}", said(&up.patches));
}

/// A place the kept log holds and the discarded part lets go of and presses again, physically down at the branch:
/// the branch releases it once (the kept log's hold), and its one physical up logs nothing more.
#[test]
fn a_place_pressed_in_both_the_kept_log_and_the_discarded_part_is_released_once() {
    let (mut live, _) = open_hold();
    let mut seen: Vec<String> = Vec::new();
    play(&mut live, 10);
    live.event(&key(event::KEY_DOWN, "KeyA"));
    play(&mut live, 10);
    live.event(&key(event::KEY_UP, "KeyA"));
    play(&mut live, 4);
    live.event(&key(event::KEY_DOWN, "KeyA"));
    play(&mut live, 10);
    live.seek(at(0.75));
    assert!(live.holds_later());
    let down = live.event(&key(event::KEY_DOWN, "KeyS"));
    assert!(said_has(&down.patches, "held 1 played 2"), "{:?}", said(&down.patches));
    seen.extend(said(&live.event(&key(event::KEY_UP, "KeyA")).patches));
    seen.extend(said(&live.event(&key(event::KEY_UP, "KeyS")).patches));
    assert!(!seen.iter().any(|s| s.contains("held -")), "{seen:?}");
    let last = seen
        .iter()
        .rfind(|s| s.starts_with("held "))
        .cloned()
        .unwrap_or_default();
    assert_eq!(last, "held 0 played 2", "{seen:?}");
}

/// A place held by a key in the kept log and on the page across a scrub, then pressed by the pointer too (a second
/// holder of one place, which makes no record), then let go of by both: whatever the branch logs, the count never
/// goes below zero and ends at zero once nothing is physically down.
#[test]
fn a_place_held_by_a_key_and_the_pointer_across_a_branch_ends_released_once() {
    let (mut live, keys) = open_hold();
    let mut seen: Vec<String> = Vec::new();
    play(&mut live, 10);
    live.event(&key(event::KEY_DOWN, "KeyA"));
    play(&mut live, 20);
    live.seek(at(1.0));
    seen.extend(said(&live.event(&key(event::KEY_DOWN, "KeyS")).patches));
    seen.extend(said(
        &live
            .event(&ev(event::POINTER_DOWN, keys[0], 2, vec![keys[0]], ""))
            .patches,
    ));
    seen.extend(said(&live.event(&ev(event::POINTER_UP, 0, 2, vec![], "")).patches));
    seen.extend(said(&live.event(&key(event::KEY_UP, "KeyA")).patches));
    seen.extend(said(&live.event(&key(event::KEY_UP, "KeyS")).patches));
    assert!(!seen.iter().any(|s| s.contains("held -")), "{seen:?}");
    let last = seen
        .iter()
        .rfind(|s| s.starts_with("held "))
        .cloned()
        .unwrap_or_default();
    assert!(last.starts_with("held 0 "), "{seen:?}");
}

// ---- the CC dedupe at the live head (rev78b) --------------------------------------------------------------------

const KNOB: &str = r#"bench 1
use view { Node, View, el, text }

record Level { value: f64 in 0...4 = 1.0 }
record State { v: f64 }
pub builder Dev { n: f64 in 0...4 = 1.0 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev, level: [Level max 4]) { for l in level { st.v = l.value } }
}
pub let dev = Dev().n(1.0)

pub ui Dev {
  control level = .number(to: (p) => p.n, step: 0.25, midi: .(cc: 74))
  /// Readout
  /// The param.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("n {p.n:.2} v {st.v:.2}")]) }
}
"#;

fn cc(v: u8, t: u32) -> Event {
    ev(
        event::MIDI,
        0,
        0,
        vec![],
        &format!(r#"{{"t": {t}, "bytes": [176, 74, {v}]}}"#),
    )
}

/// Frames until the device gesture ends.
fn settle(live: &mut Live) {
    for _ in 0..200 {
        if !live.tick().wake {
            return;
        }
    }
    panic!("the gesture never ended");
}

/// A knob moved to 64, the param then typed back elsewhere, and the knob sent 64 again at the live head: the param in
/// force differs from what the knob says, so the CC changes it and must land.
#[test]
fn a_cc_at_the_live_head_resent_after_the_param_was_edited_elsewhere_lands() {
    let mut live = Live::open("k.bench", KNOB).expect("opens").expect("views");
    live.show(0);
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    live.event(&cc(64, 10));
    settle(&mut live);
    assert!(live.in_force().contains(".n(2.0)"), "{}", live.in_force());
    let typed = live.in_force().replace(".n(2.0)", ".n(1.0)");
    live.retext(&typed).expect("taken in place");
    assert!(live.in_force().contains(".n(1.0)"));
    play(&mut live, 4);
    live.event(&cc(64, 900));
    settle(&mut live);
    assert!(
        live.in_force().contains(".n(2.0)"),
        "the knob's resend was dropped: {}",
        live.in_force()
    );
}

/// The other half of the rule: a knob resent at the value in force at a scrubbed moment changes nothing, so it keeps
/// the history the scrub kept, for a `to:` Control as for one that plays an input (MpA3eC).
#[test]
fn a_to_controls_cc_resent_at_the_value_in_force_at_a_scrubbed_moment_keeps_the_history() {
    let mut live = Live::open("k.bench", KNOB).expect("opens").expect("views");
    live.show(0);
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    live.event(&cc(64, 10));
    settle(&mut live);
    assert!(live.in_force().contains(".n(2.0)"), "{}", live.in_force());
    play(&mut live, 20);
    let top = live.timeline().expect("a timeline").top;
    live.seek(at(top - 0.5));
    assert!(live.holds_later());
    assert!(live.in_force().contains(".n(2.0)"), "{}", live.in_force());
    live.event(&cc(64, 2000));
    settle(&mut live);
    assert!(
        live.holds_later(),
        "a knob resent at the value in force discarded the history"
    );
}

// ---- a lost drag's wake (rev78b) --------------------------------------------------------------------------------

const PANEL: &str = r#"bench 1
use view { Box, View, col, slider, bind, button, send }

record Pick { node: int in 0...9 }
record State { n: int }
pub builder Dev { a: f64 in 0...10 = 1.0 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(n: 0) }
  fn step(st: inout State, p: Dev, pick: [Pick max 4]) { for k in pick { st.n += 1 } }
}
pub let dev = Dev().a(1.0)

pub ui Dev {
  control pick = .record
  /// Twin
  /// Once a pick is taken, a second slider of a appears above the first.
  fn twin(st: State, p: Dev, v: View) -> Box {
    if st.n > 0 {
      return col(.(pad: 8.0), [button("go", .(on: send(pick, Pick(node: 1)))), slider(.(on: bind(p.a))), slider(.(on: bind(p.a)))])
    }
    return col(.(pad: 8.0), [button("go", .(on: send(pick, Pick(node: 1)))), slider(.(on: bind(p.a)))])
  }
}
"#;

/// The panel shown and measured: its button's node and its range's.
fn panel(live: &mut Live) -> (u32, u32) {
    let i = live.views().iter().position(|v| v.name == "twin").expect("twin");
    let mut out = live.show(i);
    out.extend(live.resize(300.0, 200.0));
    while let Some(wb_abi::Request::Measure { bytes, .. }) = live.take_request() {
        let job = wb_abi::MeasureJob::decode(&bytes).expect("a job");
        let answer = wb_abi::MeasureAnswer {
            job: job.job,
            widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 6.0).collect(),
        };
        out.extend(live.measured(&answer.encode()).expect("readable"));
    }
    let range = out
        .iter()
        .rev()
        .find_map(|p| match p {
            Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .expect("a range");
    let button = out
        .iter()
        .find_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::ACTIVATE => Some(*id),
            _ => None,
        })
        .expect("a button");
    (button, range)
}

/// A slider mid-drag (its preview waiting for a frame), then a press on the panel whose redraw loses the drag: the
/// event takes the drag's preview back. Whatever the reply says of frames, a frame after it must find nothing owed
/// (a wake the press asked for and the lost drag cleared would leave work a frame should do).
#[test]
fn a_press_that_loses_a_drag_leaves_no_frame_work_its_reply_did_not_ask_for() {
    let mut live = Live::open("p.bench", PANEL).expect("opens").expect("views");
    let (button, range) = panel(&mut live);
    let before = live.in_force();
    live.event(&ev(event::POINTER_DOWN, range, 1, vec![range], ""));
    live.event(&ev(event::INPUT, range, 1, vec![], "7"));
    assert!(live.in_force().contains(".a(7"), "the drag's preview is in force");
    live.event(&ev(event::POINTER_DOWN, button, 2, vec![button], ""));
    let r = live.event(&ev(event::ACTIVATE, button, 2, vec![button], ""));
    assert_eq!(live.in_force(), before, "the lost drag's preview is taken back");
    if !r.wake {
        let next = live.tick();
        assert!(
            next.commit.is_none() && next.patches.is_empty() && !next.wake,
            "a frame had work the reply's wake did not ask for: {next:?}"
        );
    }
}
