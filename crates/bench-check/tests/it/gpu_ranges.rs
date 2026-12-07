//! `f32 in <lo>...<hi>` (MODULES.md `[range.type]`'s draft for the GPU, `[gpu.whole]`): the same range type over an `f32`,
//! so a float can be floored, clamped and then converted.

use crate::common::*;

#[test]
fn an_f32_range_takes_a_clamped_float() {
    accepts("fn f(x: f32) -> f32 {\n  let c: f32 in 0.0...8.0 = floor(x).clamped()\n  return c\n}");
}

#[test]
fn an_f32_range_is_still_an_f32() {
    accepts("fn f(c: f32 in 0.0...8.0) -> f32 { return c * 2.0 + 1.0 }");
}

#[test]
fn a_plain_f32_does_not_fit_an_f32_range() {
    refuses("fn put(c: f32 in 0.0...8.0) {}\nfn f(x: f32) { put(x) }", "A056");
}

#[test]
fn an_f64_does_not_clamp_into_an_f32_range() {
    refuses("fn f(x: f64) {\n  let c: f32 in 0.0...8.0 = x.clamped()\n}", "A007");
}

#[test]
fn a_clamp_refuses_an_operand_that_is_not_the_ranges_type() {
    // `[range.into]`: no conversion hides in `.clamped()`; the tip says to convert first
    for src in [
        "fn f(n: u32) -> int {\n  let k: int in 0...100 = n.clamped()\n  return k\n}",
        "fn f(n: u8) -> int {\n  let k: int in 0...100 = n.clamped()\n  return k\n}",
        "fn f(n: f32) -> f64 {\n  let k: f64 in 0.0...100.0 = n.clamped()\n  return k\n}",
    ] {
        refuses(src, "A007");
    }
}

#[test]
fn a_clamp_of_the_ranges_own_type_is_accepted() {
    accepts("fn f(n: int) -> int {\n  let k: int in 0...100 = n.clamped()\n  return k\n}");
    accepts("fn f(n: int) -> int {\n  let k: int in 0...100 = int(u32(3)).clamped()\n  return k\n}");
    accepts("fn f(n: f64) -> f64 {\n  let k: f64 in 0.0...1.0 = n.clamped()\n  return k\n}");
}

#[test]
fn an_f32_range_with_a_bound_an_f32_cannot_hold_is_refused() {
    refuses("fn f(c: f32 in 0.0...0.1) {}", "A055");
}

#[test]
fn a_literal_out_of_an_f32_range_is_refused() {
    refuses(
        "fn f() -> f32 {\n  let c: f32 in 0.0...8.0 = 9.0\n  return c\n}",
        "A009",
    );
}
