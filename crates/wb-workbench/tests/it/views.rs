//! `[wb.views]` and `[wb.stack]` (leaf 4jWnye, stage 3): a `<part>.view.<view>` cell, a stack of views laid in one box by
//! the frame path between their frames. The part is a small package of two views that draw in frames (a plane and a
//! second plane), so a stack's placement is read from an `.edge`; none is a founding example's.

use crate::common;
use bench_check::MemorySources;
use common::*;
use wb_workbench::{Cell, Hits};

const DIAL: &str = r#"bench 1
use "view" { Node, View, Extent, el, text }

frame Plane: 2
frame Gauge: 3

record Nudge { by: f64 }

export builder Dial {
  level: f64 = 0.0,
}

record State {
  out value: f64,
  n: int,
}

pub language Dial {
  fn init(p: Dial) -> State { return State(value: p.level, n: 0) }
  fn step(st: inout State, p: Dial, nudge: [Nudge max 4]) { st.n += 1 }
  fn text(st: State, p: Dial) -> String { return "dial {st.n}" }
}

pub ui Dial {
  frame Plane(st: State, p: Dial) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(10.0, 10.0)) }
  /// Face
  fn face(st: State, p: Dial, v: View) -> Node @ Plane { return el(.svg, .(), []) }
  /// Needle
  fn needle(st: State, p: Dial, v: View) -> Node @ Plane { return el(.svg, .(), []) }
  /// Plain
  fn plain(st: State, p: Dial, v: View) -> Node { return el(.div, .(), [text("x")]) }
}
"#;

fn dials(steps: &str) -> wb_workbench::Composition {
    let sources = MemorySources::new().with_package("dial", DIAL);
    let text = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"dial\" {{ Dial }}\nlet a = Dial()\nlet b = Dial()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n{steps}\n"
    );
    compose_in(&sources, &text, "w")
}

fn page(c: &wb_workbench::Composition) -> Cell {
    c.record.as_ref().expect("a record").page.clone().expect("a page")
}

#[test]
fn a_view_cell_is_in_the_record_by_part_and_view() {
    let c = dials("  .show(.row(items: [(1, a.view.face), (2, b.view.plain)]))");
    clean(&c);
    assert_eq!(
        page(&c),
        Cell::Row(vec![
            (
                1.0,
                Cell::PartView {
                    part: "a".into(),
                    view: "face".into()
                }
            ),
            (
                2.0,
                Cell::PartView {
                    part: "b".into(),
                    view: "plain".into()
                }
            ),
        ])
    );
}

#[test]
fn s405_a_view_placed_twice() {
    only(
        &dials("  .show(.row(items: [(1, a.view.face), (1, a.view.face)]))"),
        "S405",
        "a.view.face",
    );
}

#[test]
fn a_part_and_its_view_are_two_cells() {
    clean(&dials("  .show(.row(items: [(1, a), (1, a.view.face)]))"));
}

const EDGE: &str = "  .edge(from: a.frame.Plane, to: b.frame.Plane, scale: [2.0], offset: [1.0, 3.0])\n";

#[test]
fn a_stack_is_placed_by_the_frame_path_to_its_bottom_view() {
    let c = dials(&format!(
        "{EDGE}  .show(.stack(items: [a.view.face, .over(view: b.view.needle, hits: .all)]))"
    ));
    clean(&c);
    let Cell::Stack(layers) = page(&c) else {
        panic!("a stack")
    };
    assert_eq!(layers.len(), 2);
    assert_eq!((layers[0].part.as_str(), layers[0].view.as_str()), ("a", "face"));
    assert_eq!(layers[0].hits, Hits::Marked, "no hits written is marked");
    assert_eq!(layers[0].place, None, "the bottom view is the box");
    assert_eq!(layers[1].hits, Hits::All);
    assert_eq!(layers[1].frame.as_deref(), Some("b.Plane"));
    // b.Plane to a.Plane runs the edge backward: p / 2 - offset / 2
    assert_eq!(
        layers[1].place,
        Some((vec![0.5, 0.5], vec![-0.5, -1.5])),
        "the edge from a.Plane to b.Plane, run backward"
    );
}

#[test]
fn s251_a_stack_with_no_frame_path() {
    only(
        &dials("  .show(.stack(items: [a.view.face, b.view.needle]))"),
        "S251",
        ".edge(from: b.frame.Plane, to: a.frame.Plane",
    );
}

#[test]
fn s405_a_stacked_view_with_no_frame() {
    only(
        &dials(&format!("{EDGE}  .show(.stack(items: [a.view.face, b.view.plain]))")),
        "S405",
        "b.view.plain",
    );
}

#[test]
fn s405_a_stack_of_one_view() {
    refused(&dials("  .show(.stack(items: [a.view.face]))"), "S405", "two or more");
}
