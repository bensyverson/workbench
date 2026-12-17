//! The trap proof pass (MODULES.md `[gpu.proven]`, `[gpu.whole]`): each proof admits its operation, the GPU form
//! agrees bit for bit with the IR interpreter, and the near miss of each is still refused R007.

use crate::common::*;
use crate::lir_interp::V;
use crate::scalar::{FLOATS, INTS, UINTS, rig};
use bench_gpu::*;

const REACH: &str = "return vec4f(0.0, 0.0, 0.0, 1.0)";

/// The refusals of a program whose pixel function reaches `helpers` by `call`.
fn refused(helpers: &str, call: &str) -> Vec<NotLowered> {
    let src = format!("{helpers}\nfn p(uv: vec2f) -> vec4f {{\n  return vec4f({call}, 0.0, 0.0, 1.0)\n}}\n");
    let b = build(&src, &["p"]);
    b.refusals(b.entry("p", 0))
}

fn lowers_all(helpers: &str, call: &str) -> Module {
    let src = format!("{helpers}\nfn p(uv: vec2f) -> vec4f {{\n  return vec4f({call}, 0.0, 0.0, 1.0)\n}}\n");
    let b = build(&src, &["p"]);
    b.module(b.entry("p", 0))
}

fn only_r007(r: &[NotLowered]) {
    assert!(!r.is_empty() && r.iter().all(|n| n.code == Code::R007), "{r:?}");
}

const FLOOR_CLAMP_INT: &str =
    "fn cell(x: f32) -> int {\n  let c: f32 in -64.0...64.0 = floor(x).clamped()\n  return int(c)\n}\n";

#[test]
fn floor_clamp_convert_is_admitted_and_agrees() {
    let r = rig(FLOOR_CLAMP_INT, "return vec4f(f32(cell(uv.x)), 0.0, 0.0, 1.0)");
    for x in FLOATS {
        r.agree("cell", &[V::F(x)]);
    }
    r.agree("cell", &[V::F(f32::NAN)]);
    r.agree("cell", &[V::F(1.0e9)]);
    r.agree("cell", &[V::F(-1.0e9)]);
}

#[test]
fn an_unclamped_floor_is_still_refused() {
    only_r007(&refused(
        "fn cell(x: f32) -> int { return int(floor(x)) }",
        "f32(cell(uv.x))",
    ));
}

#[test]
fn a_clamp_that_is_not_whole_is_still_refused() {
    // no floor: the clamped value may be 0.5
    only_r007(&refused(
        "fn cell(x: f32) -> int {\n  let c: f32 in -64.0...64.0 = x.clamped()\n  return int(c)\n}",
        "f32(cell(uv.x))",
    ));
}

#[test]
fn a_clamp_wider_than_the_target_is_still_refused() {
    only_r007(&refused(
        "fn cell(x: f32) -> u32 {\n  let c: f32 in -64.0...64.0 = floor(x).clamped()\n  return u32(c)\n}",
        "f32(cell(uv.x))",
    ));
}

#[test]
fn a_mask_keeps_a_negative_cell_in_a_u32() {
    let helpers = "fn word(x: f32) -> u32 {\n  let q: f32 in -100.0...100.0 = floor(x).clamped()\n  let col = int(q)\n  return u32(col & 65535)\n}\n";
    let r = rig(helpers, "return vec4f(f32(word(uv.x)), 0.0, 0.0, 1.0)");
    for x in FLOATS {
        r.agree("word", &[V::F(x)]);
    }
    r.agree("word", &[V::F(-37.5)]);
    // without the mask the negative cell does not fit a u32
    only_r007(&refused(
        "fn word(x: f32) -> u32 {\n  let q: f32 in -100.0...100.0 = floor(x).clamped()\n  return u32(int(q))\n}",
        "f32(word(uv.x))",
    ));
}

#[test]
fn ranged_integer_arithmetic_whose_interval_fits_is_admitted() {
    let helpers = "fn calc(n: int) -> int {\n  let k: int in 0...100 = n.clamped()\n  let m: int in -5...5 = n.clamped()\n  return k * 3 + m - k / 7 + k % 7 - abs(m) + -m\n}\n";
    let r = rig(helpers, "return vec4f(f32(calc(2)), 0.0, 0.0, 1.0)");
    for n in INTS {
        r.agree("calc", &[V::I(n)]);
    }
}

#[test]
fn integer_arithmetic_that_may_overflow_is_still_refused() {
    only_r007(&refused("fn calc(n: int) -> int { return n + 1 }", "f32(calc(2))"));
    only_r007(&refused(
        "fn calc(n: int) -> int {\n  let k: int in 0...2000000000 = n.clamped()\n  return k * 3\n}",
        "f32(calc(2))",
    ));
}

#[test]
fn division_by_a_constant_is_admitted_for_an_unsigned_or_nonnegative_dividend() {
    let helpers = "fn ud(n: u32) -> u32 { return n / 7 + n % 5 }\nfn sd(n: int) -> int {\n  let k: int in 0...1000 = n.clamped()\n  return k / 7 + k % 5\n}\n";
    let r = rig(helpers, "return vec4f(f32(ud(3)) + f32(sd(3)), 0.0, 0.0, 1.0)");
    for n in UINTS {
        r.agree("ud", &[V::U(n)]);
    }
    for n in INTS {
        r.agree("sd", &[V::I(n)]);
    }
}

#[test]
fn division_that_may_be_by_zero_or_of_a_negative_is_still_refused() {
    only_r007(&refused("fn d(n: int, z: int) -> int { return n / z }", "f32(d(4, 2))"));
    only_r007(&refused("fn d(n: int) -> int { return n / 7 }", "f32(d(4))"));
    only_r007(&refused("fn d(n: int) -> int { return n % 7 }", "f32(d(4))"));
    only_r007(&refused("fn d(n: u32) -> u32 { return n / 0 }", "f32(d(4))"));
}

#[test]
fn a_constant_component_of_a_vector_is_admitted_and_one_that_is_not_constant_is_refused() {
    lowers_all("fn c(v: vec3f) -> f32 { return v[2] }", "c(vec3f(1.0, 2.0, 3.0))");
    only_r007(&refused(
        "fn c(v: vec3f, i: int) -> f32 { return v[i] }",
        "c(vec3f(1.0, 2.0, 3.0), 1)",
    ));
}

#[test]
fn a_clamp_is_two_selects_and_a_nan_is_lo() {
    let helpers = "fn hold(x: f32) -> f32 {\n  let c: f32 in -2.0...8.0 = x.clamped()\n  return c\n}\nfn holdi(n: int) -> int {\n  let c: int in -2...8 = n.clamped()\n  return c\n}\n";
    let r = rig(helpers, "return vec4f(hold(uv.x) + f32(holdi(3)), 0.0, 0.0, 1.0)");
    for x in FLOATS {
        r.agree("hold", &[V::F(x)]);
    }
    r.agree("hold", &[V::F(f32::NAN)]);
    for n in INTS {
        r.agree("holdi", &[V::I(n)]);
    }
    let _ = REACH;
}

/// The slot check reads the same proofs: a function's needs list `trap` only for what is not proven.
#[test]
fn the_needs_check_drops_a_proven_trap_and_keeps_the_rest() {
    let traps = |helpers: &str, name: &str| {
        let b = build(helpers, &[name]);
        bench_ir::needs_of(&b.prog, b.func(name))
            .iter()
            .any(|n| n.need == bench_ir::Need::Trap)
    };
    assert!(!traps(FLOOR_CLAMP_INT, "cell"));
    assert!(traps("fn cell(x: f32) -> int { return int(floor(x)) }", "cell"));
    assert!(traps("fn d(n: int, z: int) -> int { return n / z }", "d"));
}

/// `wb bench check` reads `needs_with_all_traps`, not `needs_of`: a store the proof admits must be no `trap` there
/// either, or the author's program lowers on the GPU and is refused by the check (found by a browser parity run).
#[test]
fn the_checks_trap_gate_admits_a_proven_list_item_store_and_keeps_the_rest() {
    let traps = |src: &str, name: &str| {
        let b = build(src, &[name]);
        bench_ir::needs_with_all_traps(&b.prog, b.func(name))
            .iter()
            .any(|n| n.need == bench_ir::Need::Trap)
    };
    let counter = "fn fill(n: int) -> f32 {
  var xs: [f32 max 4] = [1.0, 2.0, 3.0]
  for i in 0 ..< xs.count {
    xs[i] = 5.0
  }
  var t: f32 = 0.0
  for x in xs {
    t = t + x
  }
  return t
}";
    assert!(
        !traps(counter, "fill"),
        "a store at the counter of a count-bounded loop is proven"
    );
    let literal = "fn fill(n: int) -> f32 {
  var xs: [f32 max 4] = [1.0, 2.0, 3.0]
  xs[0] = 5.0
  return 0.0
}";
    assert!(traps(literal, "fill"), "a store at a literal index is not proven");
}

fn messages(helpers: &str, call: &str) -> String {
    refused(helpers, call)
        .iter()
        .map(|n| n.message.clone())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn each_near_miss_names_its_fix() {
    let m = messages("fn cell(x: f32) -> int { return int(floor(x)) }", "f32(cell(uv.x))");
    assert!(m.contains("clamped") && m.contains("floor"), "{m}");
    let m = messages("fn d(n: int, z: int) -> int { return n / z }", "f32(d(4, 2))");
    assert!(m.contains("nonzero literal"), "{m}");
    let m = messages("fn a(n: int) -> int { return n + 1 }", "f32(a(4))");
    assert!(m.contains("+%"), "{m}");
}
