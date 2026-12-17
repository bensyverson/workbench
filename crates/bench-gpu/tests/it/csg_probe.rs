//! A probe (leaf fpAaIn): a 5-node postfix CSG program — two spheres, a plane, union, difference —
//! evaluated per pixel as a `gpu` function, with the operand stack as a small `[Interval max n]` list stored to
//! through a loop counter the proof admits (a store changes an item only, so the count never moves). The question
//! the ambition ladder's GPU rung asks: does the interval query lower (`wb gpu`), verify, and agree with the
//! interpreter, and what refuses?
//!
//! The CSG solid is `(sphereA ∪ sphereB) − plane`: the difference removes the plane's half-space, cutting a
//! spherical cap off the solid and leaving a flat face. Each primitive returns an interval `[lo, hi]` along the ray
//! (Roth's method); union and difference combine two intervals, and the postfix program is unrolled in straight-line code.

use crate::common::*;
use crate::lir_interp::{LirInterp, V};
use bench_gpu::*;
use bench_rt::Val;

/// The probe's Bench source. One `Interval` record, the four interval operations, the SDF of the solid (for the
/// shading normal), the shading, and `render`, the per-pixel entry that runs the postfix program over a stored stack.
pub fn csg_src() -> String {
    "record Interval { lo: f32, hi: f32, on: bool }

fn iv_empty() -> Interval { return Interval(lo: 0.0, hi: 0.0, on: false) }

/// The ray-sphere interval: the t range where o + t*d is inside the sphere, clipped to t >= 0.
fn sphere_iv(o: vec3f, d: vec3f, c: vec3f, r: f32) -> Interval {
  let oc = o - c
  let b = dot(oc, d)
  let cc = dot(oc, oc) - r * r
  let disc = b * b - cc
  if disc < 0.0 { return iv_empty() }
  let sq = sqrt(disc)
  let lo = max(-b - sq, 0.0)
  let hi = -b + sq
  if hi <= lo { return iv_empty() }
  return Interval(lo: lo, hi: hi, on: true)
}

/// The interval of the half-space solid { dot(p - pt, n) <= 0 } along the ray.
fn plane_iv(o: vec3f, d: vec3f, pt: vec3f, n: vec3f) -> Interval {
  let denom = dot(d, n)
  let num = dot(o - pt, n)
  if denom > 0.0 {
    let hi = -num / denom
    if hi <= 0.0 { return iv_empty() }
    return Interval(lo: 0.0, hi: hi, on: true)
  }
  if denom < 0.0 {
    let lo = max(-num / denom, 0.0)
    return Interval(lo: lo, hi: 1e30, on: true)
  }
  if num <= 0.0 { return Interval(lo: 0.0, hi: 1e30, on: true) }
  return iv_empty()
}

/// The union of two intervals (one interval when either is empty).
fn union_iv(a: Interval, b: Interval) -> Interval {
  if !a.on { return b }
  if !b.on { return a }
  return Interval(lo: min(a.lo, b.lo), hi: max(a.hi, b.hi), on: true)
}

/// a − b: the part of a not in b, as one interval.
fn diff_iv(a: Interval, b: Interval) -> Interval {
  if !a.on { return a }
  if !b.on { return a }
  if b.hi <= a.lo || b.lo >= a.hi { return a }
  if b.lo <= a.lo && b.hi >= a.hi { return iv_empty() }
  if b.lo <= a.lo { return Interval(lo: b.hi, hi: a.hi, on: true) }
  if b.hi >= a.hi { return Interval(lo: a.lo, hi: b.lo, on: true) }
  return Interval(lo: a.lo, hi: b.lo, on: true)
}

/// The signed distance of the solid (sphereA ∪ sphereB) − plane at p, for the shading normal. The plane's half-space
/// is the cap the difference removes, so past the cut the plane's distance is the flat face's.
fn csg(p: vec3f) -> f32 {
  let sdf_a = length(p - vec3f(0.0, 0.0, 0.0)) - 1.0
  let sdf_b = length(p - vec3f(-0.35, 0.5, 0.2)) - 0.45
  let sdf_p = dot(p - vec3f(0.3, 0.0, 0.0), vec3f(-1.0, 0.0, 0.0))
  let ab = min(sdf_a, sdf_b)
  return max(ab, 0.0 - sdf_p)
}

/// The color of the pixel: the nearest hit shaded by its normal, or the background.
fn shade_hit(o: vec3f, d: vec3f, hit: Interval) -> vec4f {
  if !hit.on { return vec4f(0.10, 0.11, 0.14, 1.0) }
  let p = o + d * hit.lo
  let e: f32 = 0.003
  let n = normalize(vec3f(
    csg(p + vec3f(e, 0.0, 0.0)) - csg(p - vec3f(e, 0.0, 0.0)),
    csg(p + vec3f(0.0, e, 0.0)) - csg(p - vec3f(0.0, e, 0.0)),
    csg(p + vec3f(0.0, 0.0, e)) - csg(p - vec3f(0.0, 0.0, e))
  ))
  let light = normalize(vec3f(0.4, 0.45, -0.8))
  let diff = max(dot(n, light), 0.0)
  let g = 0.3 + 0.7 * diff
  return vec4f(g * 0.82, g * 0.86, g * 0.95, 1.0)
}

fn render(uv: vec2f) -> vec4f {
  let o = vec3f(0.0, 0.0, -3.0)
  let d = normalize(vec3f((uv.x - 0.5) * 2.0, (uv.y - 0.5) * 2.0, 1.6))
  // The five postfix nodes: sphere A, sphere B, plane P, then union (A ∪ B), then difference ((A ∪ B) − P). The
  // difference removes the plane's half-space, cutting a spherical cap off the solid and leaving a flat face.
  let iA = sphere_iv(o, d, vec3f(0.0, 0.0, 0.0), 1.0)
  let iB = sphere_iv(o, d, vec3f(-0.35, 0.5, 0.2), 0.45)
  let iP = plane_iv(o, d, vec3f(0.3, 0.0, 0.0), vec3f(-1.0, 0.0, 0.0))
  // The operand stack: a list with a `max`, stored to through the counter of a count-bounded for, the one
  // index the proof admits. A store changes an item only, so the count — and every loop bound reading it —
  // never moves. Reads of a stored list are still R007, so the stack is folded with `for <x> in <s>`.
  var s: [Interval max 2] = [iv_empty(), iv_empty()]
  for i in 0 ..< s.count {
    if i == 0 { s[i] = iA } else { s[i] = iB }
  }
  var iU: Interval = iv_empty()
  for x in s { iU = union_iv(iU, x) }
  // The next push replaces the stack with the union and the plane.
  for i in 0 ..< s.count {
    if i == 0 { s[i] = iU } else { s[i] = iP }
  }
  // The difference walks the stack in order: the first item is the left operand.
  var iD: Interval = iv_empty()
  var first: bool = true
  for x in s {
    if first {
      iD = x
      first = false
    } else {
      iD = diff_iv(iD, x)
    }
  }
  return shade_hit(o, d, iD)
}
"
    .to_string()
}

/// The pixels of an n by n grid, as the LIR interpreter holds them (the unit square, centers).
fn grid(n: u32) -> Vec<(u32, u32, V)> {
    let mut out = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let uv = V::Vec(vec![(i as f32 + 0.5) / n as f32, (j as f32 + 0.5) / n as f32]);
            out.push((i, j, uv));
        }
    }
    out
}

#[test]
fn the_csg_program_lowers_verifies_and_agrees_with_the_ir_interpreter_on_a_16_by_16_grid() {
    let b = build(&csg_src(), &["render"]);
    let e = b.entry("render", 0);
    let (m, _glsl) = match compile(&b.prog, e) {
        Ok(x) => x,
        Err(f) => panic!("the CSG program does not lower: {f:?}"),
    };
    assert!(verify(&m).is_empty(), "the verifier found findings");
    for (_, _, uv) in grid(16) {
        agree(&b, &m, e, &[], std::slice::from_ref(&uv), &format!("at {uv:?}"));
    }
}

// ---- The stack store: what lowers now, and what still refuses ----

#[test]
fn a_store_into_a_list_item_lowers_and_agrees() {
    // The operand stack's direct form: a `var` list stored to through the counter of a count-bounded
    // for. The store changes an item only, so the count stays and the loop's bound cannot move under it.
    let b = build(
        "fn p(uv: vec2f) -> vec4f {
  var xs: [f32 max 4] = [1.0, 2.0, 3.0]
  for i in 0 ..< xs.count { xs[i] = 9.0 }
  var s: f32 = 0.0
  for x in xs { s += x }
  return vec4f(s, uv.x, 0.0, 1.0)
}",
        &["p"],
    );
    let e = b.entry("p", 0);
    let m = b.module(e);
    assert!(verify(&m).is_empty(), "the verifier found findings");
    for (_, _, uv) in grid(16) {
        agree(&b, &m, e, &[], std::slice::from_ref(&uv), &format!("at {uv:?}"));
    }
}

#[test]
fn a_store_into_a_field_of_a_list_item_lowers_and_agrees() {
    // A nested store: the item is a record and the store writes one of its fields.
    let b = build(
        "record P { x: f32, y: f32 }
fn p(uv: vec2f) -> vec4f {
  var ps: [P max 2] = [P(x: 1.0, y: 2.0), P(x: 3.0, y: 4.0)]
  for i in 0 ..< ps.count { ps[i].x = 10.0 }
  var s: f32 = 0.0
  for x in ps { s += x.x + x.y }
  return vec4f(s, uv.x, 0.0, 1.0)
}",
        &["p"],
    );
    let e = b.entry("p", 0);
    let (m, glsl) = compile(&b.prog, e).expect("lowers");
    assert!(verify(&m).is_empty(), "the verifier found findings");
    // The store is emitted as the list's items array, then the item's field.
    assert!(
        glsl.source.contains(".items[") && glsl.source.contains("].x = 10.0;"),
        "{}",
        glsl.source
    );
    for (_, _, uv) in grid(16) {
        agree(&b, &m, e, &[], std::slice::from_ref(&uv), &format!("at {uv:?}"));
    }
}

#[test]
fn a_store_with_an_index_the_proof_does_not_admit_is_r007() {
    // A literal index: the list may hold fewer items than its max, and Bench traps past the count, so
    // only the counter of `for <i> in 0 ..< <xs>.count` is admitted.
    let b = build(
        "fn p(uv: vec2f) -> vec4f {
  var xs: [f32 max 4] = [1.0, 2.0, 3.0]
  xs[0] = 9.0
  var s: f32 = 0.0
  for x in xs { s += x }
  return vec4f(s, uv.x, 0.0, 1.0)
}",
        &["p"],
    );
    let r = b.refusals(b.entry("p", 0));
    let n = r
        .iter()
        .find(|n| n.code == Code::R007)
        .expect("an R007 for the store's index");
    assert!(n.message.contains("store"), "{:?}", n.message);
}

#[test]
fn a_store_whose_loop_is_not_over_the_lists_count_is_r007() {
    // The counter's bound is a literal, not `<xs>.count`: the list may hold fewer items.
    let b = build(
        "fn p(uv: vec2f) -> vec4f {
  var xs: [f32 max 4] = [1.0, 2.0, 3.0]
  for i in 0 ..< 2 { xs[i] = 9.0 }
  var s: f32 = 0.0
  for x in xs { s += x }
  return vec4f(s, uv.x, 0.0, 1.0)
}",
        &["p"],
    );
    let r = b.refusals(b.entry("p", 0));
    assert!(
        r.iter().any(|n| n.code == Code::R007),
        "want R007 for the store's index, got {:?}",
        r.iter().map(|n| (n.code, &n.message)).collect::<Vec<_>>()
    );
}

#[test]
fn a_store_into_a_rebound_list_is_r007() {
    // The list is rebound, so its count can change and the loop's bound cannot be trusted.
    let b = build(
        "fn p(uv: vec2f) -> vec4f {
  var xs: [f32 max 4] = [1.0, 2.0, 3.0]
  xs = [4.0, 5.0]
  for i in 0 ..< xs.count { xs[i] = 9.0 }
  var s: f32 = 0.0
  for x in xs { s += x }
  return vec4f(s, uv.x, 0.0, 1.0)
}",
        &["p"],
    );
    let r = b.refusals(b.entry("p", 0));
    assert!(
        r.iter().any(|n| n.code == Code::R007),
        "want R007 for the rebound list's store, got {:?}",
        r.iter().map(|n| (n.code, &n.message)).collect::<Vec<_>>()
    );
}

#[test]
fn a_store_into_a_list_with_no_max_is_r002() {
    // A list with no `max` has no form on the GPU, so a store into it cannot lower.
    let b = build(
        "fn p(uv: vec2f) -> vec4f {
  var xs: [f32] = [1.0, 2.0]
  xs[0] = 9.0
  var s: f32 = 0.0
  for x in xs { s += x }
  return vec4f(s, uv.x, 0.0, 1.0)
}",
        &["p"],
    );
    let r = b.refusals(b.entry("p", 0));
    assert!(
        r.iter()
            .any(|n| n.code == Code::R002 && n.message.contains("a store into a list with no")),
        "want an R002 naming the store, got {:?}",
        r.iter().map(|n| (n.code, &n.message)).collect::<Vec<_>>()
    );
}

#[test]
fn indexing_a_rebound_list_is_refused_even_in_a_count_bounded_for() {
    // A rebound list is refused even for the one indexing form the GPU admits (a count-bounded for): the
    // proof requires the list to be stored to or rebound nowhere in the function, reads included.
    let b = build(
        "fn p(uv: vec2f) -> vec4f {
  var xs: [f32 max 4] = [1.0, 2.0, 3.0]
  xs = [4.0, 5.0]
  var s: f32 = 0.0
  for i in 0 ..< xs.count { s += xs[i] }
  return vec4f(s, uv.x, 0.0, 1.0)
}",
        &["p"],
    );
    let r = b.refusals(b.entry("p", 0));
    assert!(
        r.iter().any(|n| n.code == Code::R007),
        "want R007 for the rebound list's index, got {:?}",
        r.iter().map(|n| (n.code, &n.message)).collect::<Vec<_>>()
    );
}

#[test]
fn a_let_list_read_by_a_count_bounded_for_is_the_form_that_lowers() {
    // The read form, in miniature: a `let` list (never rebound) whose items a count-bounded for reads. It
    // lowers, verifies and agrees; a stored list loses this form (the proof refuses reads of a stored list),
    // so the probe folds its stack with `for <x> in <s>` instead.
    let src = "fn p(uv: vec2f) -> vec4f {
  let xs: [f32 max 4] = [1.0, 2.0, 3.0]
  var s: f32 = 0.0
  for i in 0 ..< xs.count { s += xs[i] }
  return vec4f(s, uv.x, 0.0, 1.0)
}";
    let b = build(src, &["p"]);
    let e = b.entry("p", 0);
    let m = b.module(e);
    assert!(verify(&m).is_empty());
    for (_, _, uv) in grid(16) {
        agree(&b, &m, e, &[], std::slice::from_ref(&uv), &format!("at {uv:?}"));
    }
}

// ---- The bar: a 64x64 render through the GPU lowering's interpreter, and the maximum difference against the
// plain Bench (IR) interpreter running the same query. Set CSG_PNG=<path> to write the picture. ----

fn png_crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn png_adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for part in bytes.chunks(5552) {
        for &x in part {
            a += u32::from(x);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let from = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = png_crc32(&out[from..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// A zlib stream holding `data` in stored (uncompressed) blocks, so no crate is needed and the bytes are stable.
fn png_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut blocks = data.chunks(65535).peekable();
    if blocks.peek().is_none() {
        out.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    }
    while let Some(block) = blocks.next() {
        let len = block.len() as u16;
        out.push(u8::from(blocks.peek().is_none()));
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&png_adler32(data).to_be_bytes());
    out
}

/// The PNG of `width` by `height` RGBA pixels (`rgba` is `width * height * 4` bytes, row-major, row 0 the top).
fn png_bytes(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let row = width as usize * 4;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for line in rgba.chunks(row.max(1)).take(height as usize) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    png_chunk(&mut out, b"IHDR", &header);
    png_chunk(&mut out, b"IDAT", &png_stored(&raw));
    png_chunk(&mut out, b"IEND", &[]);
    out
}

#[test]
fn the_csg_render_is_a_solid_and_matches_the_plain_interpreter() {
    let b = build(&csg_src(), &["render"]);
    let e = b.entry("render", 0);
    let m = b.module(e);
    let lir = LirInterp {
        module: &m,
        uniforms: b.uniform_values(&m, &[]),
    };
    let n = 64u32;
    let mut rgba = vec![0u8; (n * n * 4) as usize];
    let mut max_diff = 0.0f32;
    let mut colors = std::collections::HashSet::new();
    for (i, j, uv) in grid(n) {
        // The GPU lowering's interpreter, then the plain Bench (IR) interpreter, on the same pixel.
        let got = lir.run(m.funcs.len() - 1, vec![uv.clone()]);
        let V::Vec(c) = &got else {
            panic!("not a color: {got:?}")
        };
        let want = b.ir_run(e.func, vec![to_val(&uv)]);
        let Val::VecF(4, a) = &want else {
            panic!("not a color: {want:?}")
        };
        for k in 0..4 {
            max_diff = max_diff.max((c[k] - a[k] as f32).abs());
        }
        colors.insert(c.iter().map(|x| x.to_bits()).collect::<Vec<_>>());
        // Row j counts from the bottom (as GL reads it back); a PNG's row 0 is the top.
        let off = (((n - 1 - j) * n + i) * 4) as usize;
        for k in 0..4 {
            rgba[off + k] = (c[k].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    assert!(
        max_diff <= 1e-3,
        "the render differs from the interpreter by {max_diff}"
    );
    eprintln!(
        "csg render: {n}x{n}, {} colors, max difference against the IR interpreter {max_diff:?}",
        colors.len()
    );
    assert!(
        colors.len() >= 8,
        "the render holds {} colors: it is not a shaded solid",
        colors.len()
    );
    if let Some(path) = std::env::var_os("CSG_PNG") {
        std::fs::write(path, png_bytes(n, n, &rgba)).expect("writes the png");
    }
}
