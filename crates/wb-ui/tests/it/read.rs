//! A render's result, a `Node` of `packages/view` as a bench-rt value, read into Rust nodes.

use crate::common;
use bench_eval::Val;
use wb_ui::node::{Color, GestureKind, Ink, Node, Transform, Value};
use wb_ui::read::{ReadError, Reader};

const SOURCE: &str = r#"bench 1
use view { Node, View, Extent, el, text, hex, grip, send, set, bind }

record Pick { node: int in 0...1000 }
record Named { value: String }
record Mark { n: int }
pub builder Cfg { size: [f64] }
pub language Cfg {
  fn init(p: Cfg) -> Mark { return Mark(n: 0) }
  fn step(st: inout Mark, p: Cfg, pick: [Pick max 4], name: [Named max 4]) {}
}
pub ui Cfg {
  /// pick
  control pick = .record
  control name = .text()
}
pub let cfg = Cfg().size(1.0)

fn plain() -> Node {
  return el(.div, .(class: "a b", title: "t"), [
    text("hi <b>"),
    el(.span, .(weight: .bold, face: .mono), []),
  ])
}

fn shapes() -> Node {
  return el(.svg, .(), [
    el(.circle, .(cx: 1.5, cy: -2.0, r: 3.0, fill: hex(0xff8000), stroke: .ink(of: .accent), opacity: 0.5), []),
    el(.polyline, .(points: [vec2(0.0, 1.0), vec2(2.0, 3.0)], dash: [4.0, 2.0], cap: .round), []),
    el(.g, .(transform: [.translate(x: 1.0, y: 2.0), .rotate(degrees: 30.0), .scale(x: 2.0, y: 2.0)]), []),
    el(.text, .(at: vec2(5.0, 6.0), dx: 4.0, anchor: .middle, fill: .noPaint), [text("x")]),
  ])
}

fn gestures_p(p: Cfg) -> Node {
  return el(.div, .(on: send(pick, Pick(node: 1))), [
    el(.circle, .(at: vec2(0.0, 0.0), r: 4.0, on: grip(.length(to: p.size[0], axis: vec2(0.0, 1.0)))), []),
    el(.input, .(kind: .range, checked: true, min: 0.0, max: 9.0, on: bind(p.size[0])), []),
    el(.span, .(key: "k1", on: set(p.size[0], 2.0)), []),
  ])
}
fn gestures() -> Node { return gestures_p(cfg) }

fn extent_up() -> Extent {
  return Extent(min: vec2(-1.0, -2.0), max: vec2(3.0, 4.0), y: .up)
}

fn extent_down() -> Extent {
  return Extent(min: vec2(0.0, 0.0), max: vec2(10.0, 5.0))
}
"#;

fn read(name: &str) -> Node {
    let ck = common::checked(SOURCE);
    let v = common::run(&ck, name);
    Reader::new(&ck).node(&v).unwrap_or_else(|e| panic!("{e:?}"))
}

fn el(n: &Node) -> &wb_ui::node::Element {
    match n {
        Node::El(e) => e,
        Node::Text(t) => panic!("text {t}"),
        Node::Surface(_) => panic!("a surface"),
        Node::Image(_) => panic!("an image"),
    }
}

#[test]
fn an_element_and_its_text_are_read_with_their_attributes() {
    let n = read("plain");
    let div = el(&n);
    assert_eq!(div.tag.name(), "div");
    assert_eq!(div.attrs.get("class"), Some(&Value::Str("a b".into())));
    assert_eq!(div.attrs.get("title"), Some(&Value::Str("t".into())));
    assert_eq!(div.attrs.get("id"), None);
    assert_eq!(div.kids.len(), 2);
    assert!(matches!(&div.kids[0], Node::Text(t) if t == "hi <b>"));
    let span = el(&div.kids[1]);
    assert_eq!(span.attrs.get("weight"), Some(&Value::Member("bold".into())));
    assert_eq!(span.attrs.get("face"), Some(&Value::Member("mono".into())));
    assert!(span.attrs.get("on").is_none(), "an attribute left out is absent");
}

#[test]
fn numbers_colors_lists_and_transforms_are_typed() {
    let n = read("shapes");
    let kids = &el(&n).kids;
    let circle = el(&kids[0]);
    assert_eq!(circle.attrs.get("cx"), Some(&Value::Num(1.5)));
    assert_eq!(circle.attrs.get("cy"), Some(&Value::Num(-2.0)));
    assert_eq!(circle.attrs.get("opacity"), Some(&Value::Num(0.5)));
    assert_eq!(circle.attrs.get("stroke"), Some(&Value::Color(Color::Ink(Ink::Accent))));
    let Some(Value::Color(Color::Rgb { r, g, b, a })) = circle.attrs.get("fill") else {
        panic!("fill")
    };
    assert_eq!((*r, *a), (1.0, 1.0));
    assert!((g - 128.0 / 255.0).abs() < 1e-12 && *b == 0.0);
    let line = el(&kids[1]);
    assert_eq!(
        line.attrs.get("points"),
        Some(&Value::Points(vec![[0.0, 1.0], [2.0, 3.0]]))
    );
    assert_eq!(line.attrs.get("dash"), Some(&Value::Nums(vec![4.0, 2.0])));
    assert_eq!(line.attrs.get("cap"), Some(&Value::Member("round".into())));
    let g = el(&kids[2]);
    assert_eq!(
        g.attrs.get("transform"),
        Some(&Value::Transforms(vec![
            Transform::Translate(1.0, 2.0),
            Transform::Rotate(30.0),
            Transform::Scale(2.0, 2.0)
        ]))
    );
    let label = el(&kids[3]);
    assert_eq!(label.attrs.get("at"), Some(&Value::Vec2([5.0, 6.0])));
    assert_eq!(label.attrs.get("fill"), Some(&Value::Color(Color::NoPaint)));
    assert_eq!(label.attrs.get("anchor"), Some(&Value::Member("middle".into())));
}

#[test]
fn gestures_keep_their_kind_and_their_value_for_the_leaves_that_play_them() {
    let n = read("gestures");
    let root = el(&n);
    let kinds: Vec<Option<GestureKind>> = root
        .kids
        .iter()
        .map(|k| match el(k).attrs.get("on") {
            Some(Value::Gesture(g)) => Some(g.kind),
            _ => None,
        })
        .collect();
    assert_eq!(
        kinds,
        vec![Some(GestureKind::Grip), Some(GestureKind::Bind), Some(GestureKind::Set)]
    );
    let Some(Value::Gesture(send)) = root.attrs.get("on") else {
        panic!("on")
    };
    assert_eq!(send.kind, GestureKind::Send);
    assert!(matches!(send.val, Val::Case(_)), "the value is kept as the run made it");
    assert_eq!(el(&root.kids[1]).attrs.get("checked"), Some(&Value::Bool(true)));
    assert_eq!(
        el(&root.kids[1]).attrs.get("kind"),
        Some(&Value::Member("range".into()))
    );
    assert_eq!(el(&root.kids[2]).attrs.get("key"), Some(&Value::Str("k1".into())));
}

#[test]
fn an_extent_reads_its_corners_and_which_way_y_runs() {
    let ck = common::checked(SOURCE);
    let up = Reader::new(&ck).extent(&common::run(&ck, "extent_up")).expect("extent");
    assert_eq!((up.min, up.max, up.y_up), ([-1.0, -2.0], [3.0, 4.0], true));
    let down = Reader::new(&ck)
        .extent(&common::run(&ck, "extent_down"))
        .expect("extent");
    assert!(!down.y_up);
    assert!(down.is_box());
}

#[test]
fn a_value_that_is_no_node_is_refused() {
    let ck = common::checked(SOURCE);
    assert!(matches!(
        Reader::new(&ck).node(&Val::Int(3)),
        Err(ReadError::NotANode(_))
    ));
    assert!(matches!(
        Reader::new(&ck).extent(&Val::Int(3)),
        Err(ReadError::NotAnExtent(_))
    ));
}
