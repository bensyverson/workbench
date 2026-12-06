//! The Bench views the end-to-end tests and the golden frames render: a recursive tree whose rows send a
//! record, and a framed cross-section whose y runs up, whose handle is a Grip. Neither is a founding example.
#![allow(dead_code)]

pub const SOURCE: &str = r#"bench 1
use "view" { Node, Extent, el, text, grip, send }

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

record Item { label: String, at: int, kids: [Item] }

fn branch(it: Item) -> Node {
  return el(.li, .(key: "{it.at}"), [
    el(.span, .(on: send(pick, Pick(node: it.at.clamped()))), [text(it.label)]),
    el(.ul, .(), it.kids.map(branch)),
  ])
}

fn tree_a() -> Node {
  return el(.ul, .(), [branch(Item(label: "sum", at: 0, kids: [
    Item(label: "term", at: 1, kids: []),
    Item(label: "factor", at: 2, kids: [Item(label: "leaf", at: 4, kids: [])]),
  ]))])
}

fn tree_b() -> Node {
  return el(.ul, .(), [branch(Item(label: "sum", at: 0, kids: [
    Item(label: "new", at: 3, kids: []),
    Item(label: "term", at: 1, kids: []),
    Item(label: "factor!", at: 2, kids: [Item(label: "leaf", at: 4, kids: [])]),
  ]))])
}

fn deep(n: int) -> Node {
  var node = text("bottom")
  for _ in 0 ..< n { node = el(.div, .(), [node]) }
  return node
}
fn deep_ok() -> Node { return deep(200) }
fn deep_too_far() -> Node { return deep(300) }

fn section_p(p: Cfg, x: f64) -> Node {
  return el(.svg, .(), [
    el(.line, .(x1: 0.0, y1: 0.0, x2: 100.0, y2: 0.0, stroke: .ink(of: .ink), strokeWidth: 1.0), []),
    el(.g, .(on: grip(.length(to: p.size[0], axis: vec2(1.0, 0.0)))), [
      el(.circle, .(at: vec2(x, 0.0), r: 6.0), []),
      el(.text, .(at: vec2(x, 4.0), dx: 8.0, fontSize: 11.0), [text("r")]),
    ]),
    el(.text, .(at: vec2(0.0, 9.0), fontSize: 11.0), [text("axis")]),
  ])
}
fn section(x: f64) -> Node { return section_p(cfg, x) }
fn section_a() -> Node { return section(10.0) }
fn section_b() -> Node { return section(20.0) }
fn section_extent() -> Extent { return Extent(min: vec2(0.0, -10.0), max: vec2(100.0, 10.0), y: .up) }

fn misplaced() -> Node {
  return el(.div, .(), [
    el(.rect, .(cx: 3.0, width: 2.0), []),
    el(.li, .(key: "a"), []),
    el(.li, .(key: "a"), []),
  ])
}
"#;
