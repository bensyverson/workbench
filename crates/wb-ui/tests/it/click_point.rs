//! A click reports where it happened (`[gesture.send]`): `route_in` fills the one `point2 @ <F>` field of a `send`'s record
//! with the press's frame point, as a drag's record is filled (a plain `vec2` is never a point), and leaves every other field as written. With no extent, or
//! with no such field (none, or two points: which one is meant is a guess), the record is what the view wrote.

use crate::common;
use bench_eval::{Budget, Program};
use wb_abi::Event;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_ui::control_input::{Routed, route, route_in};
use wb_ui::controls::{Control, Field, Record};
use wb_ui::lower::Options;
use wb_ui::node::Extent;
use wb_ui::play::Phase;
use wb_ui::read::Reader;
use wb_ui::view::View;

const SOURCE: &str = r#"bench 1
use view { Node, Extent, View, el, send }

frame Plane: 2

record Drop { tag: int in 0...9, to: point2 @ Plane = vec2(7.0, 7.0) }
record Pair { a: vec2 = vec2(1.0, 1.0), b: vec2 = vec2(2.0, 2.0) }
record Dir { tag: int in 0...9, dir: vec2 = vec2(0.0, -1.0) }
record Mixed { at: point2 @ Plane = vec2(7.0, 7.0), dir: vec2 = vec2(0.0, -1.0) }
record Twin { a: point2 @ Plane = vec2(1.0, 1.0), b: point2 @ Plane = vec2(2.0, 2.0) }
record Bare { tag: int in 0...9 }
record St { n: int }
pub builder Cfg { title: String = "a" }
pub language Cfg {
  fn init(p: Cfg) -> St { return St(n: 0) }
  fn step(st: inout St, p: Cfg, drop: [Drop max 4], pair: [Pair max 4], dir: [Dir max 4], mixed: [Mixed max 4], twin: [Twin max 4], bare: [Bare max 4]) {}
}
pub ui Cfg {
  control drop = .record
  control pair = .record
  control dir = .record
  control mixed = .record
  control twin = .record
  control bare = .record
  fn one(st: St, p: Cfg, v: View) -> Node { return el(.div, .(on: send(drop, Drop(tag: 3))), []) }
  fn two(st: St, p: Cfg, v: View) -> Node { return el(.div, .(on: send(pair, Pair())), []) }
  fn aimed(st: St, p: Cfg, v: View) -> Node { return el(.div, .(on: send(dir, Dir(tag: 1))), []) }
  fn blend(st: St, p: Cfg, v: View) -> Node { return el(.div, .(on: send(mixed, Mixed())), []) }
  fn pair2(st: St, p: Cfg, v: View) -> Node { return el(.div, .(on: send(twin, Twin())), []) }
  fn plain(st: St, p: Cfg, v: View) -> Node { return el(.div, .(on: send(bare, Bare(tag: 5))), []) }
}
pub let cfg = Cfg()

fn st() -> St { return St(n: 0) }
fn vw() -> View { return View(time: 0.0, paused: false, live: true, extent: none) }
"#;

fn click(view: &View, at: [f32; 2], size: [f32; 2]) -> Event {
    let id = view.dom().expect("shown").id;
    Event {
        node: id,
        target: id,
        kind: event::ACTIVATE,
        mods: 0,
        pointer: 0,
        x: at[0],
        y: at[1],
        box_w: size[0],
        box_h: size[1],
        value: String::new(),
        under: Vec::new(),
    }
}

fn routed(entry: &str, extent: Option<&Extent>) -> Option<Routed> {
    let ck = common::checked(SOURCE);
    let node = Reader::new(&ck).node(&common::run_view(&ck, entry)).expect("node");
    let mut view = View::new(7, VIEW_NODE_BASE, 1000);
    view.render(&node, None, &Options::default()).expect("renders");
    let mut program = Program::build(&ck, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    let controls: Vec<Control> = ["drop", "pair", "dir", "mixed", "twin", "bare"]
        .iter()
        .map(|n| {
            Control::read(
                &ck,
                &program.control_decl(program.ui_items()[0].root, n).unwrap().unwrap(),
            )
            .expect("reads")
        })
        .collect();
    let ev = click(&view, [25.0, 10.0], [100.0, 50.0]);
    route_in(&ck, &view, &controls, &ev, extent).expect("routes")
}

fn record_of(r: Option<Routed>) -> Record {
    match r {
        Some(Routed::Control { record, phase, .. }) => {
            assert_eq!(phase, Phase::Commit);
            record
        }
        other => panic!("a control record: {other:?}"),
    }
}

fn extent(y_up: bool) -> Extent {
    Extent {
        min: [0.0, 0.0],
        max: [200.0, 100.0],
        y_up,
        fit: Default::default(),
    }
}

#[test]
fn a_click_fills_the_point_field_with_the_frame_point_and_keeps_the_written_fields() {
    let r = record_of(routed("one", Some(&extent(false))));
    assert_eq!(r.get("tag"), Some(&Field::Int(3)));
    // 25 of 100 pixels across a frame 200 wide, 10 of 50 down a frame 100 tall
    assert_eq!(r.get("to"), Some(&Field::Vec(vec![50.0, 20.0])));
}

#[test]
fn a_frame_whose_y_runs_up_flips_the_point() {
    let r = record_of(routed("one", Some(&extent(true))));
    assert_eq!(r.get("to"), Some(&Field::Vec(vec![50.0, 80.0])));
}

#[test]
fn with_no_extent_the_record_is_as_written() {
    let r = record_of(routed("one", None));
    assert_eq!(r.get("to"), Some(&Field::Vec(vec![7.0, 7.0])));
    assert_eq!(r.get("tag"), Some(&Field::Int(3)));
}

#[test]
fn two_plain_vectors_are_no_point_field_and_stay_as_written() {
    let r = record_of(routed("two", Some(&extent(false))));
    assert_eq!(r.get("a"), Some(&Field::Vec(vec![1.0, 1.0])));
    assert_eq!(r.get("b"), Some(&Field::Vec(vec![2.0, 2.0])));
}

#[test]
fn a_plain_vec2_is_no_point_even_alone_and_keeps_its_value() {
    let r = record_of(routed("aimed", Some(&extent(false))));
    assert_eq!(r.get("dir"), Some(&Field::Vec(vec![0.0, -1.0])));
}

#[test]
fn a_point_field_is_filled_beside_a_plain_vec2_that_keeps_its_value() {
    let r = record_of(routed("blend", Some(&extent(false))));
    assert_eq!(r.get("at"), Some(&Field::Vec(vec![50.0, 20.0])));
    assert_eq!(r.get("dir"), Some(&Field::Vec(vec![0.0, -1.0])));
}

#[test]
fn two_point_fields_are_no_point_and_stay_as_written() {
    let r = record_of(routed("pair2", Some(&extent(false))));
    assert_eq!(r.get("a"), Some(&Field::Vec(vec![1.0, 1.0])));
    assert_eq!(r.get("b"), Some(&Field::Vec(vec![2.0, 2.0])));
}

#[test]
fn a_record_with_no_vector_is_as_written() {
    let r = record_of(routed("plain", Some(&extent(false))));
    assert_eq!(r.get("tag"), Some(&Field::Int(5)));
    assert_eq!(r.0.len(), 1);
}

#[test]
fn route_is_route_in_with_no_extent() {
    let ck = common::checked(SOURCE);
    let node = Reader::new(&ck).node(&common::run_view(&ck, "one")).expect("node");
    let mut view = View::new(7, VIEW_NODE_BASE, 1000);
    view.render(&node, None, &Options::default()).expect("renders");
    let mut program = Program::build(&ck, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    let controls = vec![
        Control::read(
            &ck,
            &program
                .control_decl(program.ui_items()[0].root, "drop")
                .unwrap()
                .unwrap(),
        )
        .expect("reads"),
    ];
    let ev = click(&view, [25.0, 10.0], [100.0, 50.0]);
    assert_eq!(
        route(&ck, &view, &controls, &ev).expect("routes"),
        route_in(&ck, &view, &controls, &ev, None).expect("routes")
    );
}
