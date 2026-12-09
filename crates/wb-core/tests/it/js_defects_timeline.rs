//! Probes of leaf 34EPQi on the page core: the JS page's timeline defects that live in `Live` (T5NWVB, VrH6J1, MpA3eC,
//! a0NfC9), asked of the Rust page. A passing one stays as a regression test; a red one is `red_probe_*` and ignored.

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

fn at(t: f64) -> Seconds {
    Seconds::from_f64(t).expect("seconds")
}

fn said(patches: &[Patch]) -> Vec<&str> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn play(live: &mut Live, frames: usize) {
    for _ in 0..frames {
        live.frame(0.05);
    }
}

// ---- held triggers (T5NWVB) -------------------------------------------------------------------------------------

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
      el(.div, .(key: "d", on: hold(notes, 62)), [text("d")]),
      el(.div, .(key: "f", on: hold(notes, 63)), [text("f")]),
      el(.div, .(key: "r"), [text("held {st.held} played {st.played}")]),
    ])
  }
}
"#;

fn open_hold() -> (Live, Vec<u32>) {
    let mut live = Live::open("h.bench", HOLD).expect("opens").expect("has views");
    let keys: Vec<u32> = live
        .show(0)
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, .. } if name == hold_mark::ATTR => Some(*id),
            _ => None,
        })
        .take(4)
        .collect();
    assert_eq!(keys.len(), 4);
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    (live, keys)
}

/// T5NWVB: press at 0.5, release at 1.5, scrub to 1 (the note is on there), then a new press branches the history: the
/// release is discarded with it, and the note the page let go of must not stay on for good.
#[test]
fn a_release_discarded_with_the_later_history_does_not_leave_a_note_held() {
    let (mut live, keys) = open_hold();
    play(&mut live, 10);
    live.event(&ev(event::POINTER_DOWN, keys[0], 1, vec![keys[0]], ""));
    play(&mut live, 20);
    live.event(&ev(event::POINTER_UP, 0, 1, vec![], ""));
    play(&mut live, 10);
    live.seek(at(1.0));
    assert!(live.holds_later());
    let down = live.event(&ev(event::POINTER_DOWN, keys[1], 2, vec![keys[1]], ""));
    assert!(!live.holds_later(), "the press branched the history");
    assert!(
        said(&down.patches).contains(&"held 1 played 2"),
        "the first key was let go of and its release is gone: {:?}",
        said(&down.patches)
    );
}

// ---- a bound slider's preview (VrH6J1) and edits that change nothing (a0NfC9) ------------------------------------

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

fn slider_of(live: &mut Live) -> u32 {
    let i = live.views().iter().position(|v| v.name == "tune").expect("tune");
    let mut out = live.show(i);
    out.extend(live.resize(300.0, 100.0));
    while let Some(wb_abi::Request::Measure { bytes, .. }) = live.take_request() {
        let job = wb_abi::MeasureJob::decode(&bytes).expect("a job");
        let answer = wb_abi::MeasureAnswer {
            job: job.job,
            widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 6.0).collect(),
        };
        out.extend(live.measured(&answer.encode()).expect("readable"));
    }
    out.iter()
        .rev()
        .find_map(|p| match p {
            Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .expect("a range")
}

/// VrH6J1: a bound slider's preview begins, the run plays on, the person scrubs to a moment inside the preview and makes
/// an input that is not text: the branch drops the withdrawal the seek logged at the old top, and the preview must not
/// stay in force for good.
#[test]
fn branching_from_a_moment_inside_a_preview_does_not_keep_the_preview() {
    let mut live = open_controls();
    let base = live.in_force();
    let slider = slider_of(&mut live);
    play(&mut live, 10);
    live.event(&ev(event::INPUT, slider, 0, vec![], "1.5"));
    live.frame(0.02);
    assert_ne!(live.in_force(), base, "the preview is in force");
    play(&mut live, 30);
    live.seek(at(1.0));
    // a non-text input from the scrubbed moment: a device's Control change
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    live.event(&ev(event::MIDI, 0, 0, vec![], r#"{"t": 10, "bytes": [176, 74, 64]}"#));
    assert!(!live.holds_later(), "the input branched the history");
    assert_eq!(
        live.in_force(),
        base,
        "the preview was never released, so it is withdrawn"
    );
}

fn midi(v: u8, t: u32) -> Event {
    ev(
        event::MIDI,
        0,
        0,
        vec![],
        &format!(r#"{{"t": {t}, "bytes": [176, 74, {v}]}}"#),
    )
}

/// MpA3eC: a MIDI controller resent with the value it already had changes nothing, so it must not discard the history a
/// scrub kept.
#[test]
fn a_repeated_midi_cc_keeps_the_history_a_scrub_kept() {
    let mut live = open_controls();
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    live.event(&midi(64, 10));
    play(&mut live, 30);
    live.seek(at(0.75));
    assert!(live.holds_later());
    live.event(&midi(64, 20));
    assert!(
        live.holds_later(),
        "a CC with the value it already had discarded the history"
    );
}

const PAD: &str = r#"bench 1
use view { Node, View, el, text }

record Pads { hold: bool }
record State { v: f64 }
pub builder Dev { n: f64 in 0...1 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev, pads: [Pads max 4]) {
    for l in pads { st.v = if l.hold { 1.0 } else { 0.0 } }
  }
}
pub let dev = Dev().n(0.5)

pub ui Dev {
  control pads = .buttons(keys: [[.keyH]], gamepad: [0])
  /// Readout
  /// The hold.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("hold {st.v:.1}")]) }
}
"#;

/// MpA3eC, the gamepad half: a pad state resent unchanged makes no record (the adapter compares with the last), so it
/// keeps the history a scrub kept.
#[test]
fn a_gamepad_state_resent_unchanged_keeps_the_history_a_scrub_kept() {
    let mut live = Live::open("dev.bench", PAD).expect("opens").expect("views");
    live.show(0);
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    let pad = r#"{"t": 10, "buttons": [true], "axes": []}"#;
    live.event(&ev(event::GAMEPAD, 0, 0, vec![], pad));
    play(&mut live, 30);
    live.seek(at(0.75));
    assert!(live.holds_later());
    live.event(&ev(event::GAMEPAD, 0, 0, vec![], pad));
    assert!(live.holds_later(), "an unchanged pad discarded the history");
}

/// a0NfC9 (2): an edit that sends the text already in force changes nothing, so it keeps the history a scrub kept.
#[test]
fn a_retext_of_the_text_in_force_keeps_the_history_a_scrub_kept() {
    let mut live = open_controls();
    play(&mut live, 30);
    live.seek(at(0.75));
    assert!(live.holds_later());
    let same = live.in_force();
    let _ = live.retext(&same);
    assert!(live.holds_later(), "an edit that changed nothing discarded the history");
}

/// a0NfC9 (2), a bound slider moved to the value in force.
#[test]
fn a_slider_sent_the_value_in_force_keeps_the_history_a_scrub_kept() {
    let mut live = open_controls();
    let slider = slider_of(&mut live);
    play(&mut live, 30);
    live.seek(at(0.75));
    assert!(live.holds_later());
    live.event(&ev(event::INPUT, slider, 0, vec![], "0.5"));
    live.event(&ev(event::CHANGE_VALUE, slider, 0, vec![], "0.5"));
    assert!(
        live.holds_later(),
        "a slider sent the value in force discarded the history"
    );
}

/// VBVcUa, today's behavior: a bound slider's commit rebuilds the Program in place at its stamp, so a scrub back
/// before that stamp shows the text before it and a scrub forward the text after: the timeline holds the Program
/// (ruling of 2026-12-02), where the JS page showed the edit over all history. The later history a scrub held is
/// discarded by the edit (the edit is a branch).
#[test]
fn a_slider_commit_is_a_point_on_the_timeline_a_scrub_before_it_shows_the_old_param() {
    let mut live = open_controls();
    let base = live.in_force();
    let slider = slider_of(&mut live);
    play(&mut live, 10);
    live.event(&ev(event::INPUT, slider, 0, vec![], "2.5"));
    live.event(&ev(event::CHANGE_VALUE, slider, 0, vec![], "2.5"));
    play(&mut live, 20);
    let after = live.in_force();
    assert_ne!(after, base);
    live.seek(at(0.1));
    assert_eq!(live.in_force(), base, "before the edit, the old text");
    let end = live.timeline().expect("a timeline").top;
    live.seek(at(end));
    assert_eq!(live.in_force(), after, "after it, the new one");
}

/// MpA3eC: the value a device resends is compared with the one in force at the scrubbed moment, not the last one sent.
#[test]
fn a_cc_that_differs_from_the_value_in_force_at_a_scrubbed_moment_is_a_real_change() {
    let mut live = open_controls();
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    live.event(&midi(20, 10));
    play(&mut live, 30);
    live.event(&midi(100, 20));
    play(&mut live, 10);
    live.seek(at(1.0));
    assert!(live.holds_later());
    live.event(&midi(100, 30));
    assert!(
        !live.holds_later(),
        "a different value from the one in force is an input, a branch"
    );
}

/// A typed edit that changes the text, from a scrubbed moment with a note held in the discarded part, must not leave
/// the note held.
#[test]
fn a_typed_edit_from_a_scrubbed_moment_releases_the_note_the_discarded_release_held() {
    let (mut live, keys) = open_hold();
    play(&mut live, 10);
    live.event(&ev(event::POINTER_DOWN, keys[0], 1, vec![keys[0]], ""));
    play(&mut live, 20);
    live.event(&ev(event::POINTER_UP, 0, 1, vec![], ""));
    play(&mut live, 10);
    live.seek(at(1.0));
    assert!(live.holds_later());
    live.retext(&HOLD.replace(".n(0.5)", ".n(0.6)"))
        .expect("taken in place");
    assert!(!live.holds_later(), "the edit branched the history");
    let down = live.event(&ev(event::POINTER_DOWN, keys[1], 2, vec![keys[1]], ""));
    assert!(
        said(&down.patches).contains(&"held 1 played 2"),
        "{:?}",
        said(&down.patches)
    );
}

/// A branch released the note the kept log held; the key's own up, arriving later, is swallowed (the log holds one
/// release, so a Program counting `held -= 1` stays right), and a fresh press and its up are real.
#[test]
fn a_physical_up_after_a_branch_released_the_note_is_swallowed_and_a_fresh_press_is_real() {
    let (mut live, _keys) = open_hold();
    let key = |kind: u32, code: &str| ev(kind, 0, 0, vec![], code);
    play(&mut live, 10);
    live.event(&key(event::KEY_DOWN, "KeyA"));
    play(&mut live, 20);
    live.seek(at(1.0));
    let down = live.event(&key(event::KEY_DOWN, "KeyS"));
    assert!(!live.holds_later());
    assert!(
        said(&down.patches).contains(&"held 1 played 2"),
        "{:?}",
        said(&down.patches)
    );
    let up = live.event(&key(event::KEY_UP, "KeyA"));
    assert!(
        said(&up.patches).is_empty(),
        "the second release plays: {:?}",
        said(&up.patches)
    );
    let again = live.event(&key(event::KEY_DOWN, "KeyA"));
    assert!(
        said(&again.patches).contains(&"held 2 played 3"),
        "{:?}",
        said(&again.patches)
    );
    let off = live.event(&key(event::KEY_UP, "KeyA"));
    assert!(
        said(&off.patches).contains(&"held 1 played 3"),
        "{:?}",
        said(&off.patches)
    );
}

const BUTTONS: &str = r#"bench 1
use view { Node, View, el, text }

record Pads { a: bool, b: bool }
record State { n: int, a: int, b: int }
pub builder Dev { n: f64 in 0...1 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .tick(seconds: 0.125) }
  fn init(p: Dev) -> State { return State(n: 0, a: 0, b: 0) }
  fn step(st: inout State, p: Dev, pads: [Pads max 4]) {
    for l in pads {
      st.n += 1
      st.a = if l.a { 1 } else { 0 }
      st.b = if l.b { 1 } else { 0 }
    }
  }
}
pub let dev = Dev().n(0.5)

pub ui Dev {
  control pads = .buttons(keys: [[.keyA], [.keyS]])
  /// Readout
  /// The records taken.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("n {st.n} a {st.a} b {st.b}")]) }
}
"#;

fn pads_after_branch(keys: &[(u32, &str)], seek: f64) -> Vec<String> {
    let mut live = Live::open("b.bench", BUTTONS).expect("opens").expect("views");
    live.show(0);
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    for (kind, code) in keys {
        play(&mut live, 4);
        live.event(&ev(*kind, 0, 0, vec![], code));
    }
    play(&mut live, 10);
    live.seek(at(seek));
    assert!(live.holds_later());
    let r = live.event(&ev(event::KEY_DOWN, 0, 0, vec![], "KeyS"));
    said(&r.patches).iter().map(|s| s.to_string()).collect()
}

/// A button pressed and let go is held no longer: a branch from after both logs no release for it.
#[test]
fn a_branch_after_a_button_was_pressed_and_let_go_logs_no_release_for_it() {
    let said = pads_after_branch(&[(event::KEY_DOWN, "KeyA"), (event::KEY_UP, "KeyA")], 0.6);
    assert!(said.contains(&"n 3 a 0 b 1".to_string()), "{said:?}");
}

/// A chord {a, b} then {a}: only a is held at the branch, so the branch logs one release, for a.
#[test]
fn a_branch_after_a_chord_loses_a_button_releases_only_the_button_still_held() {
    let said = pads_after_branch(
        &[
            (event::KEY_DOWN, "KeyA"),
            (event::KEY_DOWN, "KeyS"),
            (event::KEY_UP, "KeyS"),
        ],
        1.0,
    );
    // n counts the three records, the one release and the press; a is down again because the key is still physically down
    assert!(said.contains(&"n 5 a 1 b 1".to_string()), "{said:?}");
}

// ---- review78b probes -------------------------------------------------------------------------------------------

/// The press that is itself the branch, on the place the kept log holds: the branch releases it and marks the release for
/// swallowing, then the press goes in; the key's own up, later, must still play, or the note stays held for good.
#[test]
fn the_pointer_press_of_a_place_the_kept_log_holds_that_branches_keeps_its_own_up() {
    let (mut live, keys) = open_hold();
    play(&mut live, 10);
    live.event(&ev(event::POINTER_DOWN, keys[0], 1, vec![keys[0]], ""));
    play(&mut live, 20);
    live.seek(at(1.0));
    let down = live.event(&ev(event::POINTER_DOWN, keys[0], 2, vec![keys[0]], ""));
    assert!(
        said(&down.patches).contains(&"held 1 played 2"),
        "{:?}",
        said(&down.patches)
    );
    let up = live.event(&ev(event::POINTER_UP, 0, 2, vec![], ""));
    assert!(
        said(&up.patches).contains(&"held 0 played 2"),
        "the real up was swallowed: {:?}",
        said(&up.patches)
    );
}

/// The key's own up is the input that branches: the branch releases the note the kept log holds, and the up is that same
/// release, so the log holds one release (a Program counting `held -= 1` stays at 0, not -1).
#[test]
fn the_up_that_branches_is_the_only_release_the_log_holds() {
    let (mut live, _keys) = open_hold();
    let key = |kind: u32, code: &str| ev(kind, 0, 0, vec![], code);
    play(&mut live, 10);
    live.event(&key(event::KEY_DOWN, "KeyA"));
    play(&mut live, 20);
    live.seek(at(1.0));
    assert!(live.holds_later());
    let up = live.event(&key(event::KEY_UP, "KeyA"));
    assert!(!live.holds_later());
    let said_now = said(&up.patches);
    eprintln!("{said_now:?}");
    assert!(said_now.contains(&"held 0 played 1"), "{said_now:?}");
}

/// Measures the per-input cost of the log scans (`in_force_input` clones the whole log per MIDI event, `preview_in_force`
/// per slider write): a CC's time at 2k and at 20k logged inputs.
#[test]
#[ignore = "red probe for the per-input log clone: a CC costs the whole log (4 ms at 20k, 56 us without the scan); run with --release --nocapture"]
fn red_probe_a_cc_costs_the_whole_log_clone() {
    let mut live = open_controls();
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    let mut n = 0u32;
    for total in [2_000u32, 20_000] {
        while n < total {
            n += 1;
            live.event(&midi(((n % 126) + 1) as u8, n));
        }
        let t0 = std::time::Instant::now();
        for k in 0..200u32 {
            live.event(&midi(((k % 2) * 60 + 1) as u8, n + k));
        }
        eprintln!("log {total}: {:?} per cc", t0.elapsed() / 200);
    }
}

/// The up that branches is the button's only release: no second record lets it go.
#[test]
fn the_button_up_that_branches_is_the_only_release_the_log_holds() {
    let mut live = Live::open("b.bench", BUTTONS).expect("opens").expect("views");
    live.show(0);
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    play(&mut live, 4);
    live.event(&ev(event::KEY_DOWN, 0, 0, vec![], "KeyA"));
    play(&mut live, 10);
    live.seek(at(0.4));
    assert!(live.holds_later());
    let r = live.event(&ev(event::KEY_UP, 0, 0, vec![], "KeyA"));
    let said: Vec<String> = said(&r.patches).iter().map(|s| s.to_string()).collect();
    assert!(said.contains(&"n 2 a 0 b 0".to_string()), "{said:?}");
}
