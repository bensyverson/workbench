//! The frame rule (`[land.*]`, the retired JS view module's land.js's cases in the new design): geometry in frame units
//! in a nested svg, each element with an `at` lifted into a pixel layer at its point and kept upright,
//! y running down unless the extent says it runs up, and what cannot land said as a W007.

use crate::common;
use wb_ui::dom::DomNode;
use wb_ui::land::land;
use wb_ui::lower::Options;
use wb_ui::node::{Color, Extent, Node, Value};
use wb_ui::read::Reader;

fn num(x: f64) -> Value {
    Value::Num(x)
}
fn at(x: f64, y: f64) -> Value {
    Value::Vec2([x, y])
}
fn extent(min: [f64; 2], max: [f64; 2]) -> Extent {
    Extent {
        min,
        max,
        y_up: false,
        fit: Default::default(),
    }
}
fn landed(n: &Node, e: Option<&Extent>) -> (DomNode, Vec<String>) {
    let l = land(n, e, &Options::default());
    (
        l.dom,
        l.findings.iter().map(|f| format!("{} {}", f.code, f.message)).collect(),
    )
}

fn frame_ext() -> Extent {
    extent([0.0, -50.0], [200.0, 50.0])
}

#[test]
fn the_geometry_goes_in_a_nested_svg_with_the_extent_as_its_view_box_and_a_lifted_element_goes_beside_it_at_its_point_in_percent()
 {
    let n = Node::el(
        "svg",
        vec![("class", Value::Str("mine".into()))],
        vec![
            Node::el("path", vec![("d", Value::Str("M0 0L200 0".into()))], vec![]),
            Node::el("circle", vec![("at", at(50.0, 0.0)), ("r", num(6.0))], vec![]),
            Node::el(
                "text",
                vec![("at", at(200.0, 50.0)), ("dx", num(4.0))],
                vec![Node::text("end")],
            ),
        ],
    );
    let (d, found) = landed(&n, Some(&frame_ext()));
    assert_eq!(found, Vec::<String>::new());
    assert_eq!(
        d.markup(),
        concat!(
            r#"<svg class="mine" height="100%" width="100%">"#,
            r#"<svg height="100%" overflow="visible" preserveAspectRatio="none" viewBox="0 -50 200 100" wb-layer="frame" width="100%"><path d="M0 0L200 0"></path></svg>"#,
            r#"<svg overflow="visible" wb-layer="at" x="25%" y="50%"><g class="wb-upright"><circle r="6"></circle></g></svg>"#,
            r#"<svg overflow="visible" wb-layer="at" x="100%" y="100%"><g class="wb-upright"><text dx="4">end</text></g></svg>"#,
            r#"</svg>"#
        )
    );
    assert!(d.mark_box, "the root is the box a pointer's point is reported against");
}

#[test]
fn a_lifted_element_inside_a_group_leaves_the_scaled_geometry_in_document_order() {
    let n = Node::el(
        "svg",
        vec![],
        vec![
            Node::el(
                "g",
                vec![("class", Value::Str("k".into()))],
                vec![
                    Node::el(
                        "line",
                        vec![("x1", num(0.0)), ("y1", num(0.0)), ("x2", num(1.0)), ("y2", num(1.0))],
                        vec![],
                    ),
                    Node::el("text", vec![("at", at(100.0, 0.0))], vec![Node::text("mid")]),
                ],
            ),
            Node::el("text", vec![("at", at(0.0, -50.0))], vec![Node::text("top")]),
        ],
    );
    let (d, found) = landed(&n, Some(&frame_ext()));
    assert!(found.is_empty(), "{found:?}");
    let m = d.markup();
    assert!(m.contains(r#"<g class="k"><line x1="0" x2="1" y1="0" y2="1"></line></g></svg><svg overflow="visible" wb-layer="at" x="50%" y="50%">"#), "{m}");
    assert!(
        m.contains(r#"mid</text></g></svg><svg overflow="visible" wb-layer="at" x="0%" y="0%">"#),
        "{m}"
    );
}

#[test]
fn a_moved_point_changes_two_attributes_and_nothing_else() {
    let make = |x: f64| {
        Node::el(
            "svg",
            vec![],
            vec![Node::el("circle", vec![("at", at(x, 0.0)), ("r", num(6.0))], vec![])],
        )
    };
    let a = landed(&make(50.0), Some(&frame_ext())).0.markup();
    let b = landed(&make(60.0), Some(&frame_ext())).0.markup();
    assert_eq!(a.replace(r#"x="25%""#, r#"x="30%""#), b);
}

#[test]
fn y_runs_down_unless_the_extent_says_it_runs_up_and_a_lifted_element_stays_upright() {
    let n = Node::el(
        "svg",
        vec![],
        vec![
            Node::el("path", vec![("d", Value::Str("M0 0".into()))], vec![]),
            Node::el("text", vec![("at", at(0.0, 50.0))], vec![Node::text("t")]),
            Node::el("text", vec![("at", at(0.0, -50.0))], vec![Node::text("b")]),
        ],
    );
    let up = Extent {
        y_up: true,
        fit: Default::default(),
        ..frame_ext()
    };
    let (d, found) = landed(&n, Some(&up));
    assert!(found.is_empty(), "{found:?}");
    let m = d.markup();
    // the geometry is flipped inside the frame layer, whose view box is the extent with y negated
    assert!(m.contains(r#"viewBox="0 -50 200 100""#), "{m}");
    assert!(
        m.contains(r#"<g transform="scale(1 -1)"><path d="M0 0"></path></g>"#),
        "{m}"
    );
    // y 50 is the top of the screen, y -50 the bottom; neither is inside the flipped group
    assert!(
        m.contains(r#"wb-layer="at" x="0%" y="0%"><g class="wb-upright"><text>t</text>"#),
        "{m}"
    );
    assert!(
        m.contains(r#"wb-layer="at" x="0%" y="100%"><g class="wb-upright"><text>b</text>"#),
        "{m}"
    );
    // with y down, the same extent puts y 50 at the bottom, with no flip
    let (down, _) = landed(&n, Some(&frame_ext()));
    assert!(!down.markup().contains("scale(1 -1)"));
    assert!(
        down.markup()
            .contains(r#"x="0%" y="100%"><g class="wb-upright"><text>t</text>"#)
    );
}

#[test]
fn y_up_puts_the_view_box_at_the_negated_top() {
    let n = Node::el("svg", vec![], vec![]);
    let e = Extent {
        min: [-1.0, 2.0],
        max: [3.0, 10.0],
        y_up: true,
        fit: Default::default(),
    };
    // min y of the box is -(max y) = -10, its height 8
    assert!(landed(&n, Some(&e)).0.markup().contains(r#"viewBox="-1 -10 4 8""#));
}

#[test]
fn what_cannot_land_is_a_finding_that_says_what_to_write() {
    let e = frame_ext();
    let msgs = |n: &Node, e: Option<&Extent>| landed(n, e).1.join("\n");
    assert!(
        msgs(&Node::el("div", vec![], vec![]), Some(&e)).contains("W007 a framed view returns one `.svg` root"),
        "a div root"
    );
    assert!(msgs(&Node::text("x"), Some(&e)).contains("one `.svg` root"));
    let sized = Node::el("svg", vec![("width", num(100.0))], vec![]);
    assert!(msgs(&sized, Some(&e)).contains("no size"));
    let text = Node::el(
        "svg",
        vec![],
        vec![Node::el(
            "g",
            vec![],
            vec![Node::el("text", vec![("x", num(3.0))], vec![Node::text("label")])],
        )],
    );
    assert!(
        msgs(&text, Some(&e)).contains("`.text` in the geometry"),
        "{}",
        msgs(&text, Some(&e))
    );
}

#[test]
fn with_no_frame_nothing_lands_and_a_frame_point_there_is_a_finding() {
    let n = Node::el(
        "div",
        vec![],
        vec![Node::el("span", vec![("at", at(1.0, 2.0))], vec![Node::text("x")])],
    );
    let (d, found) = landed(&n, None);
    assert_eq!(d.markup(), "<div><span>x</span></div>");
    assert!(
        found.iter().any(|f| f.starts_with("W007") && f.contains("no frame")),
        "{found:?}"
    );
    assert!(
        landed(&Node::el("div", vec![], vec![Node::text("plain")]), None)
            .1
            .is_empty()
    );
    // an extent with no area is no frame
    let flat = extent([0.0, 0.0], [0.0, 5.0]);
    let (d, found) = landed(&n, Some(&flat));
    assert_eq!(d.markup(), "<div><span>x</span></div>");
    assert!(!found.is_empty());
}

const HELD: &str = r#"bench 1
use view { Node, el, text, grip, send, set, drag, over }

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

fn held_p(p: Cfg) -> Node {
  return el(.svg, .(), [
    el(.g, .(over: over(1)), [
      el(.g, .(drag: drag(pick, Pick(node: 1)), from: vec2(3.0, 4.0)), [
        el(.rect, .(), []),
        el(.g, .(), [el(.text, .(at: vec2(100.0, 0.0)), [text("name")])]),
      ]),
    ]),
    el(.g, .(on: grip(.length(to: p.size[0], axis: vec2(1.0, 0.0)))), [
      el(.circle, .(at: vec2(0.0, 0.0), r: 4.0), []),
    ]),
    el(.g, .(class: "plain"), [el(.text, .(at: vec2(1.0, 1.0)), [text("free")])]),
  ])
}
fn held() -> Node { return held_p(cfg) }

fn unframed_grip_p(p: Cfg) -> Node {
  return el(.svg, .(), [el(.circle, .(on: grip(.length(to: p.size[0], axis: vec2(1.0, 0.0)))), [])])
}
fn unframed_grip() -> Node { return unframed_grip_p(cfg) }
"#;

#[test]
fn a_lifted_element_stays_inside_every_gesture_that_held_it_and_nothing_else_of_what_held_it() {
    let ck = common::checked(HELD);
    let n = Reader::new(&ck).node(&common::run(&ck, "held")).expect("node");
    let l = land(&n, Some(&frame_ext()), &Options::default());
    assert!(l.findings.is_empty(), "{:?}", l.findings);
    let root = &l.dom;
    // [frame layer, then one layer per lifted element in document order]
    assert_eq!(root.kids.len(), 4);
    // the label inside a drag inside a target: wrapped by the target's node, then the drag's
    let label_layer = &root.kids[1];
    let upright = &label_layer.kids[0];
    let outer = &upright.kids[0];
    let inner = &outer.kids[0];
    let text = &inner.kids[0];
    assert_eq!(text.tag(), Some("text"));
    // the wrappers stand for the source elements: `src` 2 is the target `g`, 3 the drag's `g`
    assert_eq!((outer.holds, inner.holds), (Some(2), Some(3)));
    assert_eq!((outer.src, inner.src), (0, 0), "the kit made them");
    assert_eq!(
        inner.listens, root.kids[0].kids[0].kids[0].listens,
        "they listen as what they stand for"
    );
    assert!(!inner.listens.is_empty() && outer.listens.is_empty());
    assert!(
        inner.attrs.is_empty() && outer.attrs.is_empty(),
        "no class or transform follows"
    );
    // a handle's own circle is held by the handle
    let handle = &root.kids[2].kids[0].kids[0];
    assert_eq!(handle.holds.map(|_| ()), Some(()));
    assert_eq!(handle.kids[0].tag(), Some("circle"));
    // an element held by nothing with gestures lands as it is, in its upright layer alone
    let free = &root.kids[3].kids[0];
    assert_eq!(free.kids[0].tag(), Some("text"));
    assert_eq!(free.kids[0].holds, None);
}

#[test]
fn a_grip_in_a_view_with_no_frame_is_a_finding() {
    let ck = common::checked(HELD);
    let n = Reader::new(&ck).node(&common::run(&ck, "unframed_grip")).expect("node");
    let l = land(&n, None, &Options::default());
    assert!(
        l.findings
            .iter()
            .any(|f| f.code == "W007" && f.message.contains("grip")),
        "{:?}",
        l.findings
    );
}

#[test]
fn a_transparent_handle_keeps_its_fill_so_it_takes_the_pointer() {
    // `[attr.color]`: a transparent fill takes the pointer, `noPaint` does not; landing changes neither
    let n = Node::el(
        "svg",
        vec![],
        vec![Node::el(
            "circle",
            vec![
                ("at", at(0.0, 0.0)),
                (
                    "fill",
                    Value::Color(Color::Rgb {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0,
                    }),
                ),
            ],
            vec![],
        )],
    );
    let m = landed(&n, Some(&frame_ext())).0.markup();
    assert!(m.contains(r#"<circle fill="rgba(0,0,0,0)">"#), "{m}");
}

#[test]
fn a_uniform_frame_is_fitted_whole_and_centered_and_a_stretched_one_is_not() {
    let n = Node::el(
        "svg",
        vec![],
        vec![Node::el(
            "rect",
            vec![
                ("x", num(0.0)),
                ("y", num(0.0)),
                ("width", num(10.0)),
                ("height", num(5.0)),
            ],
            vec![],
        )],
    );
    let layer_of = |e: &Extent| {
        let (d, _) = landed(&n, Some(e));
        d.kids[0].attrs["preserveAspectRatio"].clone()
    };
    let e = extent([0.0, 0.0], [10.0, 5.0]);
    assert_eq!(layer_of(&e), "none", "mixed axes stretch");
    assert!(!landed(&n, Some(&e)).0.attrs.contains_key("wb-fit"));
    let u = Extent {
        fit: wb_ui::node::Fit::Uniform,
        ..e
    };
    assert_eq!(
        landed(&n, Some(&u)).0.attrs.get("wb-fit").map(String::as_str),
        Some("uniform"),
        "the root says the lifted layers' percents are of the fitted drawing, not the box"
    );
    assert_eq!(
        layer_of(&Extent {
            fit: wb_ui::node::Fit::Uniform,
            ..e
        }),
        "xMidYMid meet",
        "alike axes keep one scale"
    );
}

#[test]
fn a_uniform_frame_gives_the_page_what_it_places_the_lifted_layers_by() {
    let n = Node::el(
        "svg",
        vec![],
        vec![Node::el(
            "circle",
            vec![("at", at(25.0, 10.0)), ("r", num(6.0))],
            vec![],
        )],
    );
    let mut e = extent([0.0, 0.0], [100.0, 40.0]);
    e.fit = wb_ui::node::Fit::Uniform;
    let (d, _) = landed(&n, Some(&e));
    assert_eq!(
        d.attrs.get("wb-aspect").map(String::as_str),
        Some("2.5"),
        "the proportions the drawing keeps in the box"
    );
    let handle = &d.kids[1];
    assert_eq!(handle.attrs.get("wb-fx").map(String::as_str), Some("0.25"));
    assert_eq!(handle.attrs.get("wb-fy").map(String::as_str), Some("0.25"));
    let (d, _) = landed(&n, Some(&extent([0.0, 0.0], [100.0, 40.0])));
    assert!(
        !d.attrs.contains_key("wb-aspect"),
        "a stretched frame has nothing to place by"
    );
    assert!(!d.kids[1].attrs.contains_key("wb-fx"));
}

#[test]
fn a_surface_in_a_uniform_frame_says_its_rectangle_as_fractions_of_the_drawing() {
    let mut attrs = wb_ui::node::Attrs::new();
    for (name, v) in [("x", 50.0), ("y", 10.0), ("width", 25.0), ("height", 20.0)] {
        attrs.set(wb_ui::table::attr_id(name).expect("an attribute"), Value::Num(v));
    }
    let n = Node::el(
        "svg",
        vec![],
        vec![Node::Surface(wb_ui::node::Surface {
            shader: bench_rt::Val::Int(0),
            attrs,
            accumulate: None,
        })],
    );
    let canvas_box = |d: &DomNode| d.kids[1].kids[0].clone();
    let mut e = extent([0.0, 0.0], [100.0, 40.0]);
    e.fit = wb_ui::node::Fit::Uniform;
    let o = canvas_box(&landed(&n, Some(&e)).0);
    let attr = |k: &str| o.attrs.get(k).cloned();
    assert_eq!(attr("wb-fx").as_deref(), Some("0.5"));
    assert_eq!(attr("wb-fy").as_deref(), Some("0.25"));
    assert_eq!(attr("wb-fw").as_deref(), Some("0.25"));
    assert_eq!(attr("wb-fh").as_deref(), Some("0.5"));
    let o = canvas_box(&landed(&n, Some(&extent([0.0, 0.0], [100.0, 40.0]))).0);
    for k in ["wb-fx", "wb-fy", "wb-fw", "wb-fh"] {
        assert!(
            !o.attrs.contains_key(k),
            "a stretched frame's canvas keeps its percents: {k}"
        );
    }
}

// ---- rev77a probes

#[test]
fn rev77a_a_y_up_uniform_frame_gives_fractions_from_the_top() {
    let n = Node::el(
        "svg",
        vec![],
        vec![Node::el(
            "circle",
            vec![("at", at(25.0, 10.0)), ("r", num(6.0))],
            vec![],
        )],
    );
    let mut e = extent([0.0, 0.0], [100.0, 40.0]);
    e.y_up = true;
    e.fit = wb_ui::node::Fit::Uniform;
    let (d, _) = landed(&n, Some(&e));
    let handle = &d.kids[1];
    // y = 10 of 0..40 running up is 30 below the top: 0.75 of the drawing
    assert_eq!(handle.attrs.get("wb-fy").map(String::as_str), Some("0.75"));
}

#[test]
fn rev77a_a_very_tall_uniform_drawings_proportions_are_not_rounded_to_nothing() {
    let n = Node::el(
        "svg",
        vec![],
        vec![Node::el("circle", vec![("at", at(0.0, 0.0)), ("r", num(6.0))], vec![])],
    );
    let mut e = extent([0.0, 0.0], [1.0, 3_000_000.0]);
    e.fit = wb_ui::node::Fit::Uniform;
    let (d, _) = landed(&n, Some(&e));
    let aspect: f64 = d.attrs.get("wb-aspect").expect("aspect").parse().expect("number");
    assert!(
        aspect > 0.0,
        "wb-aspect is {aspect}: the page skips its fit and keeps percents"
    );
}

fn label(x: f64, y: f64, dy: f64, size: f64, s: &str) -> Node {
    Node::el(
        "text",
        vec![("at", at(x, y)), ("dy", num(dy)), ("fontSize", num(size))],
        vec![Node::text(s)],
    )
}

fn overlaps(kids: Vec<Node>, e: &Extent) -> Vec<String> {
    landed(&Node::el("svg", vec![], kids), Some(e)).1
}

#[test]
fn two_labels_closer_in_frame_units_than_their_text_is_high_at_the_smallest_pane_are_a_finding() {
    // a picture and a caption 4 units under it in a 100 by 100 frame: 4 * 2.4 = 9.6 px apart at a 240 px pane, under a 12 px line
    let e = extent([0.0, 0.0], [100.0, 100.0]);
    let found = overlaps(
        vec![
            label(1.0, 96.0, 0.0, 12.0, "picture"),
            label(1.0, 100.0, 0.0, 12.0, "caption"),
        ],
        &e,
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("W019 "), "{found:?}");
    assert!(
        found[0].contains("overlap") && found[0].contains("picture") && found[0].contains("caption"),
        "{found:?}"
    );
}

#[test]
fn labels_spaced_in_pixels_from_one_anchor_or_far_apart_in_the_frame_are_not() {
    let e = extent([0.0, 0.0], [100.0, 100.0]);
    // one anchor, a px step: clear at every scale
    assert!(
        overlaps(
            vec![
                label(1.0, 96.0, 0.0, 12.0, "picture"),
                label(1.0, 96.0, 14.0, 12.0, "caption")
            ],
            &e
        )
        .is_empty()
    );
    // 30 units apart: 72 px at the smallest pane
    assert!(
        overlaps(
            vec![label(1.0, 10.0, 0.0, 12.0, "top"), label(1.0, 40.0, 0.0, 12.0, "lower")],
            &e
        )
        .is_empty()
    );
    // side by side on one line, far enough apart for their words
    assert!(
        overlaps(
            vec![
                label(1.0, 50.0, 0.0, 12.0, "left"),
                label(60.0, 50.0, 0.0, 12.0, "right")
            ],
            &e
        )
        .is_empty()
    );
}

#[test]
fn a_second_reader_a_table_of_cells_in_frame_rows_is_judged_the_same_way() {
    // a data table drawn in a frame of 30 rows: 8 px a row at the smallest pane, under a 12 px cell
    let e = extent([0.0, 0.0], [200.0, 30.0]);
    let rows = |step_px: bool| -> Vec<Node> {
        (0..30)
            .map(|i| {
                let (y, dy) = if step_px {
                    (0.0, 16.0 * f64::from(i))
                } else {
                    (f64::from(i), 0.0)
                };
                label(2.0, y, dy, 12.0, &format!("row {i}"))
            })
            .collect()
    };
    assert!(!overlaps(rows(false), &e).is_empty(), "rows in frame units overlap");
    assert!(overlaps(rows(true), &e).is_empty(), "rows stepped in pixels do not");
}

#[test]
fn an_overlap_is_said_once_per_pair_and_a_pair_across_a_stretched_frame_is_judged_per_axis() {
    // a plot 1000 wide by 10 tall, stretched to a 240 px pane: x is 0.24 px a unit, y 24
    let e = extent([0.0, 0.0], [1000.0, 10.0]);
    let found = overlaps(
        vec![
            label(0.0, 5.0, 0.0, 12.0, "a"),
            label(10.0, 5.0, 0.0, 12.0, "b"),
            label(500.0, 5.0, 0.0, 12.0, "c"),
        ],
        &e,
    );
    assert_eq!(found.len(), 1, "only a and b are 2.4 px apart across: {found:?}");
}
