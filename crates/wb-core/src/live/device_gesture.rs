//! A device gesture through `Live`, end to end: a knob's messages preview, the device going idle ends it with one commit,
//! and each record is logged once. In the crate because a Control declaration has no `to:` yet (VIEWS.md, "What does not
//! check yet"), so a Control that targets a place is made here by setting `to` on the Control `Live` read.

use super::*;
use wb_abi::schema::event;
use wb_ui::play::Player;

const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text }

record Level { value: f64 in 0...4 = 1.0 }
record State { v: f64, n: int }
pub builder Dev { n: f64 in 0...4 = 1.0 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(v: 0.0, n: 0) }
  fn step(st: inout State, p: Dev, level: [Level max 4]) {
    for l in level {
      st.v = l.value
      st.n += 1
    }
  }
}
pub let dev = Dev().n(1.0)

pub ui Dev {
  control level = .number(step: 0.25, midi: .(cc: 74))
  /// Readout
  /// The records the run took.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("records {st.n} level {st.v:.2}")]) }
}
"#;

fn device(kind: u32, json: &str) -> wb_abi::Event {
    wb_abi::Event {
        node: 0,
        target: 0,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: json.to_owned(),
        under: vec![],
    }
}

/// A control change on controller 74 at `v` of 127, stamped `t` ms of device time.
fn cc(v: u8, t: u32) -> wb_abi::Event {
    device(event::MIDI, &format!(r#"{{"t": {t}, "bytes": [176, 74, {v}]}}"#))
}

/// A `Live` whose Control `level` targets the Program's `n`.
fn open() -> Live {
    let mut live = Live::open("dev.bench", SOURCE).expect("opens").expect("views");
    let inner = &mut *live.inner;
    inner.controls = inner.controls.iter().map(|c| c.clone().with_to("dev.n")).collect();
    inner.player = Player::new(inner.controls.clone(), controls::Recorder::default());
    live.show(0);
    live.event(&device(event::GESTURE, ""));
    live
}

#[test]
fn a_device_gesture_opens_keeps_the_frames_going_and_ends_idle_with_one_commit_and_each_record_logged_once() {
    let mut live = open();
    let base = live.in_force();
    let first = live.event(&cc(32, 10));
    assert!(first.wake, "a gesture is open: the page keeps its frames going");
    live.event(&cc(64, 50));
    live.event(&cc(127, 90));
    // the frames between its messages commit nothing, and keep asking for more (not only while previewing)
    let mut commits = Vec::new();
    let mut frames = 0;
    loop {
        let r = live.tick();
        frames += 1;
        assert!(frames < 100, "the gesture never ended");
        if let Some(c) = r.commit {
            commits.push(c);
        }
        if !r.wake {
            break;
        }
    }
    assert_eq!(commits.len(), 1, "one commit, however many messages");
    assert!(
        frames >= 300 / FRAME_MS as usize,
        "not before the device has been idle for 300 ms: {frames}"
    );
    assert_ne!(live.in_force(), base);
    assert!(
        live.in_force().contains(".n(4.0)"),
        "the last message, 127 of 127, is the whole range: {}",
        live.in_force()
    );
    assert!(!live.tick().wake, "and no frames are asked for after it");
    // each of the three messages reached the run's log once: the end logged none again (a rebuild starts the state afresh,
    // so the log, not the state, is what holds the records)
    let logged = live
        .inner
        .run
        .log()
        .inputs
        .iter()
        .filter(|i| i.kind == wb_run::InputKind::Event && i.name == "level")
        .count();
    assert_eq!(logged, 3);
}

#[test]
fn a_gesture_that_is_open_keeps_the_frames_going_even_when_nothing_is_previewing() {
    let mut live = open();
    live.event(&cc(32, 10));
    live.tick(); // the preview of the first message
    let idle = live.tick();
    assert!(
        idle.wake,
        "the open gesture, not a preview, is what keeps the page ticking until it ends"
    );
}

fn range_node(live: &mut Live) -> (u32, u32) {
    let shown = live.show(1);
    let chooser = shown
        .iter()
        .find_map(|p| match p {
            wb_abi::Patch::Listen { id, event: e } if *e == event::CHANGE => Some(*id),
            _ => None,
        })
        .expect("chooser");
    let range = shown
        .iter()
        .find_map(|p| match p {
            wb_abi::Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .expect("a range");
    (chooser, range)
}

fn ev(node: u32, kind: u32, value: &str) -> wb_abi::Event {
    wb_abi::Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.to_owned(),
        under: vec![],
    }
}

#[test]
fn a_control_preview_on_the_controls_view_is_taken_back_by_a_view_change_and_nothing_is_applied_later() {
    let mut live = open();
    assert_eq!(live.views()[1].name, "controls");
    let base = live.in_force();
    let (chooser, range) = range_node(&mut live);
    live.event(&ev(range, event::INPUT, "3"));
    live.tick();
    assert_ne!(live.in_force(), base, "the preview is in force");
    live.choose(chooser, event::CHANGE, 0);
    assert_eq!(live.in_force(), base);
    let r = live.tick();
    assert!(r.commit.is_none());
    assert_eq!(live.in_force(), base, "no stale preview applied later");
}

#[test]
fn a_committed_control_survives_a_view_change() {
    let mut live = open();
    let base = live.in_force();
    let (chooser, range) = range_node(&mut live);
    live.event(&ev(range, event::INPUT, "3"));
    live.tick();
    let r = live.event(&ev(range, event::CHANGE_VALUE, "3"));
    assert!(r.commit.is_some());
    let committed = live.in_force();
    assert_ne!(committed, base);
    live.choose(chooser, event::CHANGE, 0);
    assert_eq!(live.in_force(), committed, "a commit is not lost to the view change");
}

#[test]
fn a_device_gesture_open_at_a_view_change_ends_with_no_write() {
    let mut live = open();
    let base = live.in_force();
    let (chooser, _) = range_node(&mut live);
    live.event(&cc(64, 10));
    live.tick();
    live.choose(chooser, event::CHANGE, 0);
    assert_eq!(live.in_force(), base);
    let mut frames = 0;
    loop {
        let r = live.tick();
        assert!(r.commit.is_none());
        frames += 1;
        assert!(frames < 100, "frames never stop");
        if !r.wake {
            break;
        }
    }
    assert_eq!(live.in_force(), base);
}
