//! Key routing on the run's side (leaf CjLTpG): the run publishes the codes its Controls take as a table (`wb_ui::keys`),
//! a page whose Controls take keys starts locked until the page's first gesture, a key plays its Control, and a window
//! blur lets go of every key held. What the page does with the table (`web/dom.js`) is held in `web/test/dom-keys.test.mjs`.

use wb_abi::schema::{event, key_mods, mods};
use wb_abi::{Event, KeyTable, Patch, Request, RunJob};
use wb_core::live::Live;
use wb_core::session_run::SessionRun;

/// Four trigger keys (a synth's) and a text Control that takes none; the readout counts the notes held and played.
const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text }

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record State { held: int, played: int }
pub builder Synth { n: f64 in 0...1 = 0.5 }
pub language Synth {
  fn clock(p: Synth) -> Clock { return .demand }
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
  /// Readout
  /// The notes.
  fn readout(st: State, p: Synth, v: View) -> Node { return el(.div, .(), [text("held {st.held} played {st.played}")]) }
}
"#;

/// The same Program with a Control that takes no key and no device.
const QUIET: &str = r#"bench 1
use "view" { Node, View, el, text }

record Level { value: f64 in 0...1 = 0.5 }
record State { v: f64 }
pub builder Q { n: f64 in 0...1 = 0.5 }
pub language Q {
  fn clock(p: Q) -> Clock { return .demand }
  fn init(p: Q) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Q, level: [Level max 4]) { for l in level { st.v = l.value } }
}
pub let q = Q().n(0.5)

pub ui Q {
  control level = .number(step: 0.25)
  /// Readout
  /// The level.
  fn readout(st: State, p: Q, v: View) -> Node { return el(.div, .(), [text("v {st.v:.2}")]) }
}
"#;

fn ev(kind: u32, code: &str) -> Event {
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
        value: code.to_owned(),
        under: vec![],
    }
}

fn shows(patches: &[Patch], what: &str) -> bool {
    patches
        .iter()
        .any(|p| matches!(p, Patch::Text { text, .. } | Patch::TextNode { text, .. } if text == what))
}

fn open(source: &str) -> Live {
    let mut live = Live::open("k.bench", source).expect("opens").expect("has views");
    live.show(0);
    live
}

fn gesture() -> Event {
    ev(event::GESTURE, "")
}

#[test]
fn a_page_whose_controls_take_keys_starts_locked_and_the_first_gesture_unlocks_it() {
    let mut live = open(SOURCE);
    assert!(live.locked(), "keys lock the page");
    let early = live.event(&ev(event::KEY_DOWN, "KeyA"));
    assert!(early.patches.is_empty(), "a key before the gesture plays nothing");
    live.event(&gesture());
    assert!(!live.locked());
    let first = live.event(&ev(event::KEY_DOWN, "KeyA"));
    assert!(
        shows(&first.patches, "held 1 played 1"),
        "the dropped key was not kept: {:?}",
        first.patches
    );
}

#[test]
fn a_page_whose_controls_take_no_key_and_no_device_is_not_locked() {
    let live = open(QUIET);
    assert!(!live.locked());
    assert!(live.key_table().entries.is_empty());
}

#[test]
fn the_run_s_table_holds_each_code_its_controls_bind_for_any_chord_but_the_browser_s() {
    let live = open(SOURCE);
    let table = live.key_table();
    let mut codes: Vec<&str> = table.entries.iter().map(|e| e.code.as_str()).collect();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes, ["KeyA", "KeyD", "KeyF", "KeyS"]);
    // a browser shortcut (Cmd+R, Ctrl+S) is not the run's: no entry takes the Ctrl or Cmd chord
    assert!(
        table
            .entries
            .iter()
            .all(|e| e.mods != key_mods::ANY && e.mods & (mods::CTRL | mods::META) == 0)
    );
    assert!(
        table.entries.iter().all(|e| e.key.is_empty()),
        "the physical key, not the layout's letter"
    );
}

#[test]
fn a_key_let_go_ends_its_note_and_a_repeat_plays_nothing() {
    let mut live = open(SOURCE);
    live.event(&gesture());
    live.event(&ev(event::KEY_DOWN, "KeyA"));
    let again = live.event(&ev(event::KEY_DOWN, "KeyA"));
    assert!(again.patches.is_empty(), "an auto-repeat is no new note");
    let up = live.event(&ev(event::KEY_UP, "KeyA"));
    assert!(shows(&up.patches, "held 0 played 1"), "{:?}", up.patches);
    let stray = live.event(&ev(event::KEY_UP, "KeyA"));
    assert!(stray.patches.is_empty(), "a key-up of a key that is not held is noise");
}

#[test]
fn a_blur_lets_go_of_every_held_control_and_the_later_log_is_kept() {
    let mut live = open(SOURCE);
    live.event(&gesture());
    live.event(&ev(event::KEY_DOWN, "KeyA"));
    live.event(&ev(event::KEY_DOWN, "KeyS"));
    let blur = live.event(&ev(event::BLUR, ""));
    assert!(shows(&blur.patches, "held 0 played 2"), "{:?}", blur.patches);
    // the key-up the browser never sent is no second release
    assert!(live.event(&ev(event::KEY_UP, "KeyA")).patches.is_empty());
    // and the run goes on from there: a later press plays
    let next = live.event(&ev(event::KEY_DOWN, "KeyD"));
    assert!(shows(&next.patches, "held 1 played 3"), "{:?}", next.patches);
}

#[test]
fn a_blur_before_the_gesture_or_with_nothing_held_changes_nothing() {
    let mut live = open(SOURCE);
    assert!(live.event(&ev(event::BLUR, "")).patches.is_empty());
    live.event(&gesture());
    assert!(live.event(&ev(event::BLUR, "")).patches.is_empty());
}

fn job(text: &str) -> RunJob {
    RunJob {
        job: 1,
        name: "k.bench".into(),
        text: text.into(),
        step: 1,
        base_step: 0,
        kind: wb_abi::schema::job_kind::TEXT,
        ..RunJob::default()
    }
}

fn routing(s: &mut SessionRun) -> (Vec<KeyTable>, Vec<bool>) {
    let mut tables = Vec::new();
    let mut locks = Vec::new();
    for r in s.take_routing() {
        match r {
            Request::Keys { bytes } => tables.push(KeyTable::decode(&bytes).expect("a table")),
            Request::Locked { on } => locks.push(on),
            other => panic!("not a routing request: {other:?}"),
        }
    }
    (tables, locks)
}

#[test]
fn the_session_publishes_the_table_and_the_lock_when_they_change_and_not_again() {
    let mut s = SessionRun::new();
    assert_eq!(routing(&mut s), (vec![], vec![]), "no run, nothing to say");
    s.take(&job(SOURCE), None);
    s.show(0);
    let (tables, locks) = routing(&mut s);
    assert_eq!(tables.len(), 1);
    assert_eq!(
        tables[0]
            .entries
            .iter()
            .map(|e| e.code.as_str())
            .collect::<Vec<_>>()
            .len(),
        8
    );
    assert_eq!(locks, [true]);
    assert_eq!(routing(&mut s), (vec![], vec![]), "said once");
    s.live_mut().expect("live").event(&gesture());
    assert_eq!(
        routing(&mut s),
        (vec![], vec![false]),
        "the gesture unlocks; the table stays"
    );
    // a run whose Controls take no keys clears the table a person has been using
    // the next job is made on the step the first put in force (timeline62's stale-job rule)
    s.take(
        &RunJob {
            job: 2,
            step: 2,
            base_step: 1,
            ..job(QUIET)
        },
        None,
    );
    s.show(0);
    let (tables, locks) = routing(&mut s);
    assert_eq!(tables.len(), 1);
    assert!(tables[0].entries.is_empty());
    assert!(locks.is_empty(), "it was already unlocked");
}
