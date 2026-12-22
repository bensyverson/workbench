//! `for (<i>, <x>) in <xs>.indexed()` in a `gpu` function (MODULES.md `[gpu.control]`, `[gpu.proven]`).

use crate::common::*;
use crate::lir_interp::V;
use bench_gpu::*;

fn pixel() -> [V; 1] {
    [V::Vec(vec![0.25, 0.75])]
}

fn agrees(src: &str) {
    let b = build(src, &["p"]);
    let e = b.entry("p", 0);
    let m = b.module(e);
    agree(&b, &m, e, &[], &pixel(), "indexed");
}

#[test]
fn a_loop_over_indexed_gives_the_index_and_the_item() {
    agrees(
        "record Item { w: f32 }
fn p(uv: vec2f) -> vec4f {
  let xs: [Item max 4] = [Item(w: 0.5), Item(w: uv.x), Item(w: 2.0)]
  var s: f32 = 0.0
  var t: int = 0
  for (i, it) in xs.indexed() {
    if i == 1 { continue }
    s += it.w * f32(i)
    t = t +% i
  }
  return vec4f(s, f32(t), 0.0, 1.0)
}",
    );
}

#[test]
fn an_index_from_indexed_reads_the_list_it_counts() {
    agrees(
        "fn p(uv: vec2f) -> vec4f {
  let xs: [f32 max 4] = [uv.x, uv.y, 3.0]
  var s: f32 = 0.0
  for (i, x) in xs.indexed() { s += xs[i] * x * f32(i) }
  return vec4f(s, 0.0, 0.0, 1.0)
}",
    );
}

#[test]
fn a_list_passed_to_a_helper_is_looped_by_indexed() {
    agrees(
        "fn total(xs: [f32 max 4]) -> f32 {
  var s: f32 = 0.0
  for (i, x) in xs.indexed() { s += x * f32(i) }
  return s
}
fn p(uv: vec2f) -> vec4f {
  return vec4f(total([uv.x, uv.y, 3.0]), 0.0, 0.0, 1.0)
}",
    );
}

#[test]
fn indexed_anywhere_else_is_still_refused() {
    let b = build(
        "fn p(uv: vec2f) -> vec4f {
  let xs: [f32 max 4] = [uv.x]
  let ys = xs.indexed()
  return vec4f(f32(ys.count), 0.0, 0.0, 1.0)
}",
        &["p"],
    );
    let r = b.refusals(b.entry("p", 0));
    assert!(r.iter().any(|x| x.code == Code::R003), "{r:?}");
}

#[test]
fn an_index_from_indexed_does_not_prove_another_list() {
    let b = build(
        "fn p(uv: vec2f) -> vec4f {
  let xs: [f32 max 4] = [uv.x, uv.y]
  let ys: [f32 max 4] = [uv.x]
  var s: f32 = 0.0
  for (i, x) in xs.indexed() { s += ys[i] + x }
  return vec4f(s, 0.0, 0.0, 1.0)
}",
        &["p"],
    );
    let r = b.refusals(b.entry("p", 0));
    assert!(r.iter().any(|x| x.code == Code::R007), "{r:?}");
}
