//! A view's `hold(<input>, <index>)` on the single Program's page (`[gesture.hold]`): a press sends the trigger on, the release
//! off, a slide moves the hold, a lost pointer lets go, and `data-held` is on every element whose place is down, whoever holds it
//! (a pointer, a key). The readout counts the notes held and played, so each record the run took shows in the text.

use wb_abi::schema::{event, hold_mark};
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text, hold }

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

/// The page opened, shown, and unlocked by its first gesture; the ids of the four keys, in order.
fn open() -> (Live, Vec<u32>) {
    let mut live = Live::open("h.bench", SOURCE).expect("opens").expect("has views");
    let shown = live.show(0);
    let keys: Vec<u32> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, .. } if name == hold_mark::ATTR => Some(*id),
            _ => None,
        })
        .take(4)
        .collect();
    assert_eq!(
        keys.len(),
        4,
        "the view's four hold elements come first, the form's after"
    );
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    (live, keys)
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

/// The marks the patches put on or take off the view's own keys: `(id, on)`. The generated form's buttons are marked the same way
/// and are left out.
fn marks(patches: &[Patch], keys: &[u32]) -> Vec<(u32, bool)> {
    let mut out: Vec<(u32, bool)> = patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, .. } if name == hold_mark::HELD => Some((*id, true)),
            Patch::RemoveAttr { id, name } if name == hold_mark::HELD => Some((*id, false)),
            _ => None,
        })
        .filter(|(id, _)| keys.contains(id))
        .collect();
    out.sort_unstable();
    out
}

#[test]
fn a_press_plays_the_trigger_and_marks_it_held_and_the_release_plays_it_off_and_clears_the_mark() {
    let (mut live, keys) = open();
    let down = live.event(&ev(event::POINTER_DOWN, keys[1], 1, vec![keys[1]], ""));
    assert!(said(&down.patches).contains(&"held 1 played 1"), "{:?}", down.patches);
    assert_eq!(marks(&down.patches, &keys), vec![(keys[1], true)]);
    let up = live.event(&ev(event::POINTER_UP, 0, 1, vec![], ""));
    assert!(said(&up.patches).contains(&"held 0 played 1"), "{:?}", up.patches);
    assert_eq!(marks(&up.patches, &keys), vec![(keys[1], false)]);
}

#[test]
fn every_way_a_hold_ends_plays_exactly_one_off() {
    for kind in [event::POINTER_UP, event::POINTER_CANCEL] {
        let (mut live, keys) = open();
        live.event(&ev(event::POINTER_DOWN, keys[0], 1, vec![keys[0]], ""));
        let end = live.event(&ev(kind, 0, 1, vec![], ""));
        assert!(
            said(&end.patches).contains(&"held 0 played 1"),
            "kind {kind}: {:?}",
            end.patches
        );
        let again = live.event(&ev(kind, 0, 1, vec![], ""));
        assert!(said(&again.patches).is_empty(), "no second off: {:?}", again.patches);
    }
}

#[test]
fn a_slide_plays_the_old_off_and_the_new_on() {
    let (mut live, keys) = open();
    live.event(&ev(event::POINTER_DOWN, keys[0], 1, vec![keys[0]], ""));
    let slid = live.event(&ev(event::POINTER_MOVE, keys[1], 1, vec![keys[1]], ""));
    assert!(said(&slid.patches).contains(&"held 1 played 2"), "{:?}", slid.patches);
    assert_eq!(marks(&slid.patches, &keys), vec![(keys[0], false), (keys[1], true)]);
    let off = live.event(&ev(event::POINTER_MOVE, 0, 1, vec![], ""));
    assert!(said(&off.patches).contains(&"held 0 played 2"), "{:?}", off.patches);
}

#[test]
fn a_key_marks_its_element_held_as_a_pointer_does() {
    let (mut live, keys) = open();
    let down = live.event(&ev(event::KEY_DOWN, 0, 0, vec![], "KeyD"));
    assert!(said(&down.patches).contains(&"held 1 played 1"), "{:?}", down.patches);
    assert_eq!(marks(&down.patches, &keys), vec![(keys[2], true)]);
    let up = live.event(&ev(event::KEY_UP, 0, 0, vec![], "KeyD"));
    assert_eq!(marks(&up.patches, &keys), vec![(keys[2], false)]);
}

#[test]
fn a_chord_of_two_pointers_and_a_key_marks_each_and_each_up_is_its_own() {
    let (mut live, keys) = open();
    live.event(&ev(event::POINTER_DOWN, keys[0], 1, vec![keys[0]], ""));
    live.event(&ev(event::POINTER_DOWN, keys[3], 2, vec![keys[3]], ""));
    let k = live.event(&ev(event::KEY_DOWN, 0, 0, vec![], "KeyS"));
    assert!(said(&k.patches).contains(&"held 3 played 3"), "{:?}", k.patches);
    let up = live.event(&ev(event::POINTER_UP, 0, 1, vec![], ""));
    assert!(said(&up.patches).contains(&"held 2 played 3"), "{:?}", up.patches);
    assert_eq!(marks(&up.patches, &keys), vec![(keys[0], false)]);
    live.event(&ev(event::POINTER_CANCEL, 0, 2, vec![], ""));
    let last = live.event(&ev(event::KEY_UP, 0, 0, vec![], "KeyS"));
    assert!(said(&last.patches).contains(&"held 0 played 3"), "{:?}", last.patches);
}

#[test]
fn the_generated_form_s_button_of_a_place_is_drawn_held_whoever_holds_it() {
    let mut live = Live::open("h.bench", SOURCE).expect("opens").expect("has views");
    let shown = live.show(0);
    let holds: Vec<u32> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, .. } if name == hold_mark::ATTR => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(holds.len(), 8, "the view's four keys, then the form's four buttons");
    live.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    let down = live.event(&ev(event::KEY_DOWN, 0, 0, vec![], "KeyF"));
    assert_eq!(
        marks(&down.patches, &holds),
        vec![(holds[3], true), (holds[7], true)],
        "the key and the form's button of the same place"
    );
    // a press on the form's own button marks the view's key as well
    let up = live.event(&ev(event::KEY_UP, 0, 0, vec![], "KeyF"));
    assert_eq!(marks(&up.patches, &holds), vec![(holds[3], false), (holds[7], false)]);
    let press = live.event(&ev(event::POINTER_DOWN, holds[4], 1, vec![holds[4]], ""));
    assert_eq!(marks(&press.patches, &holds), vec![(holds[0], true), (holds[4], true)]);
}

// ---- review probes (rev68d) ----

#[test]
fn probe_a_pointer_let_go_does_not_darken_a_place_a_key_still_holds() {
    let (mut live, keys) = open();
    live.event(&ev(event::KEY_DOWN, 0, 0, vec![], "KeyS"));
    live.event(&ev(event::POINTER_DOWN, keys[1], 1, vec![keys[1]], ""));
    let up = live.event(&ev(event::POINTER_UP, 0, 1, vec![], ""));
    // the key is still down: the key's element stays drawn held
    assert!(
        marks(&up.patches, &keys).iter().all(|(id, on)| *id != keys[1] || *on),
        "the element lost its mark while the computer key holds the place: {:?}",
        up.patches
    );
}

#[test]
fn a_place_held_by_a_pointer_and_a_key_is_one_note_that_ends_with_the_last_holder() {
    let (mut live, keys) = open();
    let down = live.event(&ev(event::POINTER_DOWN, keys[1], 1, vec![keys[1]], ""));
    assert!(said(&down.patches).contains(&"held 1 played 1"), "{:?}", down.patches);
    let key = live.event(&ev(event::KEY_DOWN, 0, 0, vec![], "KeyS"));
    assert!(
        said(&key.patches).is_empty(),
        "a second holder sends nothing: {:?}",
        key.patches
    );
    let key_up = live.event(&ev(event::KEY_UP, 0, 0, vec![], "KeyS"));
    assert!(
        said(&key_up.patches).is_empty(),
        "the pointer still holds it: {:?}",
        key_up.patches
    );
    assert!(marks(&key_up.patches, &keys).is_empty(), "and it stays lit");
    let up = live.event(&ev(event::POINTER_UP, 0, 1, vec![], ""));
    assert!(said(&up.patches).contains(&"held 0 played 1"), "{:?}", up.patches);
    assert_eq!(marks(&up.patches, &keys), vec![(keys[1], false)]);
}

#[test]
fn a_key_first_then_a_pointer_ends_with_the_last_holder_too() {
    let (mut live, keys) = open();
    live.event(&ev(event::KEY_DOWN, 0, 0, vec![], "KeyS"));
    live.event(&ev(event::POINTER_DOWN, keys[1], 1, vec![keys[1]], ""));
    let up = live.event(&ev(event::POINTER_UP, 0, 1, vec![], ""));
    assert!(said(&up.patches).is_empty(), "{:?}", up.patches);
    let last = live.event(&ev(event::KEY_UP, 0, 0, vec![], "KeyS"));
    assert!(said(&last.patches).contains(&"held 0 played 1"), "{:?}", last.patches);
}
