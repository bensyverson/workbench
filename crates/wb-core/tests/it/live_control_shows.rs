//! `[control.shows]` on a single Program's page: a Control with `shows: (st) => st.<path>` shows the state's value
//! after each step, so a value the run moves some other way (here, a second Control that sets it) is not left stale.
//! A fixture of its own, no workbench's.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text }

record Level { value: f64 in 0...8 = 2.0 }
record Bump { value: bool }
record Held { depth: f64 = 1.0 }
record State { held: Held }
pub builder Dev { n: f64 in 0...4 = 1.0 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(held: Held()) }
  fn step(st: inout State, p: Dev, level: [Level max 4], bump: [Bump max 4]) {
    for l in level { st.held.depth = l.value }
    for b in bump { if b.value { st.held.depth = 7.0 } }
  }
}
pub let dev = Dev().n(1.0)

pub ui Dev {
  /// Level
  /// Moved by its slider, and by the bump.
  control level = .number(step: 0.5, shows: (st) => st.held.depth)
  /// Bump
  /// Sets the level to 7.
  control bump = .toggle()
  /// Readout
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("depth {st.held.depth:.1}")]) }
}
"#;

fn open() -> Live {
    Live::open("dev.bench", SOURCE).expect("opens").expect("has views")
}

fn ev(node: u32, kind: u32, value: &str) -> Event {
    Event {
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

fn index_of(live: &Live, name: &str) -> usize {
    live.views().iter().position(|v| v.name == name).expect(name)
}

fn node_with(patches: &[Patch], attr: &str, value: &str) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name, value: v } if name == attr && v == value => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no node with {attr}={value}: {patches:?}"))
}

/// The last `value` property the patches set on the range input.
fn range_value(patches: &[Patch], range: u32) -> Option<String> {
    patches.iter().rev().find_map(|p| match p {
        Patch::Prop { id, name, value } if *id == range && name == "value" => Some(value.clone()),
        _ => None,
    })
}

#[test]
fn a_control_with_shows_first_shows_the_states_value() {
    let mut live = open();
    let shown = live.show(index_of(&live, "controls"));
    let range = node_with(&shown, "type", "range");
    assert_eq!(
        range_value(&shown, range).as_deref(),
        Some("1"),
        "the state's depth, not the record's 2"
    );
}

#[test]
fn a_control_with_shows_follows_the_state_when_another_control_moves_it() {
    let mut live = open();
    let shown = live.show(index_of(&live, "controls"));
    let range = node_with(&shown, "type", "range");
    let check = node_with(&shown, "type", "checkbox");
    let r = live.event(&ev(check, event::CHANGE_VALUE, "true"));
    let mut now = r.patches;
    now.extend(live.tick().patches);
    assert_eq!(range_value(&now, range).as_deref(), Some("7"), "{now:?}");
}
