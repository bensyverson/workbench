//! `[control.to]` for every kind with a value (leaf klZGoG): a Control of any kind with `to:` previews and commits the
//! literal of its target's own type, as a number's does. A lens of its own, no founding example.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text }

record State { n: int }
enum Shape { disc, ring }
pub builder Dev {
  shape: Shape = .disc,
  title: String = "a",
  on: bool = false,
  pos: vec2 = vec2(0.0, 0.0),
  tint: vec3 = vec3(0.0, 0.0, 0.0),
}
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(n: 0) }
  fn step(st: inout State, p: Dev) {}
}
pub let dev = Dev().shape(.disc).title("a").on(false).pos(vec2(1.0, 2.0)).tint(vec3(0.0, 0.0, 0.0))

pub ui Dev {
  /// Shape
  control shapec = .choice(look: .menu, to: (p) => p.shape)
  /// Title
  control titlec = .text(to: (p) => p.title)
  /// On
  control onc = .toggle(to: (p) => p.on)
  /// Pos
  control posc = .vector(to: (p) => p.pos)
  /// Tint
  control tintc = .color(to: (p) => p.tint)
  /// Readout
  /// The Program's shape.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("title {p.title}")]) }
}
"#;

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

/// The nodes of the controls view that listen for a change, with the attributes the view gave each.
fn changers(shown: &[Patch]) -> Vec<(u32, Vec<(String, String)>)> {
    let ids: Vec<u32> = shown
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event } if *event == event::CHANGE_VALUE => Some(*id),
            _ => None,
        })
        .collect();
    ids.into_iter()
        .map(|id| {
            let attrs = shown
                .iter()
                .filter_map(|p| match p {
                    Patch::Attr { id: i, name, value } if *i == id => Some((name.clone(), value.clone())),
                    _ => None,
                })
                .collect();
            (id, attrs)
        })
        .collect()
}

fn has(attrs: &[(String, String)], name: &str, value: &str) -> bool {
    attrs.iter().any(|(n, v)| n == name && v == value)
}

/// The text in force after a change at the first node of the controls view with these attributes commits (one edit).
fn committed(attrs: &[(&str, &str)], kind: u32, value: &str) -> String {
    let mut live = Live::open("dev.bench", SOURCE).expect("opens").expect("has views");
    let at = live
        .views()
        .iter()
        .position(|v| v.name == "controls")
        .expect("controls");
    let shown = live.show(at);
    let nodes = changers(&shown);
    let (id, _) = nodes
        .iter()
        .find(|(_, a)| attrs.iter().all(|(n, v)| has(a, n, v)))
        .unwrap_or_else(|| panic!("no node with {attrs:?} among {nodes:?}"));
    let r = live.event(&ev(*id, kind, value));
    let commit = r
        .commit
        .unwrap_or_else(|| panic!("{value}: nothing committed; the page holds {}", live.in_force()));
    assert!(!commit.text.is_empty(), "the edit writes the literal");
    live.tick();
    live.in_force()
}

#[test]
fn a_toggle_commits_a_bool() {
    let now = committed(&[("type", "checkbox")], event::CHANGE_VALUE, "true");
    assert!(now.contains(".on(true)"), "{now}");
}

#[test]
fn a_text_commits_a_quoted_string() {
    let now = committed(&[("type", "text")], event::CHANGE_VALUE, "say \"hi\"");
    assert!(now.contains(".title(\"say \\\"hi\\\"\")"), "{now}");
}

#[test]
fn a_choice_commits_a_member() {
    let now = committed(&[], event::CHANGE_VALUE, "ring");
    assert!(now.contains(".shape(.ring)"), "{now}");
}

#[test]
fn a_color_commits_a_vec3() {
    let now = committed(&[("type", "color")], event::CHANGE_VALUE, "#ff0000");
    assert!(now.contains(".tint(vec3(1.0, 0.0, 0.0))"), "{now}");
}

#[test]
fn a_vector_commits_a_vec2() {
    let now = committed(&[("title", "x of Pos"), ("type", "number")], event::CHANGE_VALUE, "0.5");
    assert!(
        now.contains(".pos(vec2(0.5, 2.0))"),
        "x alone moved; y keeps the literal: {now}"
    );
}
