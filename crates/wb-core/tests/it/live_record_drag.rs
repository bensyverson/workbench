//! A record drag on the page's own events (`[drag.record]`, `[gesture.release]`; leaf nXI40k): a preview at each frame, a
//! commit at the release, a cancel when the release is off the page, the pointer is lost or the text changes under it,
//! and no click after a drag that began.

use wb_abi::run::RunFile;
use wb_abi::schema::event;
use wb_abi::{Event, Patch, Seen};
use wb_core::live::Live;
use wb_core::live_bench::LiveBench;

const PAD: &str = r#"bench 1
use view { Node, View, Extent, DragPhase, el, drag, grip, send }

frame sky: 2
record Aim { who: int in 0...9, to: point2 @ sky = vec2(0.0, 0.0), phase: DragPhase = .preview }
record State { got: [String max 32] = [] }

pub builder Pad { size: f64 in 0.2...2 = 1.0, pos: f64 in -2.0...2.0 = 0.0 }

pub language Pad {
  fn clock(p: Pad) -> Clock { return .demand }
  fn init(p: Pad) -> State { return State() }
  fn step(st: inout State, p: Pad, aim: [Aim max 8]) {
    for a in aim {
      if st.got.count < 32 {
        st.got.push("{a.who} {a.phase}")
      }
    }
  }
}

pub ui Pad {
  frame sky(st: State, p: Pad) -> Extent {
    return Extent(min: vec2(-2.0, -2.0), max: vec2(2.0, 2.0), y: .up)
  }

  /// Pad
  fn board(st: State, p: Pad, v: View) -> Node @ sky {
    return el(.svg, .(), [
      el(.circle, .(at: vec2(1.0, 0.0), r: 14.0, on: send(aim, Aim(who: 2)), drag: drag(aim, Aim(who: 3))), []),
      el(.circle, .(at: vec2(-1.0, 0.0), r: 9.0, on: grip(.translate(x: p.pos, y: p.pos))), []),
    ])
  }

  control aim = .record()

  preview rest() -> (State, Pad) {
    return (State(), Pad())
  }
}

pub let pad = Pad().pos(0.0)
"#;

fn pointer(kind: u32, node: u32, x: f32) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x,
        y: 500.0,
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![node],
    }
}

/// The ids that listen for a press, in creation order: the board's drag handle, then its Grip's handle.
fn open() -> (Live, Vec<u32>) {
    let mut live = Live::open("pad.bench", PAD).expect("opens").expect("views");
    let handles: Vec<u32> = live
        .show(0)
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_MOVE => Some(*id),
            _ => None,
        })
        .collect();
    assert!(handles.len() >= 2, "the drag's handle and the Grip's");
    (live, handles)
}

/// What `step` was sent, one `<who> <phase>` each, from the run's log.
fn sent(live: &Live) -> Vec<String> {
    live.log_from(0)
        .iter()
        .filter(|i| i.name == "aim")
        .map(|i| {
            let v = i.json_value();
            let text = |k: &str| v.get(k).and_then(wb_base::Value::as_str).unwrap_or("").to_owned();
            let who = v.get("who").and_then(wb_base::Value::as_f64).unwrap_or(0.0);
            format!("{who} {}", text("phase"))
        })
        .collect()
}

fn pressed_and_moved(live: &mut Live, node: u32) {
    let reply = live.event(&pointer(event::POINTER_DOWN, node, 500.0));
    assert!(reply.wake, "frames are asked for while a drag is held, to preview it");
    live.event(&pointer(event::POINTER_MOVE, node, 600.0));
    assert!(sent(live).is_empty(), "a preview waits for its frame");
    live.tick();
    assert_eq!(sent(live), ["3 preview"]);
}

#[test]
fn a_drag_previews_once_a_frame_and_commits_with_no_click_after_it() {
    let (mut live, handles) = open();
    let node = handles[0];
    pressed_and_moved(&mut live, node);
    live.event(&pointer(event::POINTER_UP, node, 600.0));
    live.event(&pointer(event::ACTIVATE, node, 600.0));
    assert_eq!(
        sent(&live),
        ["3 preview", "3 commit"],
        "the click after a drag is no click"
    );
    assert!(!live.wants_frames());
}

#[test]
fn a_release_off_the_page_cancels() {
    let (mut live, handles) = open();
    let node = handles[0];
    pressed_and_moved(&mut live, node);
    let page = Seen {
        viewport: [0.0, 0.0, 800.0, 1000.0],
    };
    live.event_seen(&pointer(event::POINTER_UP, node, 900.0), &page);
    assert_eq!(sent(&live), ["3 preview", "3 cancel"]);
}

#[test]
fn a_lost_pointer_cancels() {
    let (mut live, handles) = open();
    let node = handles[0];
    pressed_and_moved(&mut live, node);
    live.event(&pointer(event::POINTER_CANCEL, node, 600.0));
    assert_eq!(sent(&live), ["3 preview", "3 cancel"]);
}

#[test]
fn a_new_text_under_a_held_drag_cancels_it() {
    let (mut live, handles) = open();
    let node = handles[0];
    pressed_and_moved(&mut live, node);
    live.retext(&PAD.replace("r: 14.0", "r: 15.0")).expect("taken in place");
    assert_eq!(sent(&live), ["3 preview", "3 cancel"]);
    live.event(&pointer(event::POINTER_UP, node, 600.0));
    assert_eq!(sent(&live), ["3 preview", "3 cancel"], "the drag is gone");
}

const TWO_PARTS_PKG: &str = r#"bench 1
use view { Node, View, Extent, DragPhase, el, drag, grip }

frame sky: 2
record Aim { who: int in 0...9, phase: DragPhase = .preview }
record State { got: [String max 8] = [] }

export builder Pad { id: int in 0...9 = 1, x: f64 in -2.0...2.0 = 0.0 }

pub language Pad {
  fn clock(p: Pad) -> Clock { return .demand }
  fn init(p: Pad) -> State { return State() }
  fn step(st: inout State, p: Pad, aim: [Aim max 8]) {
    for a in aim {
      if st.got.count < 8 {
        st.got.push("{a.who} {a.phase}")
      }
    }
  }
}

pub ui Pad {
  frame sky(st: State, p: Pad) -> Extent {
    return Extent(min: vec2(-2.0, -2.0), max: vec2(2.0, 2.0), y: .up)
  }

  /// Pad
  fn board(st: State, p: Pad, v: View) -> Node @ sky {
    return el(.svg, .(), [
      el(.circle, .(at: vec2(1.0, 0.0), r: 14.0, drag: drag(aim, Aim(who: p.id))), []),
      el(.circle, .(at: vec2(-1.0, 0.0), r: 9.0, on: grip(.translate(x: p.x, y: p.x))), []),
    ])
  }

  control aim = .record()

  preview rest() -> (State, Pad) {
    return (State(), Pad())
  }
}
"#;

const TWO_PARTS: &str = r#"bench 1
use pad { Pad }
use workbench { Workbench }
let a = Pad().id(1)
let b = Pad().id(2).x(0.5)
pub let w = Workbench()
  .part(a)
  .part(b)
  .show(.row(items: [(1.0, a.view.board), (1.0, b.view.board)]))
"#;

#[test]
fn a_lost_release_cancels_in_the_part_the_drag_was_made_in() {
    let files = [RunFile {
        pkg: 0,
        path: "pad/pad.bench".into(),
        bytes: TWO_PARTS_PKG.as_bytes().to_vec(),
    }];
    let mut live = LiveBench::open("w.bench", TWO_PARTS, &files)
        .expect("composes")
        .expect("holds a workbench");
    let handles: Vec<u32> = live
        .show()
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_MOVE => Some(*id),
            _ => None,
        })
        .collect();
    live.event(&pointer(event::POINTER_DOWN, handles[0], 500.0));
    live.event(&pointer(event::POINTER_MOVE, handles[0], 600.0));
    live.frame(0.0);
    // the release is never heard, and the same mouse presses the other part's handle (its drag's, the second of its two)
    live.event(&pointer(event::POINTER_DOWN, handles[2], 500.0));
    let got = |part: &str| format!("{:?}", live.part_state_json(part));
    assert!(got("a").contains("1 cancel"), "{}", got("a"));
    assert!(!got("b").contains("cancel"), "{}", got("b"));
}

#[test]
fn a_press_after_a_lost_release_cancels_in_the_first_part_and_is_a_grip_press_in_the_second() {
    let files = [RunFile {
        pkg: 0,
        path: "pad/pad.bench".into(),
        bytes: TWO_PARTS_PKG.as_bytes().to_vec(),
    }];
    let mut live = LiveBench::open("w.bench", TWO_PARTS, &files)
        .expect("composes")
        .expect("holds a workbench");
    // a's drag handle and Grip's, then b's, in creation order
    let handles: Vec<u32> = live
        .show()
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_MOVE => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(handles.len(), 4, "two handles per part");
    live.event(&pointer(event::POINTER_DOWN, handles[0], 500.0));
    live.event(&pointer(event::POINTER_MOVE, handles[0], 600.0));
    live.frame(0.0);
    // the release is never heard, and the same pointer presses b's Grip's handle
    live.event(&pointer(event::POINTER_DOWN, handles[3], 500.0));
    let got = |part: &str| format!("{:?}", live.part_state_json(part));
    assert!(got("a").contains("1 cancel"), "{}", got("a"));
    assert!(
        live.wants_frames(),
        "the press is b's Grip's, and a Grip in hand asks for frames"
    );
}

#[test]
fn a_press_and_release_in_place_is_the_click() {
    let (mut live, handles) = open();
    let node = handles[0];
    live.event(&pointer(event::POINTER_DOWN, node, 500.0));
    live.event(&pointer(event::POINTER_UP, node, 500.0));
    live.event(&pointer(event::ACTIVATE, node, 500.0));
    assert_eq!(
        sent(&live),
        ["2 preview"],
        "the sender's record, its phase left as written"
    );
}

#[test]
fn a_keys_click_after_a_cancelled_drag_is_a_click() {
    let (mut live, handles) = open();
    let node = handles[0];
    pressed_and_moved(&mut live, node);
    live.event(&pointer(event::POINTER_CANCEL, node, 600.0));
    live.event(&pointer(event::ACTIVATE, node, 500.0));
    assert_eq!(sent(&live), ["3 preview", "3 cancel", "2 preview"]);
}

#[test]
fn a_press_after_a_lost_release_cancels_the_drag_and_is_a_press_of_the_grip() {
    let (mut live, handles) = open();
    let (drag, grip) = (handles[0], handles[1]);
    pressed_and_moved(&mut live, drag);
    // the release never comes, and the same pointer presses the Grip's handle
    let reply = live.event(&pointer(event::POINTER_DOWN, grip, 400.0));
    assert_eq!(sent(&live), ["3 preview", "3 cancel"], "the drag is taken back");
    assert!(
        reply.wake,
        "the press is the Grip's, and a Grip in hand asks for frames"
    );
    live.event(&pointer(event::POINTER_MOVE, grip, 450.0));
    live.tick();
    let reply = live.event(&pointer(event::POINTER_UP, grip, 450.0));
    assert!(reply.commit.is_some(), "the Grip's drag commits at its release");
}
