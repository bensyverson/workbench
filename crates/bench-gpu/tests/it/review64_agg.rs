//! Review 64 probes of the GPU aggregates: each program is held to the IR interpreter through the LIR interpreter.

use crate::aggregates::{DISCS, agree};

#[test]
fn for_over_a_list_the_body_replaces_reads_the_list_as_it_was() {
    // the IR interpreter iterates the list as it was when the loop began; the GPU lowering reads `ds.items[i]` live
    let src = format!(
        "{DISCS}
fn p(uv: vec2f) -> vec4f {{
  var ds = scene()
  var s: f32 = 0.0
  for d in ds {{
    s += d.r
    ds = [Disc(c: vec2f(0.0, 0.0), r: 100.0, on: true), Disc(c: vec2f(0.0, 0.0), r: 100.0, on: true), Disc(c: vec2f(0.0, 0.0), r: 100.0, on: true)]
  }}
  return vec4f(s, 0.0, 0.0, 1.0)
}}"
    );
    agree(&src, "p");
}

#[test]
fn nested_aggregates_agree() {
    agree(
        "enum Mode { off, on, both }
union Sh { circle(r: f32, c: vec2f), box(w: f32, h: f32), none }
record Cell { sh: Sh?, m: Mode, pair: (f32, int) }
fn cells() -> [Cell max 5] {
  return [
    Cell(sh: Sh.circle(r: 0.5, c: vec2f(0.1, 0.2)), m: Mode.on, pair: (1.5, 2)),
    Cell(sh: none, m: Mode.both, pair: (2.5, 3)),
    Cell(sh: Sh.box(w: 2.0, h: 3.0), m: Mode.off, pair: (0.5, 4)),
    Cell(sh: Sh.none, m: Mode.on, pair: (0.25, 5)),
  ]
}
fn area(c: Cell) -> f32 {
  let a = match c.sh ?? Sh.none {
    .circle(r, c) => r * r * 3.0 + c.x
    .box(w, h) => w * h
    .none => -1.0
  }
  return match c.m {
    .off => a
    .on => a * 2.0
    .both => a + f32(c.pair.1)
  }
}
fn p(uv: vec2f) -> vec4f {
  var cs = cells()
  var s: f32 = 0.0
  var n = 0
  for c in cs {
    s += area(c) + c.pair.0
    if c.sh == none { n = n +% 1 }
  }
  var e: [Cell max 5] = []
  var k = 0
  for c in e { k = k +% 1 }
  return vec4f(s, f32(n), f32(k) + f32(cs.count), uv.x)
}",
        "p",
    );
}
