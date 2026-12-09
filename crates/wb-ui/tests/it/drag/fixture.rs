//! Two Programs with drags in their views, neither a founding example: a board where a card is
//! dragged to a column and before another card, and a roll where a note is dragged to a point of
//! a frame of beats.

use bench_check::{Checked, UiEntryKind, check_source};
use bench_eval::{Budget, Outcome, Program};
use wb_abi::schema::VIEW_NODE_BASE;
use wb_ui::controls::Control;
use wb_ui::dom::DomNode;
use wb_ui::drag::DragSpec;
use wb_ui::lower::Options;
use wb_ui::node::Extent;
use wb_ui::read::Reader;
use wb_ui::view::View;

pub const HOST: u32 = 7;

const HEAD: &str = "bench 1
use view { Node, View, Extent, DragPhase, Drag, el, text, drag, over }
enum Col { todo, doing, done }
record Shift { card: int in 0...99, column: Col?, before: int?, stage: DragPhase = .preview }
record Plain { card: int in 0...9, column: Col? }
record Pin { card: int in 0...9, column: Col }
record Ranged { card: int in 0...9, before: int in 0...5?, stage: DragPhase = .preview }
record Slide { note: int in 0...63, to: point2 @ beats = vec2(0.0, 0.0), phase: DragPhase = .preview }
record Stamp { note: int in 0...63, to: point2 @ beats = vec2(0.0, 0.0) }
frame beats: 2
record St { n: int }
pub builder Board { title: String }
pub language Board {
  fn init(p: Board) -> St { return St(n: 0) }
  fn step(st: inout St, p: Board, shift: [Shift max 8], plain: [Plain max 8], pin: [Pin max 8], ranged: [Ranged max 8], slide: [Slide max 8], stamp: [Stamp max 8]) {}
  fn text(st: St, p: Board) -> String { return p.title }
}
pub ui Board {
  control shift = .record
  control plain = .record
  control pin = .record
  control ranged = .record
  control slide = .record
  control stamp = .record
";

const TAIL: &str =
    "  frame beats(st: St, p: Board) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(100.0, 50.0)) }
}
fn make_st() -> St { return St(n: 1) }
fn make_view() -> View { return View(time: 0.0, paused: false, live: true, extent: none) }
pub let a = Board().title(\"b\")
";

const VIEWS: &str = "  fn cards(st: St, p: Board, v: View) -> Node {
    return el(.div, .(), [
      el(.div, .(over: over(Col.todo)), [
        el(.span, .(drag: drag(shift, Shift(card: 1)), over: over(5)), [text(\"one\")]),
        el(.span, .(drag: drag(shift, Shift(card: 2)), over: over(6)), [text(\"two\")]),
        el(.span, .(drag: drag(shift, Shift(card: 1)), over: over(8)), [text(\"copy\")]),
        el(.span, .(drag: drag(plain, Plain(card: 5))), [text(\"five\")]),
      ]),
      el(.div, .(over: over(Col.doing)), [text(\"doing\")]),
    ])
  }
  fn pair(st: St, p: Board, v: View) -> Node {
    return el(.div, .(), [
      el(.span, .(drag: drag(shift, Shift(card: 1))), []),
      el(.span, .(drag: drag(shift, Shift(card: 2))), []),
      el(.div, .(over: over(Col.todo)), []),
      el(.div, .(over: over(Col.doing)), []),
    ])
  }
  fn lonely(st: St, p: Board, v: View) -> Node {
    return el(.div, .(), [el(.span, .(drag: drag(shift, Shift(card: 1)), over: over(5)), [])])
  }
  fn unphased(st: St, p: Board, v: View) -> Node {
    return el(.div, .(), [el(.span, .(drag: drag(plain, Plain(card: 1))), []), el(.div, .(over: over(Col.todo)), [])])
  }
  fn limits(st: St, p: Board, v: View) -> Node {
    return el(.div, .(), [
      el(.span, .(drag: drag(ranged, Ranged(card: 1))), []),
      el(.span, .(drag: drag(ranged, Ranged(card: 2))), []),
      el(.div, .(over: over(3)), []),
      el(.div, .(over: over(7)), []),
    ])
  }
  fn pinned(st: St, p: Board, v: View) -> Node {
    return el(.div, .(), [el(.span, .(drag: drag(pin, Pin(card: 1, column: .done))), [])])
  }
  fn roll(st: St, p: Board, v: View) -> Node @ beats {
    return el(.svg, .(), [
      el(.rect, .(at: vec2(50.0, 40.0), drag: drag(slide, Slide(note: 7))), []),
      el(.rect, .(drag: drag(stamp, Stamp(note: 9)), from: vec2(1.0, 2.0)), []),
      el(.rect, .(at: vec2(150.0, 90.0), from: vec2(20.0, 30.0), drag: drag(slide, Slide(note: 8))), []),
    ])
  }
  fn labels(st: St, p: Board, v: View) -> Node @ beats {
    return el(.svg, .(), [
      el(.g, .(drag: drag(plain, Plain(card: 1))), [el(.text, .(at: vec2(1.0, 1.0), over: over(Col.todo)), [text(\"one\")])]),
      el(.g, .(drag: drag(plain, Plain(card: 2))), [el(.text, .(at: vec2(2.0, 2.0), over: over(Col.doing)), [text(\"two\")])]),
    ])
  }
  fn junk(st: St, p: Board, v: View) -> Node {
    return el(.div, .(drag: Drag(control: \"shift\", record: \"junk\")), [])
  }
  fn noframe(st: St, p: Board, v: View) -> Node {
    return el(.div, .(), [el(.span, .(drag: drag(slide, Slide(note: 7))), [])])
  }
";

/// The board's source, with the views `extra` adds to the `ui` block.
pub fn source(extra: &str) -> String {
    format!("{HEAD}{VIEWS}{extra}{TAIL}")
}

/// Forty cards and twenty columns in one view: 3,200 records, with a phase field and a slot.
pub fn big_source() -> String {
    let cards: String = (0..40)
        .map(|i| format!("      el(.span, .(drag: drag(shift, Shift(card: {i}))), []),\n"))
        .collect();
    let columns: String = (0..20)
        .map(|i| format!("      el(.div, .(over: over({i})), []),\n"))
        .collect();
    source(&format!(
        "  fn big(st: St, p: Board, v: View) -> Node {{\n    return el(.div, .(), [\n{cards}{columns}    ])\n  }}\n"
    ))
}

pub fn checked_from(src: &str) -> Checked {
    let c = check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

pub fn checked() -> Checked {
    checked_from(&source(""))
}

/// The roll's frame, as the tests draw it: 200 by 100 units.
pub const FRAME: Extent = Extent {
    min: [0.0, 0.0],
    max: [200.0, 100.0],
    y_up: false,
    fit: wb_ui::node::Fit::Stretch,
};

/// The node a view function renders.
pub fn rendered(c: &Checked, name: &str) -> wb_ui::node::Node {
    let mut p = Program::build(c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    let Ok(Outcome::Value(s)) = p.call("make_st", vec![]) else {
        panic!("make_st")
    };
    let a = p.program_value("a").cloned().unwrap();
    let Ok(Outcome::Value(v)) = p.call("make_view", vec![]) else {
        panic!("make_view")
    };
    let Ok(Outcome::Value(n)) = p.call_ui(p.ui_items()[0].root, UiEntryKind::View, name, vec![s, a, v]) else {
        panic!("{name}")
    };
    Reader::new(c).node(&n).unwrap()
}

pub fn shown(c: &Checked, name: &str, extent: Option<&Extent>) -> View {
    let node = rendered(c, name);
    let mut view = View::new(HOST, VIEW_NODE_BASE, 100_000);
    view.render(&node, extent, &Options::default()).unwrap();
    view
}

/// Every element of the tree, document order.
pub fn all(n: &DomNode) -> Vec<&DomNode> {
    let mut out = vec![n];
    for k in &n.kids {
        out.extend(all(k));
    }
    out
}

/// The `n`th drag of a shown view, in document order, as a spec.
pub fn spec_of(c: &Checked, view: &View, n: usize) -> (u32, DragSpec) {
    let node = *all(view.dom().unwrap())
        .iter()
        .filter(|d| d.gestures.as_ref().is_some_and(|g| g.drag.is_some()))
        .nth(n)
        .expect("a drag");
    let g = node.gestures.as_ref().unwrap();
    (
        node.id,
        DragSpec::read(c, g.drag.as_ref().unwrap(), g.start).expect("reads"),
    )
}

/// The node of the element whose text child is `text`.
pub fn with_text(view: &View, text: &str) -> u32 {
    all(view.dom().unwrap())
        .into_iter()
        .find(|n| {
            n.kids
                .iter()
                .any(|k| matches!(&k.kind, wb_ui::dom::Kind::Text(t) if t == text))
        })
        .expect("a node")
        .id
}

/// Every Control of the board, read as the page does.
pub fn controls(c: &Checked) -> Vec<Control> {
    let mut p = Program::build(c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    let names: Vec<String> = p
        .ui_items()
        .iter()
        .filter(|i| i.entry.kind == bench_check::UiEntryKind::Control)
        .map(|i| i.entry.name.clone())
        .collect();
    names
        .iter()
        .map(|n| {
            let d = p.control_decl(p.ui_items()[0].root, n).unwrap().unwrap();
            Control::read(c, &d).unwrap_or_else(|| panic!("{n} reads"))
        })
        .collect()
}

/// The node whose `over` holds `field`.
pub fn with_over(c: &Checked, view: &View, field: &wb_ui::controls::Field) -> u32 {
    all(view.dom().unwrap())
        .into_iter()
        .find(|n| {
            n.gestures
                .as_ref()
                .and_then(|g| g.over.as_ref())
                .and_then(|v| wb_ui::drag::OverValue::read(c, v))
                .is_some_and(|o| &o.field == field)
        })
        .expect("a target")
        .id
}
