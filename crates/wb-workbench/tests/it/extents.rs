//! The extent words (`[wb.edge]`, S256, leaf 4jWnye stage 3): `.edge(from:, to:, word: .fit)` puts the first frame's extent
//! inside the second's with one scale, centered; `.stretch` maps one onto the other with a scale per axis; an anchor sets the
//! offset from both extents. Both read the frames' extents from their packages' `ui` blocks, so a frame with none is S256.
//! The part is a package of sized sheets, none a founding example's.

use crate::common;
use bench_check::MemorySources;
use common::*;
use wb_workbench::Cell;

const SHEET: &str = r#"bench 1
use "view" { Node, View, Extent, el, text }

frame Page: 2
frame Depth: 3

export builder Sheet {
  width: f64 = 10.0,
  height: f64 = 10.0,
}

record State { n: int }

pub language Sheet {
  fn init(p: Sheet) -> State { return State(n: 0) }
  fn step(st: inout State, p: Sheet) { st.n += 1 }
  fn text(st: State, p: Sheet) -> String { return "sheet" }
}

pub ui Sheet {
  frame Page(st: State, p: Sheet) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(p.width, p.height)) }
  /// Ink
  fn ink(st: State, p: Sheet, v: View) -> Node @ Page { return el(.svg, .(), []) }
}
"#;

/// A package whose frame has no extent: it has no `ui` block at all.
const BARE: &str = r#"bench 1

frame Plot: 2

export builder Bare {
  n: int = 0,
}

record State { n: int }

pub language Bare {
  fn init(p: Bare) -> State { return State(n: 0) }
  fn step(st: inout State, p: Bare) { st.n += 1 }
}
"#;

fn sheets(edge: &str, show: &str) -> wb_workbench::Composition {
    let sources = MemorySources::new()
        .with_package("sheet", SHEET)
        .with_package("bare", BARE);
    let text = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"sheet\" {{ Sheet }}\nuse \"bare\" {{ Bare }}\n\
         let small = Sheet().width(10.0).height(20.0)\nlet big = Sheet().width(40.0).height(40.0)\nlet raw = Bare()\n\
         pub let w = Workbench()\n  .part(small)\n  .part(big)\n  .part(raw)\n{edge}\n  .show({show})\n"
    );
    compose_in(&sources, &text, "w")
}

/// How `small.view.ink` is placed over `big.view.ink`: the scale and the offset of the path `small.Page` to `big.Page`.
fn placed(edge: &str) -> (Vec<f64>, Vec<f64>) {
    let c = sheets(edge, ".stack(items: [big.view.ink, small.view.ink])");
    clean(&c);
    let Some(Cell::Stack(layers)) = c.record.as_ref().and_then(|r| r.page.clone()) else {
        panic!("a stack")
    };
    layers[1].place.clone().expect("placed")
}

fn close(a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), b.len(), "{a:?} vs {b:?}");
    for (x, y) in a.iter().zip(b) {
        assert!((x - y).abs() < 1e-9, "{a:?} vs {b:?}");
    }
}

#[test]
fn fit_puts_the_first_extent_inside_the_second_with_one_scale_centered() {
    // 10 x 20 into 40 x 40: the scale is min(4, 2) = 2, and the sheet's center (5, 10) lands on the page's (20, 20)
    let (scale, offset) = placed("  .edge(from: small.frame.Page, to: big.frame.Page, word: .fit)");
    close(&scale, &[2.0, 2.0]);
    close(&offset, &[10.0, 0.0]);
}

#[test]
fn stretch_covers_the_second_extent_with_a_scale_per_axis() {
    let (scale, offset) = placed("  .edge(from: small.frame.Page, to: big.frame.Page, word: .stretch)");
    close(&scale, &[4.0, 2.0]);
    close(&offset, &[0.0, 0.0]);
}

#[test]
fn an_anchor_puts_one_point_of_the_first_frame_on_one_of_the_second() {
    // the first's greatest point (10, 20) on the second's (40, 40): the offset is (30, 20) at scale 1
    let (scale, offset) = placed(
        "  .edge(from: small.frame.Page, to: big.frame.Page, scale: [1.0], anchor: .(from: [.max], to: [.max]))",
    );
    close(&scale, &[1.0, 1.0]);
    close(&offset, &[30.0, 20.0]);
}

#[test]
fn an_anchor_takes_a_nudge_and_a_place_per_axis() {
    // x: the first's min (0) on the second's center (20); y: its center (10) on the second's min (0); then 1 and 2 more
    let (_, offset) = placed(
        "  .edge(from: small.frame.Page, to: big.frame.Page, scale: [2.0], offset: [1.0, 2.0], anchor: .(from: [.min, .center], to: [.center, .min]))",
    );
    // x: 20 - 0 * 2 + 1 = 21; y: 0 - 10 * 2 + 2 = -18
    close(&offset, &[21.0, -18.0]);
}

#[test]
fn s256_a_word_needs_an_extent_on_both_frames() {
    let c = sheets(
        "  .edge(from: small.frame.Page, to: raw.frame.Plot, word: .fit)",
        "small",
    );
    refused(&c, "S256", "Plot");
    assert!(c.record.is_none());
}

#[test]
fn s256_an_anchor_needs_an_extent_too() {
    let c = sheets(
        "  .edge(from: small.frame.Page, to: raw.frame.Plot, anchor: .(from: [.min], to: [.min]))",
        "small",
    );
    refused(&c, "S256", "Plot");
}

#[test]
fn s256_a_word_between_frames_of_different_dims() {
    let c = sheets(
        "  .edge(from: small.frame.Depth, to: big.frame.Page, word: .fit)",
        "small",
    );
    refused(&c, "S256", "dims");
}

#[test]
fn s256_an_anchor_with_the_wrong_number_of_places_is_refused() {
    // one place for every axis or one per axis of the 2-D extent: none, or three, is no reading
    for anchor in [
        "from: [], to: [.min]",
        "from: [.min], to: []",
        "from: [.min, .max, .min], to: [.min]",
        "from: [.min], to: [.min, .center, .max]",
    ] {
        let edge = format!("  .edge(from: small.frame.Page, to: big.frame.Page, anchor: .({anchor}))");
        let c = sheets(&edge, "small");
        refused(&c, "S256", "place");
    }
}

#[test]
fn a_plain_edge_reads_no_extent() {
    // a frame with no extent is fine for an edge that names its numbers
    let c = sheets(
        "  .edge(from: small.frame.Page, to: raw.frame.Plot, scale: [2.0])",
        "small",
    );
    clean(&c);
}
