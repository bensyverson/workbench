//! A `select` a view lists itself (`[gesture.options]`): one `option` per choice, each a `set` of the target, the one
//! in force `checked:`. Lowered, each option's `value` is its place, the checked one is `selected`, and the select
//! forwards `change`; a change routes to the picked option's `set`, as a click on a `set` row does. The render check
//! holds the spelling: an option sits in a select and sends only a `set`, and a select lists its own options or binds
//! a target, never both.

use crate::common;
use wb_abi::Event;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_ui::control_input::{Routed, route};
use wb_ui::controls::Field;
use wb_ui::dom::DomNode;
use wb_ui::findings::misplaced;
use wb_ui::lower::{Options, lower};
use wb_ui::play::Phase;
use wb_ui::read::Reader;
use wb_ui::view::View;

const PICKER: &str = r#"bench 1
use "view" { Node, el, text, set, bind }

record Surf { radius: f64 = 1.0, glass: String = "air" }
record Mark { n: int }
pub builder Cfg { surface: [Surf], title: String = "a" }
pub language Cfg {
  fn init(p: Cfg) -> Mark { return Mark(n: 0) }
  fn step(st: inout Mark, p: Cfg) {}
}
pub let cfg = Cfg().surface(radius: 1.0, glass: "BK7")

fn row(p: Cfg, now: String, g: String) -> Node {
  return el(.option, .(checked: g == now, on: set(p.surface[0].glass, g)), [text("{g} glass")])
}
fn picker_p(p: Cfg) -> Node {
  return el(.select, .(), ["air", "BK7", "F2"].map((g) => row(p, p.surface[0].glass, g)))
}
fn picker() -> Node { return picker_p(cfg) }

fn loose_p(p: Cfg) -> Node { return el(.div, .(), [el(.option, .(on: set(p.title, "b")), [text("b")])]) }
fn loose() -> Node { return loose_p(cfg) }
fn bound_rows_p(p: Cfg) -> Node {
  return el(.select, .(on: bind(p.title)), [el(.option, .(on: set(p.title, "b")), [text("b")])])
}
fn bound_rows() -> Node { return bound_rows_p(cfg) }
fn clicky_p(p: Cfg) -> Node { return el(.select, .(), [el(.option, .(on: bind(p.title)), [text("b")])]) }
fn clicky() -> Node { return clicky_p(cfg) }
"#;

fn node_of(ck: &bench_check::Checked, name: &str) -> wb_ui::node::Node {
    Reader::new(ck).node(&common::run(ck, name)).expect("node")
}

fn change(node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind: event::CHANGE_VALUE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: Vec::new(),
    }
}

#[test]
fn a_select_of_set_rows_lowers_to_options_valued_by_place_with_the_checked_one_selected() {
    let ck = common::checked(PICKER);
    let d = lower(&node_of(&ck, "picker"), &Options::default());
    assert_eq!(
        d.markup(),
        r#"<select><option value="0">air glass</option><option selected="" value="1">BK7 glass</option><option value="2">F2 glass</option></select>"#
    );
    let selected: Vec<Option<&str>> = d
        .kids
        .iter()
        .map(|o| o.props.get("selected").map(String::as_str))
        .collect();
    assert_eq!(selected, vec![Some("false"), Some("true"), Some("false")]);
    // the select forwards the pick; an option inside it forwards nothing of its own (a click on it is the select's)
    assert_eq!(d.listens, vec![event::CHANGE_VALUE]);
    assert!(d.kids.iter().all(|o: &DomNode| o.listens.is_empty()));
    // a select with no options of its own and no target still lists nothing: the kit fills only a bound one
    let empty = lower(&wb_ui::node::Node::el("select", vec![], vec![]), &Options::default());
    assert!(empty.kids.is_empty() && empty.listens.is_empty());
}

#[test]
fn a_pick_on_the_select_writes_the_picked_options_value_to_its_target() {
    let ck = common::checked(PICKER);
    let mut view = View::new(7, VIEW_NODE_BASE, 1000);
    view.render(&node_of(&ck, "picker"), None, &Options::default())
        .expect("renders");
    let select = view.dom().expect("shown").id;
    let r = route(&ck, &view, &[], &change(select, "2")).expect("routes");
    assert_eq!(
        r,
        Some(Routed::Target {
            address: "cfg.surface[0].glass".into(),
            value: Field::Str("F2".into()),
            phase: Phase::Commit,
        })
    );
    // a value that is no option's place sends nothing
    assert_eq!(route(&ck, &view, &[], &change(select, "9")).expect("routes"), None);
    assert_eq!(route(&ck, &view, &[], &change(select, "x")).expect("routes"), None);
}

#[test]
fn the_render_check_holds_an_option_to_a_select_of_set_rows() {
    let ck = common::checked(PICKER);
    // what must still work: a select of set rows, `checked:` on each, is no finding
    assert_eq!(misplaced(&node_of(&ck, "picker")), vec![]);
    for (name, says) in [
        ("loose", "inside a `.select`"),
        ("bound_rows", "lists its target's options"),
        ("clicky", "`set`"),
    ] {
        let found = misplaced(&node_of(&ck, name));
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        assert_eq!(found[0].code, "W007", "{name}");
        assert!(found[0].message.contains(says), "{name}: {}", found[0].message);
    }
}
