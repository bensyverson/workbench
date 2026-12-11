//! `send` on a native control (`[gesture.one]`, `[gesture.send]`, `[attr.input]`): a `.button` may send, since a click
//! is all a button does, and the page delivers its click as the send. `.input`, `.select` and `.textarea` have a value
//! of their own that they play or bind, so a `send` on them is a finding of the render check.

use crate::common;
use bench_eval::{Budget, Program};
use wb_abi::Event;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_ui::control_input::{Routed, route};
use wb_ui::controls::{Control, Field, Record};
use wb_ui::findings::misplaced;
use wb_ui::lower::{Options, lower};
use wb_ui::play::Phase;
use wb_ui::read::Reader;
use wb_ui::view::View;

const SOURCE: &str = r#"bench 1
use view { Node, View, el, text, send }

record Pick { node: int in 0...9 }
record St { n: int }
pub builder Cfg { title: String = "a" }
pub language Cfg {
  fn init(p: Cfg) -> St { return St(n: 0) }
  fn step(st: inout St, p: Cfg, pick: [Pick max 4]) {}
}
pub ui Cfg {
  /// pick
  control pick = .record
  fn button(st: St, p: Cfg, v: View) -> Node { return el(.button, .(on: send(pick, Pick(node: 3))), [text("three")]) }
  fn input(st: St, p: Cfg, v: View) -> Node { return el(.input, .(kind: .text, on: send(pick, Pick(node: 3))), []) }
  fn select(st: St, p: Cfg, v: View) -> Node { return el(.select, .(on: send(pick, Pick(node: 3))), []) }
  fn textarea(st: St, p: Cfg, v: View) -> Node { return el(.textarea, .(on: send(pick, Pick(node: 3))), []) }
}
pub let cfg = Cfg()

fn st() -> St { return St(n: 0) }
fn vw() -> View { return View(time: 0.0, paused: false, live: true, extent: none) }
"#;

fn node_of(ck: &bench_check::Checked, name: &str) -> wb_ui::node::Node {
    Reader::new(ck).node(&common::run_view(ck, name)).expect("node")
}

#[test]
fn a_button_that_sends_is_no_finding_and_a_click_on_it_sends_the_record() {
    let ck = common::checked(SOURCE);
    let node = node_of(&ck, "button");
    assert_eq!(misplaced(&node), vec![]);
    let d = lower(&node, &Options::default());
    assert_eq!(d.listens, vec![event::POINTER_DOWN, event::ACTIVATE]);
    let mut view = View::new(7, VIEW_NODE_BASE, 1000);
    view.render(&node, None, &Options::default()).expect("renders");
    let button = view.dom().expect("shown").id;
    let click = Event {
        node: button,
        target: button,
        kind: event::ACTIVATE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: String::new(),
        under: Vec::new(),
    };
    let mut program = Program::build(&ck, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    let decl = program
        .control_decl(program.ui_items()[0].root, "pick")
        .unwrap()
        .unwrap();
    let controls = vec![Control::read(&ck, &decl).expect("pick reads")];
    assert_eq!(
        route(&ck, &view, &controls, &click).expect("routes"),
        Some(Routed::Control {
            control: "pick".into(),
            record: Record::new().with("node", Field::Int(3)),
            phase: Phase::Commit,
        })
    );
}

#[test]
fn the_render_check_refuses_a_send_on_an_input_a_select_and_a_textarea() {
    let ck = common::checked(SOURCE);
    for name in ["input", "select", "textarea"] {
        let found = misplaced(&node_of(&ck, name));
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        assert_eq!(found[0].code, "W007", "{name}");
        assert!(found[0].message.contains("`send`"), "{name}: {}", found[0].message);
    }
}
