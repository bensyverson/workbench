//! VIEWS.md `[control.auto]` on the page (leaf vbO7WN): a Control with `to:` on an optional target draws an auto checkbox.
//! Checking it commits `none`, unchecking commits the value the field shows (the Program's pick, by `shows:`), and a
//! drag or a typed value while auto commits that value. A sensor of its own, no founding example.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use "view" { Node, View, el, text }

record State { diag: f64 }
pub builder Cam {
  diag: f64 in 5...120?,
}
pub language Cam {
  fn clock(p: Cam) -> Clock { return .demand }
  fn init(p: Cam) -> State { return State(diag: p.diag ?? 28.35) }
  fn step(st: inout State, p: Cam) {}
}
pub let cam = Cam().diag(none)

pub ui Cam {
  /// Diagonal
  control diagc = .number(to: (p) => p.diag, shows: (st) => st.diag, step: 0.01, unit: "mm")
  /// Readout
  fn readout(st: State, p: Cam, v: View) -> Node { return el(.div, .(), [text("diag {st.diag}")]) }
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

/// A node of the form: its id, and its attributes and properties by name.
type Node = (u32, Vec<(String, String)>);

/// Each node of the shown patches that listens for a change, with its attributes and properties.
fn changers(shown: &[Patch]) -> Vec<Node> {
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
                    Patch::Attr { id: i, name, value } | Patch::Prop { id: i, name, value } if *i == id => {
                        Some((name.clone(), value.clone()))
                    }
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

fn open(source: &str) -> (Live, Vec<Node>) {
    let mut live = Live::open("cam.bench", source).expect("opens").expect("has views");
    let at = live
        .views()
        .iter()
        .position(|v| v.name == "controls")
        .expect("controls");
    let shown = live.show(at);
    let nodes = changers(&shown);
    (live, nodes)
}

fn node(nodes: &[Node], ty: &str) -> Node {
    nodes
        .iter()
        .find(|(_, a)| has(a, "type", ty))
        .cloned()
        .unwrap_or_else(|| panic!("no {ty} among {nodes:?}"))
}

/// The text in force after `value` at the form's input of type `ty` commits, from `source`.
fn committed(source: &str, ty: &str, value: &str) -> String {
    let (mut live, nodes) = open(source);
    let (id, _) = node(&nodes, ty);
    let r = live.event(&ev(id, event::CHANGE_VALUE, value));
    let commit = r
        .commit
        .unwrap_or_else(|| panic!("{value}: nothing committed; the page holds {}", live.in_force()));
    assert!(!commit.text.is_empty(), "the edit writes the literal");
    live.tick();
    live.in_force()
}

#[test]
fn while_auto_the_box_is_checked_and_the_field_shows_the_programs_pick() {
    let (_, nodes) = open(SOURCE);
    let (_, auto) = node(&nodes, "checkbox");
    assert!(has(&auto, "checked", "true"), "{auto:?}");
    let (_, number) = node(&nodes, "number");
    assert!(has(&number, "value", "28.35"), "{number:?}");
    // with a value written the box is clear and the field shows the value
    let (_, nodes) = open(&SOURCE.replace(".diag(none)", ".diag(30.0)"));
    let (_, auto) = node(&nodes, "checkbox");
    assert!(!has(&auto, "checked", "true"), "{auto:?}");
    let (_, number) = node(&nodes, "number");
    assert!(has(&number, "value", "30"), "{number:?}");
}

#[test]
fn unchecking_auto_commits_the_value_shown() {
    let now = committed(SOURCE, "checkbox", "false");
    assert!(now.contains(".diag(28.35)"), "{now}");
}

#[test]
fn checking_auto_commits_none() {
    let now = committed(&SOURCE.replace(".diag(none)", ".diag(30.0)"), "checkbox", "true");
    assert!(now.contains(".diag(none)"), "{now}");
}

#[test]
fn typing_while_auto_commits_the_value() {
    let now = committed(SOURCE, "number", "40");
    assert!(now.contains(".diag(40.0)"), "{now}");
}
