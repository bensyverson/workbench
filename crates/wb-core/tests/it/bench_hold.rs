//! A view of a part on the workbench page holds the part's trigger (`hold(<input>, <index>)`, `[gesture.hold]`): the press plays
//! the part's Control on, the release off, a slide moves the hold, and `data-held` follows a key as well as a pointer. The
//! page names the Control `<part>.<control>`; the view writes the part's own name for it.

use wb_abi::schema::{event, hold_mark};
use wb_abi::{Event, Patch};
use wb_core::live_bench::LiveBench;

/// Four trigger keys and a view of them; the readout counts the notes held and played.
const TONE: &str = r#"bench 1
use "view" { Node, View, el, text, hold }

record Notes { index: int in 0...127, on: bool, velocity: f64 in 0...1 }
record State { held: int, played: int }
export builder Tone { n: f64 in 0...1 = 0.5 }
pub language Tone {
  fn clock(p: Tone) -> Clock { return .demand }
  fn init(p: Tone) -> State { return State(held: 0, played: 0) }
  fn step(st: inout State, p: Tone, notes: [Notes max 8]) {
    for n in notes {
      if n.on { st.held += 1
        st.played += 1 } else { st.held -= 1 }
    }
  }
}

pub ui Tone {
  control notes = .triggers(count: 4, first: 60, keys: [.keyA, .keyS, .keyD, .keyF])
  /// Board
  /// Four keys and a readout.
  fn board(st: State, p: Tone, v: View) -> Node {
    return el(.div, .(), [
      el(.div, .(key: "a", on: hold(notes, 60)), [text("a")]),
      el(.div, .(key: "s", on: hold(notes, 61)), [text("s")]),
      el(.div, .(key: "d", on: hold(notes, 62)), [text("d")]),
      el(.div, .(key: "r"), [text("held {st.held} played {st.played}")]),
    ])
  }
}
"#;

const ENTRY: &str = "bench 1
use \"workbench\" { Workbench }
use \"tone\" { Tone }
let voice = Tone()
pub let w = Workbench()
  .part(voice)
  .show(.row(items: [(1, voice.view.board), (1, .controls)]))
";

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

fn open() -> (LiveBench, Vec<u32>) {
    let files = [wb_abi::RunFile {
        pkg: 0,
        path: "tone/tone.bench".into(),
        text: TONE.into(),
    }];
    let mut b = LiveBench::open("w.bench", ENTRY, &files)
        .expect("composes")
        .expect("holds a workbench");
    let shown = b.show();
    // the view's three keys come before the form's
    let keys: Vec<u32> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, .. } if name == hold_mark::ATTR => Some(*id),
            _ => None,
        })
        .take(3)
        .collect();
    assert_eq!(keys.len(), 3, "the view's three keys");
    b.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    (b, keys)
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

fn marks(patches: &[Patch], id: u32, held: bool) -> bool {
    patches.iter().any(|p| match p {
        Patch::Attr { id: i, name, .. } => held && *i == id && name == hold_mark::HELD,
        Patch::RemoveAttr { id: i, name } => !held && *i == id && name == hold_mark::HELD,
        _ => false,
    })
}

#[test]
fn a_press_on_a_part_s_hold_plays_the_page_s_control_and_the_release_lets_it_go() {
    let (mut b, keys) = open();
    let down = b.event(&ev(event::POINTER_DOWN, keys[1], 1, vec![keys[1]], ""));
    assert!(marks(&down, keys[1], true), "drawn held at once");
    let after = b.redraw();
    let all: Vec<Patch> = down.iter().cloned().chain(after).collect();
    assert!(said(&all).contains(&"held 1 played 1"), "the run took the note on");
    let up = b.event(&ev(event::POINTER_UP, 0, 1, vec![], ""));
    assert!(marks(&up, keys[1], false));
    assert!(
        said(&up).contains(&"held 0 played 1"),
        "and the note off: {:?}",
        said(&up)
    );
}

#[test]
fn a_slide_moves_the_hold_and_a_lost_pointer_lets_it_go_once() {
    let (mut b, keys) = open();
    b.event(&ev(event::POINTER_DOWN, keys[0], 1, vec![keys[0]], ""));
    let slid = b.event(&ev(event::POINTER_MOVE, keys[2], 1, vec![keys[2]], ""));
    assert!(marks(&slid, keys[0], false) && marks(&slid, keys[2], true), "{slid:?}");
    assert!(said(&slid).contains(&"held 1 played 2"), "{:?}", said(&slid));
    let lost = b.event(&ev(event::POINTER_CANCEL, 0, 1, vec![], ""));
    assert!(said(&lost).contains(&"held 0 played 2"), "{:?}", said(&lost));
    let again = b.event(&ev(event::POINTER_CANCEL, 0, 1, vec![], ""));
    assert!(said(&again).is_empty(), "no second up");
}

#[test]
fn a_computer_key_draws_the_view_s_hold_element_held_and_the_form_s_button_too() {
    let (mut b, keys) = open();
    let down = b.event(&ev(event::KEY_DOWN, 0, 0, vec![], "KeyS"));
    assert!(marks(&down, keys[1], true), "{down:?}");
    let up = b.event(&ev(event::KEY_UP, 0, 0, vec![], "KeyS"));
    assert!(marks(&up, keys[1], false));
}

// ---- review probes (rev68d) ----

/// The same view with the "s" key gone: a new text the view's render answers by removing the element a pointer holds.
fn tone_without_s() -> String {
    TONE.replace(
        "      el(.div, .(key: \"s\", on: hold(notes, 61)), [text(\"s\")]),\n",
        "",
    )
}

#[test]
fn probe_a_hold_element_removed_by_a_new_render_still_lets_its_note_go() {
    let (mut b, keys) = open();
    let down = b.event(&ev(event::POINTER_DOWN, keys[1], 1, vec![keys[1]], ""));
    let _ = down;
    let files = [wb_abi::RunFile {
        pkg: 0,
        path: "tone/tone.bench".into(),
        text: tone_without_s(),
    }];
    b.retext_files(ENTRY, &files).expect("takes the edit");
    // the page's lostpointercapture for the removed element: a cancel naming the node that is gone
    let lost = b.event(&ev(event::POINTER_CANCEL, keys[1], 1, vec![], ""));
    let after = b.redraw();
    let all: Vec<Patch> = lost.into_iter().chain(after).collect();
    assert!(
        said(&all).contains(&"held 0 played 1"),
        "the note went up: {:?}",
        said(&all)
    );
}

#[test]
fn probe_two_pointers_on_one_place_one_in_the_view_one_in_the_form_are_one_note() {
    let files = [wb_abi::RunFile {
        pkg: 0,
        path: "tone/tone.bench".into(),
        text: TONE.into(),
    }];
    let mut b = LiveBench::open("w.bench", ENTRY, &files)
        .expect("composes")
        .expect("holds a workbench");
    let shown = b.show();
    let holds: Vec<u32> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, .. } if name == hold_mark::ATTR => Some(*id),
            _ => None,
        })
        .collect();
    // the view's three keys, then the form's four buttons (a, s, d, f)
    assert_eq!(holds.len(), 7, "{holds:?}");
    b.event(&ev(event::GESTURE, 0, 0, vec![], ""));
    let mut all: Vec<Patch> = b.event(&ev(event::POINTER_DOWN, holds[1], 1, vec![holds[1]], ""));
    all.extend(b.event(&ev(event::POINTER_DOWN, holds[4], 2, vec![holds[4]], "")));
    all.extend(b.redraw());
    // one place held by two fingers is one note on (as the single Program's page makes it, Live: one `Held`)
    assert!(
        said(&all).contains(&"held 1 played 1"),
        "a second on for a place already on reached the run: {:?}",
        said(&all)
    );
}
