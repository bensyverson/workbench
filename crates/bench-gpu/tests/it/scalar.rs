//! Scalar, vector and control-flow programs held to the IR interpreter bit for bit: each helper is
//! reached from a pixel entry, then run on both interpreters over edge inputs.

use crate::common::*;
use crate::lir_interp::{LirInterp, V};
use bench_gpu::*;

/// A module whose entry reaches every helper in `helpers`, with the helpers' source.
pub struct Rig {
    pub b: Built,
    pub m: Module,
}

/// `helpers` is Bench source of functions; `reach` is the body of `p` (it must call them all).
pub fn rig(helpers: &str, reach: &str) -> Rig {
    let src = format!("{helpers}\nfn p(uv: vec2f) -> vec4f {{\n{reach}\n}}\n");
    let b = build(&src, &["p"]);
    let m = b.module(b.entry("p", 0));
    Rig { b, m }
}

impl Rig {
    /// Runs helper `name` on both interpreters with `args` and asserts bit-for-bit agreement.
    pub fn agree(&self, name: &str, args: &[V]) {
        let idx = self
            .m
            .funcs
            .iter()
            .position(|f| f.source == name)
            .unwrap_or_else(|| panic!("`{name}` was not reached"));
        let lir = LirInterp {
            module: &self.m,
            uniforms: self.b.uniform_values(&self.m, &[]),
        };
        let got = lir.run(idx, args.to_vec());
        let vals = args.iter().map(to_val).collect();
        let want = from_val(&self.b.ir_run(self.b.func(name), vals), self.m.funcs[idx].ret);
        assert!(got.same(&want), "{name}({args:?}): LIR {got:?} vs IR {want:?}");
    }
}

pub const INTS: [i32; 12] = [
    0,
    1,
    -1,
    7,
    31,
    32,
    255,
    -255,
    0x1234_5678,
    -0x0123_4567,
    i32::MAX,
    i32::MIN,
];
pub const UINTS: [u32; 8] = [0, 1, 3, 31, 0x8000_0000, 0xdead_beef, u32::MAX, 0x0001_0000];
pub const FLOATS: [f32; 14] = [
    0.0,
    -0.0,
    0.5,
    -0.5,
    1.5,
    -2.5,
    3.25,
    1e-3,
    123_456.7,
    -9e7,
    0.499_999_97,
    2.5,
    f32::NAN,
    f32::INFINITY,
];

#[test]
fn integer_wrapping_bits_shifts_and_conversions_agree() {
    let r = rig(
        "fn ints(a: int, b: int, u: u32, v: u32, k: f32) -> f32 {
  let x = a +% b
  let y = u *% 3
  let z = (u >> 3) ^ y
  let w = (~a) << b
  let h = (a & 255) | 1
  let s = (a -% b) >> b
  let t = (v << a) -% (u >> b)
  return f32(x) + f32(z) + k + f32(w) + f32(h) + f32(s) + f32(t) + f32(u) + k * 2.0
}
fn wrap_i(a: int, b: int) -> int { return (a +% b) *% (a -% b) }
fn wrap_u(a: u32, b: u32) -> u32 { return (a +% b) *% (a -% b) }
fn shifts_i(a: int, b: int) -> int { return (a << b) ^ (a >> b) }
fn shifts_u(a: u32, b: int) -> u32 { return (a << b) ^ (a >> b) }
fn nots(a: int, u: u32) -> u32 { return u ^ (~u) }
fn noti(a: int) -> int { return ~a }
fn minmax(a: int, b: int, u: u32, v: u32) -> int { return min(a, b) +% max(a, b) }
fn minmax_u(u: u32, v: u32) -> u32 { return min(u, v) +% max(u, v) }",
        "let a = ints(1, 2, 3, 4, 0.5) + f32(wrap_i(1, 2)) + f32(wrap_u(1, 2)) + f32(shifts_i(1, 2)) + f32(shifts_u(1, 2))
let b = f32(nots(1, 2)) + f32(noti(1)) + f32(minmax(1, 2, 3, 4)) + f32(minmax_u(1, 2))
return vec4f(a, b, 0.0, 1.0)",
    );
    for &a in &INTS {
        for &b in &INTS {
            r.agree("wrap_i", &[V::I(a), V::I(b)]);
            r.agree("shifts_i", &[V::I(a), V::I(b)]);
            r.agree("minmax", &[V::I(a), V::I(b), V::U(1), V::U(2)]);
            r.agree("ints", &[V::I(a), V::I(b), V::U(a as u32), V::U(b as u32), V::F(1.5)]);
        }
        r.agree("noti", &[V::I(a)]);
        for &u in &UINTS {
            r.agree("shifts_u", &[V::U(u), V::I(a)]);
            r.agree("nots", &[V::I(a), V::U(u)]);
        }
    }
    for &u in &UINTS {
        for &v in &UINTS {
            r.agree("wrap_u", &[V::U(u), V::U(v)]);
            r.agree("minmax_u", &[V::U(u), V::U(v)]);
        }
    }
}

#[test]
fn shift_counts_are_masked_to_the_width() {
    // A count of 33 shifts by 1 and a negative count is masked the same way (`[decide.shift]`).
    let r = rig(
        "fn sh(a: int, c: int) -> int { return a << c }\nfn shr(a: u32, c: int) -> u32 { return a >> c }",
        "return vec4f(f32(sh(1, 2)), f32(shr(8, 1)), 0.0, 1.0)",
    );
    let lir = LirInterp {
        module: &r.m,
        uniforms: vec![],
    };
    let at = |name: &str| r.m.funcs.iter().position(|f| f.source == name).unwrap();
    assert!(lir.run(at("sh"), vec![V::I(1), V::I(33)]).same(&V::I(2)));
    assert!(lir.run(at("sh"), vec![V::I(1), V::I(-31)]).same(&V::I(2)));
    assert!(
        lir.run(at("shr"), vec![V::U(0x8000_0000), V::I(35)])
            .same(&V::U(0x1000_0000))
    );
    for c in [-70, -33, -1, 0, 1, 31, 32, 33, 63, 64, 1000] {
        r.agree("sh", &[V::I(1), V::I(c)]);
        r.agree("sh", &[V::I(-5), V::I(c)]);
        r.agree("shr", &[V::U(0x8000_0001), V::I(c)]);
    }
}

#[test]
fn float_math_comparisons_and_conversions_agree() {
    let r = rig(
        "fn arith(a: f32, b: f32) -> f32 { return (a + b) * (a - b) / (b + 0.25) - (-a) }
fn math1(a: f32) -> f32 {
  return sin(a) + cos(a) + tan(a) + sqrt(a) + abs(a) + floor(a) + ceil(a) + trunc(a) + exp(a) + log(a) + sign(a)
}
fn rounds(a: f32) -> f32 { return roundHalfUp(a) + roundHalfAway(a) * 2.0 + roundHalfEven(a) * 4.0 }
fn math2(a: f32, b: f32) -> f32 { return atan2(a, b) + pow(a, b) + hypot(a, b) + min(a, b) + max(a, b) + mix(a, b, 0.25) }
fn hyp3(a: f32, b: f32) -> f32 { return hypot(a, b, a - b) }
fn cmp(a: f32, b: f32) -> f32 {
  var n: f32 = 0.0
  if a < b { n += 1.0 }
  if a <= b { n += 2.0 }
  if a > b { n += 4.0 }
  if a >= b { n += 8.0 }
  if a == b { n += 16.0 }
  if a != b { n += 32.0 }
  if !(a < b) && (a == a || b == b) { n += 64.0 }
  return n
}
fn conv(i: int, u: u32) -> f32 { return f32(i) + f32(u) }
fn pick(a: f32, b: f32) -> f32 { return if a < b { a * 2.0 } else { b / 2.0 } }",
        "let v = arith(1.0, 2.0) + math1(1.5) + rounds(2.5) + math2(1.0, 2.0) + hyp3(1.0, 2.0) + cmp(1.0, 2.0) + conv(1, 2) + pick(1.0, 2.0)
return vec4f(v, 0.0, 0.0, 1.0)",
    );
    for &a in &FLOATS {
        r.agree("math1", &[V::F(a)]);
        r.agree("rounds", &[V::F(a)]);
        for &b in &FLOATS {
            r.agree("arith", &[V::F(a), V::F(b)]);
            r.agree("math2", &[V::F(a), V::F(b)]);
            r.agree("hyp3", &[V::F(a), V::F(b)]);
            r.agree("cmp", &[V::F(a), V::F(b)]);
            r.agree("pick", &[V::F(a), V::F(b)]);
        }
    }
    for &i in &INTS {
        for &u in &UINTS {
            r.agree("conv", &[V::I(i), V::U(u)]);
        }
    }
}

fn vecs() -> Vec<V> {
    [[0.5, -1.5, 2.0], [0.0, 0.0, 0.0], [3.0e7, 1e-3, -7.25], [1.0, 2.0, 3.0]]
        .iter()
        .map(|c| V::Vec(c.to_vec()))
        .collect()
}

#[test]
fn vector_operations_agree() {
    let r = rig(
        "fn vadd(a: vec3f, b: vec3f) -> vec3f { return a + b - (a / 2.0) }
fn vscale(a: vec3f, t: f32) -> vec3f { return a * t + (-a) / t }
fn vdot(a: vec3f, b: vec3f) -> f32 { return dot(a, b) + length(a) }
fn vnorm(a: vec3f) -> vec3f { return normalize(a) }
fn vcross(a: vec3f, b: vec3f) -> vec3f { return cross(a, b) }
fn vmix(a: vec3f, b: vec3f, t: f32) -> vec3f { return mix(a, b, t) }
fn vcomp(a: vec3f, t: f32) -> vec3f {
  var v = a
  v.y = t
  return vec3f(v.x, v.y, a.z + v.z)
}
fn v2(a: vec2f, b: vec2f) -> vec2f { return a + b + vec2f(dot(a, b), length(b)) }
fn v4(a: vec4f) -> vec4f { return normalize(a) + a }
fn veq(a: vec3f, b: vec3f) -> f32 { return if a == b { 1.0 } else { if a != b { 2.0 } else { 3.0 } } }",
        "let a = vec3f(1.0, 2.0, 3.0)
let w = vadd(a, a) + vscale(a, 2.0) + vnorm(a) + vcross(a, a) + vmix(a, a, 0.5) + vcomp(a, 1.0)
let q = v4(vec4f(1.0, 2.0, 3.0, 4.0)) + vec4f(v2(uv, uv).x, vdot(a, a), veq(a, a), 0.0)
return vec4f(w.x + q.x, w.y, w.z, 1.0)",
    );
    for a in vecs() {
        r.agree("vnorm", std::slice::from_ref(&a));
        r.agree("vcomp", &[a.clone(), V::F(0.75)]);
        r.agree("vscale", &[a.clone(), V::F(0.3)]);
        for b in vecs() {
            r.agree("vadd", &[a.clone(), b.clone()]);
            r.agree("vdot", &[a.clone(), b.clone()]);
            r.agree("vcross", &[a.clone(), b.clone()]);
            r.agree("vmix", &[a.clone(), b.clone(), V::F(0.37)]);
            r.agree("veq", &[a.clone(), b.clone()]);
        }
    }
    let two = |x: f32, y: f32| V::Vec(vec![x, y]);
    r.agree("v2", &[two(1.5, -2.0), two(0.25, 8.0)]);
    r.agree("v4", &[V::Vec(vec![1.0, -2.0, 0.5, 4.0])]);
}

#[test]
fn loops_branches_break_continue_and_helpers_agree() {
    let r = rig(
        "fn looped(n: int, x: f32) -> f32 {
  var acc: f32 = x
  var i2: int = 0
  for i in 0 ..< n {
    if i == 3 { continue }
    if acc > 1000.0 { break }
    for j in i ..< 4 {
      acc = acc * 1.5 + f32(j)
      if j == 2 { break }
    }
    i2 = i2 +% i
  }
  return acc + f32(i2)
}
fn lazy(a: f32, b: f32) -> f32 {
  let ok = a > 0.0 && b / a > 1.0
  let any = a > 5.0 || b < 0.0
  var r: f32 = 0.0
  if ok { r = 1.0 } else if any { r = 2.0 } else { r = 3.0 }
  return r
}
fn count_up(lo: int, hi: int) -> int {
  var s: int = 0
  for k in lo ..< hi { s = s +% (k *% k) }
  return s
}
fn early(x: f32) -> f32 {
  if x < 0.0 { return -x }
  if x > 10.0 { return 10.0 }
  return x
}",
        "let a = looped(5, 1.0) + lazy(1.0, 2.0) + f32(count_up(1, 4)) + early(3.0)
return vec4f(a, 0.0, 0.0, 1.0)",
    );
    for n in [-2, 0, 1, 3, 4, 7] {
        for x in [0.0, 1.0, -3.0, 1500.0] {
            r.agree("looped", &[V::I(n), V::F(x)]);
        }
    }
    for &a in &FLOATS {
        for &b in &FLOATS {
            r.agree("lazy", &[V::F(a), V::F(b)]);
        }
        r.agree("early", &[V::F(a)]);
    }
    for (lo, hi) in [(0, 0), (0, 5), (3, 2), (1, 70000), (i32::MAX - 5, i32::MAX)] {
        r.agree("count_up", &[V::I(lo), V::I(hi)]);
    }
}

#[test]
fn a_loop_bound_is_evaluated_once() {
    // `n` changes inside the body; the loop still runs for its starting value.
    let r = rig(
        "fn bound(n0: int) -> int {
  var n = n0
  var runs = 0
  for i in 0 ..< n {
    n = n +% 1
    runs = runs +% 1
  }
  return runs
}",
        "return vec4f(f32(bound(3)), 0.0, 0.0, 1.0)",
    );
    let at = r.m.funcs.iter().position(|f| f.source == "bound").unwrap();
    let lir = LirInterp {
        module: &r.m,
        uniforms: vec![],
    };
    assert!(lir.run(at, vec![V::I(3)]).same(&V::I(3)));
    for n in [0, 1, 3, 9] {
        r.agree("bound", &[V::I(n)]);
    }
    // The emitter hoists the bound, since a GLSL test is re-evaluated each pass.
    let glsl = emit(&r.m);
    assert!(glsl.source.contains("wb_end1 = n"), "{}", glsl.source);
}
