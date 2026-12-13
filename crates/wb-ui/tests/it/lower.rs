//! Typed nodes lowered to the strings the browser reads: each attribute by the table's DOM name, the
//! CSS ones in one `style`, colors and enums as the browser spells them, and the event kinds a
//! node's gestures ask the page to forward.

use crate::common;
use wb_abi::schema::event;
use wb_ui::dom::DomNode;
use wb_ui::lower::{FACE_MONO, Options, lower};
use wb_ui::node::{Color, Ink, Node, Transform, Value};
use wb_ui::read::Reader;

fn num(x: f64) -> Value {
    Value::Num(x)
}
fn member(s: &str) -> Value {
    Value::Member(s.into())
}
fn low(n: &Node) -> DomNode {
    lower(n, &Options::default())
}

#[test]
fn svg_attributes_are_written_under_their_dom_names() {
    let n = Node::el(
        "circle",
        vec![
            ("cx", num(1.5)),
            ("cy", num(-2.0)),
            ("r", num(3.0)),
            (
                "fill",
                Value::Color(Color::Rgb {
                    r: 1.0,
                    g: 128.0 / 255.0,
                    b: 0.0,
                    a: 1.0,
                }),
            ),
            ("stroke", Value::Color(Color::Ink(Ink::Accent))),
            ("strokeWidth", num(2.0)),
            ("opacity", num(0.5)),
            ("dash", Value::Nums(vec![4.0, 2.0])),
            ("cap", member("round")),
            ("join", member("bevel")),
        ],
        vec![],
    );
    assert_eq!(
        low(&n).markup(),
        r##"<circle cx="1.5" cy="-2" fill="#ff8000" opacity="0.5" r="3" stroke="#005cc5" stroke-dasharray="4 2" stroke-linecap="round" stroke-linejoin="bevel" stroke-width="2"></circle>"##
    );
    let none = Node::el(
        "rect",
        vec![
            ("fill", Value::Color(Color::NoPaint)),
            ("stroke", Value::Color(Color::Current)),
        ],
        vec![],
    );
    assert_eq!(
        low(&none).markup(),
        r#"<rect fill="none" stroke="currentColor"></rect>"#
    );
}

#[test]
fn lists_and_transforms_are_written_as_svg_reads_them() {
    let n = Node::el(
        "polyline",
        vec![
            ("points", Value::Points(vec![[0.0, 1.0], [2.5, -3.0]])),
            (
                "transform",
                Value::Transforms(vec![
                    Transform::Translate(1.0, 2.0),
                    Transform::Rotate(30.0),
                    Transform::Scale(2.0, 0.5),
                ]),
            ),
        ],
        vec![],
    );
    assert_eq!(
        low(&n).markup(),
        r#"<polyline points="0,1 2.5,-3" transform="translate(1 2) rotate(30) scale(2 0.5)"></polyline>"#
    );
}

#[test]
fn css_attributes_share_one_style_and_a_written_style_comes_last() {
    let n = Node::el(
        "div",
        vec![
            ("color", Value::Color(Color::Ink(Ink::Ink))),
            ("background", Value::Color(Color::NoPaint)),
            ("weight", member("bold")),
            ("face", member("mono")),
            ("opacity", num(0.25)),
            ("style", Value::Str("padding: 2px".into())),
            ("class", Value::Str("k".into())),
        ],
        vec![],
    );
    assert_eq!(
        low(&n).markup(),
        format!(
            r#"<div class="k" style="color:#181818;background:transparent;opacity:0.25;font-weight:bold;font-family:{FACE_MONO};padding: 2px"></div>"#
        )
    );
}

#[test]
fn text_is_data_and_is_escaped_only_in_the_markup_a_test_reads() {
    let n = Node::el(
        "p",
        vec![],
        vec![Node::text("a < b & \"c\""), Node::el("br", vec![], vec![])],
    );
    let d = low(&n);
    assert_eq!(d.markup(), "<p>a &lt; b &amp; &quot;c&quot;<br></br></p>");
    assert!(matches!(&d.kids[0].kind, wb_ui::dom::Kind::Text(t) if t == "a < b & \"c\""));
}

#[test]
fn native_controls_write_their_state_as_attributes_and_properties() {
    let n = Node::el(
        "input",
        vec![
            ("kind", member("range")),
            ("min", num(0.0)),
            ("max", num(9.0)),
            ("step", num(0.5)),
            ("checked", Value::Bool(true)),
            ("disabled", Value::Bool(false)),
            ("placeholder", Value::Str("p".into())),
            ("maxLength", Value::Int(12)),
        ],
        vec![],
    );
    let d = low(&n);
    assert_eq!(
        d.markup(),
        r#"<input checked="" max="9" maxlength="12" min="0" placeholder="p" step="0.5" type="range"></input>"#
    );
    assert_eq!(d.props.get("checked").map(String::as_str), Some("true"));
    let off = Node::el(
        "input",
        vec![("kind", member("checkbox")), ("checked", Value::Bool(false))],
        vec![],
    );
    let d = low(&off);
    assert_eq!(d.markup(), r#"<input type="checkbox"></input>"#);
    assert_eq!(d.props.get("checked").map(String::as_str), Some("false"));
}

#[test]
fn the_kits_own_attributes_are_not_the_doms() {
    let n = Node::el(
        "g",
        vec![
            ("at", Value::Vec2([1.0, 2.0])),
            ("from", Value::Vec2([0.0, 0.0])),
            ("key", Value::Str("k".into())),
        ],
        vec![],
    );
    let d = low(&n);
    assert_eq!(d.markup(), "<g></g>");
    assert_eq!(d.key.as_deref(), Some("k"));
}

#[test]
fn svg_elements_are_made_in_the_svg_namespace_and_html_ones_inside_a_foreign_object_are_not() {
    let n = Node::el(
        "svg",
        vec![],
        vec![Node::el("foreignObject", vec![], vec![Node::el("div", vec![], vec![])])],
    );
    let d = low(&n);
    let svg = |n: &DomNode| matches!(&n.kind, wb_ui::dom::Kind::Element { svg, .. } if *svg);
    assert!(svg(&d) && svg(&d.kids[0]) && !svg(&d.kids[0].kids[0]));
}

#[test]
fn elements_are_numbered_in_document_order_from_one() {
    let n = Node::el(
        "div",
        vec![],
        vec![
            Node::el("p", vec![], vec![Node::text("t")]),
            Node::el("p", vec![], vec![]),
        ],
    );
    let d = low(&n);
    assert_eq!((d.src, d.kids[0].src, d.kids[1].src), (1, 2, 3));
}

#[test]
fn a_shown_value_comes_from_the_caller_as_a_property() {
    let n = Node::el("input", vec![("kind", member("text"))], vec![]);
    let d = lower(
        &n,
        &Options {
            value_of: Some(&|e: &wb_ui::node::Element| (e.tag.name() == "input").then(|| "hello".to_owned())),
            ..Options::default()
        },
    );
    assert_eq!(d.props.get("value").map(String::as_str), Some("hello"));
}

#[test]
fn a_bound_inputs_range_comes_from_the_caller_unless_the_element_names_it() {
    use wb_ui::lower::InputRange;
    let ranged = |e: &wb_ui::node::Element| {
        (e.tag.name() == "input").then_some(InputRange {
            min: Some(0.0),
            max: Some(10.0),
            step: Some(1.0),
        })
    };
    let opts = Options {
        range_of: Some(&ranged),
        ..Options::default()
    };
    let bare = lower(&Node::el("input", vec![("kind", member("range"))], vec![]), &opts);
    let get = |d: &DomNode, k: &str| d.attrs.get(k).cloned();
    assert_eq!(
        (get(&bare, "min"), get(&bare, "max"), get(&bare, "step")),
        (Some("0".into()), Some("10".into()), Some("1".into()))
    );
    let own = Node::el(
        "input",
        vec![("kind", member("range")), ("min", Value::Num(2.0))],
        vec![],
    );
    let own = lower(&own, &opts);
    assert_eq!(
        (get(&own, "min"), get(&own, "max")),
        (Some("2".into()), Some("10".into()))
    );
    let div = lower(&Node::el("div", vec![], vec![]), &opts);
    assert_eq!(get(&div, "min"), None);
}

/// Gestures made by a real run, so each case is the package's own.
const GESTURES: &str = r#"bench 1
use view { Node, el, grip, send, set, bind, play, drag, over }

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

fn gestures_p(p: Cfg) -> [Node] {
  return [
    el(.circle, .(on: grip(.length(to: p.size[0], axis: vec2(0.0, 1.0)))), []),
    el(.span, .(on: send(pick, Pick(node: 1))), []),
    el(.span, .(on: set(p.size[0], 2.0)), []),
    el(.input, .(kind: .range, on: bind(p.size[0])), []),
    el(.input, .(kind: .checkbox, on: set(p.size[0], 2.0)), []),
    el(.input, .(kind: .text, on: play(name, "x")), []),
    el(.div, .(drag: drag(pick, Pick(node: 1)), over: over(3)), []),
    el(.div, .(), []),
  ]
}
fn gestures() -> [Node] { return gestures_p(cfg) }
"#;

#[test]
fn a_gesture_asks_the_page_for_the_events_it_needs() {
    let ck = common::checked(GESTURES);
    let v = common::run(&ck, "gestures");
    let bench_rt::Val::List(ref items) = v else {
        panic!("list")
    };
    let reader = Reader::new(&ck);
    let listens: Vec<Vec<u32>> = items
        .iter()
        .map(|i| low(&reader.node(i).expect("node")).listens)
        .collect();
    use event::{ACTIVATE, CHANGE_VALUE, INPUT, POINTER_CANCEL, POINTER_DOWN, POINTER_MOVE, POINTER_UP};
    assert_eq!(
        listens,
        vec![
            vec![POINTER_DOWN, POINTER_MOVE, POINTER_UP, POINTER_CANCEL],
            vec![POINTER_DOWN, ACTIVATE],
            vec![POINTER_DOWN, ACTIVATE],
            vec![POINTER_UP, POINTER_CANCEL, INPUT, CHANGE_VALUE],
            vec![CHANGE_VALUE],
            vec![POINTER_UP, POINTER_CANCEL, INPUT, CHANGE_VALUE],
            vec![POINTER_DOWN, POINTER_MOVE, POINTER_UP, POINTER_CANCEL],
            vec![],
        ]
    );
    let d = low(&reader.node(&items[6]).expect("node"));
    let g = d.gestures.expect("gestures");
    assert!(g.on.is_none() && g.drag.is_some() && g.over.is_some());
}

#[test]
fn gesture_elements_carry_the_mark_a_marked_layer_lets_through() {
    // A `hits: .marked` stack layer passes the pointer through all but its marked elements (WORKBENCH.md `[wb.stack]`);
    // the page's stylesheet lets through what carries the mark, and the core's hit test presses exactly the elements
    // whose listeners include a pointer down. So the mark goes on those and on nothing else.
    let ck = common::checked(GESTURES);
    let v = common::run(&ck, "gestures");
    let bench_rt::Val::List(ref items) = v else {
        panic!("list")
    };
    let reader = Reader::new(&ck);
    let marked = |i: usize| {
        low(&reader.node(&items[i]).expect("node"))
            .attrs
            .contains_key("wb-gesture")
    };
    // a grip, a send, a set and a drag carry it
    assert!(
        marked(0) && marked(1) && marked(2) && marked(6),
        "grip, send, set and drag carry the mark"
    );
    // a bound or played native input (no pointer-down listener of its own; the page whitelists native controls) and a
    // plain element do not
    assert!(
        !marked(3) && !marked(4) && !marked(5) && !marked(7),
        "native inputs and a plain element carry none"
    );
}
