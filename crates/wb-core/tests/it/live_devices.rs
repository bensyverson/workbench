//! Devices in the live views (leaf p8UBsO): a MIDI message or a gamepad's state the page forwards raw is read by wb-ui's
//! adapters against each Control's declaration and played; nothing plays before the page's first gesture when a Control
//! declares a device (the retired JS page module locks for MIDI, gamepad or latency too, not only for keys).

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use view { Node, View, el, text }

record Level { value: f64 in 0...8 = 2.0 }
record State { v: f64 }
pub builder Dev { n: f64 in 0...1 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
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
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("level {st.v:.1}")]) }
}
"#;

fn device(kind: u32, json: &str) -> Event {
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
        value: json.to_owned(),
        under: vec![],
    }
}

fn gesture() -> Event {
    device(event::GESTURE, "")
}

/// A control change on channel 1: controller 74 at `v` of 127.
fn cc(v: u8) -> Event {
    device(event::MIDI, &format!(r#"{{"t": 10, "bytes": [176, 74, {v}]}}"#))
}

fn shows(patches: &[Patch], what: &str) -> bool {
    patches
        .iter()
        .any(|p| matches!(p, Patch::Text { text, .. } | Patch::TextNode { text, .. } if text == what))
}

fn open() -> Live {
    let mut live = Live::open("dev.bench", SOURCE).expect("opens").expect("has views");
    live.show(0);
    live
}

#[test]
fn a_control_change_is_scaled_to_the_controls_range_and_played_once_the_page_has_had_its_gesture() {
    let mut live = open();
    live.event(&gesture());
    let reply = live.event(&cc(127));
    assert!(shows(&reply.patches, "level 8.0"), "{:?}", reply.patches);
}

#[test]
fn nothing_plays_from_a_device_before_the_gesture_and_the_message_is_not_kept() {
    let mut live = open();
    assert!(live.event(&cc(127)).patches.is_empty(), "locked by the declared MIDI");
    live.event(&gesture());
    assert!(
        live.event(&cc(0))
            .patches
            .iter()
            .all(|p| !shows(std::slice::from_ref(p), "level 8.0"))
    );
}

#[test]
fn a_page_with_no_device_control_is_never_locked() {
    // a Control with only a target and no device plays at once: nothing to gate
    let plain = SOURCE.replace(", midi: .(cc: 74)", "");
    let mut live = Live::open("dev.bench", &plain).expect("opens").expect("views");
    live.show(0);
    assert!(
        live.event(&cc(127)).patches.is_empty(),
        "no Control takes MIDI: nothing is played"
    );
}

#[test]
fn a_message_that_is_not_json_or_a_short_one_plays_nothing() {
    let mut live = open();
    live.event(&gesture());
    assert!(live.event(&device(event::MIDI, "not json")).patches.is_empty());
    assert!(
        live.event(&device(event::MIDI, r#"{"t": 1, "bytes": [176]}"#))
            .patches
            .is_empty()
    );
}

#[test]
fn the_page_is_asked_to_listen_only_to_the_devices_a_control_takes() {
    let live = open();
    assert_eq!(
        live.devices(),
        Some(wb_abi::Request::Devices {
            gamepad: false,
            midi: true
        })
    );
    let plain = SOURCE.replace(", midi: .(cc: 74)", "");
    let live = Live::open("dev.bench", &plain).expect("opens").expect("views");
    assert_eq!(
        live.devices(),
        None,
        "no Control takes a device: the page asks for no MIDI"
    );
}

const PAD: &str = r#"bench 1
use view { Node, View, el, text }

record Pads { hold: bool }
record State { v: f64 }
pub builder Dev { n: f64 in 0...1 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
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

/// The page's `rawPad` sends the buttons as JSON booleans (`web/devices.js`), so the core must read those.
#[test]
fn a_gamepad_button_the_page_reports_as_a_json_boolean_is_played() {
    let mut live = Live::open("dev.bench", PAD).expect("opens").expect("views");
    live.show(0);
    live.event(&gesture());
    let reply = live.event(&device(event::GAMEPAD, r#"{"t": 10, "buttons": [true], "axes": []}"#));
    assert!(shows(&reply.patches, "hold 1.0"), "{:?}", reply.patches);
}
