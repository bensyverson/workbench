//! The kit's `roots` package: the real roots of a quadratic, cubic and quartic, sorted
//! ascending with a double root listed once. Each case builds its polynomial by multiplying
//! out (x - r1)(x - r2)... from KNOWN roots, so the expected roots are exact by construction,
//! and the program itself compares with a stated tolerance (`1e-12`, or a relative one where
//! the case names it) and answers `true`.

use crate::common;

/// The comparison helper every case carries: same count, each root within `tol`.
const CLOSE: &str = "\
fn closeTo(rs: [f64], ys: [f64], tol: f64) -> bool {
  if rs.count != ys.count { return false }
  for i in 0 ..< ys.count {
    if abs(rs[i] - ys[i]) > tol { return false }
  }
  return true
}
";

fn want(src: &str) {
    assert_eq!(common::show(src), "true", "roots disagree: {src}");
}

// Quadratic

#[test]
fn quadratic_two_roots() {
    want(&format!(
        "use roots {{ solveQuadratic }}\n{CLOSE}\
fn main() -> bool {{
  // (x - 1)(x - 2) = x^2 - 3x + 2
  let r1 = 1.0
  let r2 = 2.0
  let rs = solveQuadratic(1.0, -(r1 + r2), r1 * r2)
  return closeTo(rs, [r1, r2], 1e-12)
}}
"
    ));
}

#[test]
fn quadratic_double_root_listed_once() {
    want(&format!(
        "use roots {{ solveQuadratic }}\n{CLOSE}\
fn main() -> bool {{
  // (x - 1)(x - 1) = x^2 - 2x + 1
  let r = 1.0
  let rs = solveQuadratic(1.0, -(2.0 * r), r * r)
  return closeTo(rs, [r], 1e-12)
}}
"
    ));
}

#[test]
fn quadratic_no_real_root() {
    want(&format!(
        "use roots {{ solveQuadratic }}\n{CLOSE}\
fn main() -> bool {{
  // x^2 + 1: the roots are imaginary
  return closeTo(solveQuadratic(1.0, 0.0, 1.0), [], 1e-12)
}}
"
    ));
}

#[test]
fn quadratic_zero_leading_coefficient_falls_back_to_linear() {
    want(&format!(
        "use roots {{ solveQuadratic }}\n{CLOSE}\
fn main() -> bool {{
  // 2x - 4 = 0, the x^2 term gone
  return closeTo(solveQuadratic(0.0, 2.0, -4.0), [2.0], 1e-12)
}}
"
    ));
}

#[test]
fn quadratic_b_zero() {
    want(&format!(
        "use roots {{ solveQuadratic }}\n{CLOSE}\
fn main() -> bool {{
  // x^2 - 4 = (x - 2)(x + 2)
  let r = 2.0
  let rs = solveQuadratic(1.0, 0.0, -(r * r))
  return closeTo(rs, [-r, r], 1e-12)
}}
"
    ));
}

#[test]
fn quadratic_cancellation_keeps_the_small_root() {
    want(&format!(
        "use roots {{ solveQuadratic }}\n{CLOSE}\
fn main() -> bool {{
  // (x - 1e8)(x - 1e-8): b^2 >> 4ac; the stable form holds the small root to 1e-12 relative
  let big = 1e8
  let small = 1e-8
  let rs = solveQuadratic(1.0, -(big + small), big * small)
  if rs.count != 2 {{ return false }}
  if abs(rs[1] - big) > 1e-9 * big {{ return false }}
  return abs(rs[0] - small) <= 1e-12 * small
}}
"
    ));
}

#[test]
fn quadratic_all_zero_is_empty() {
    want(&format!(
        "use roots {{ solveQuadratic }}\n{CLOSE}\
fn main() -> bool {{
  return closeTo(solveQuadratic(0.0, 0.0, 0.0), [], 1e-12)
}}
"
    ));
}

// Cubic

#[test]
fn cubic_three_real_roots() {
    want(&format!(
        "use roots {{ solveCubic }}\n{CLOSE}\
fn main() -> bool {{
  // (x - 1)(x - 2)(x - 3)
  let r1 = 1.0
  let r2 = 2.0
  let r3 = 3.0
  let rs = solveCubic(1.0, -(r1 + r2 + r3),
    r1 * r2 + r1 * r3 + r2 * r3, -(r1 * r2 * r3))
  return closeTo(rs, [r1, r2, r3], 1e-12)
}}
"
    ));
}

#[test]
fn cubic_one_real_root() {
    want(&format!(
        "use roots {{ solveCubic }}\n{CLOSE}\
fn main() -> bool {{
  // (x - 1)(x^2 + 1): only x = 1 is real
  let r = 1.0
  let rs = solveCubic(1.0, -r, r, -r)
  return closeTo(rs, [r], 1e-12)
}}
"
    ));
}

#[test]
fn cubic_triple_root_listed_once() {
    want(&format!(
        "use roots {{ solveCubic }}\n{CLOSE}\
fn main() -> bool {{
  // (x - 2)^3
  let r = 2.0
  let rs = solveCubic(1.0, -(3.0 * r), 3.0 * r * r, -(r * r * r))
  return closeTo(rs, [r], 1e-12)
}}
"
    ));
}

#[test]
fn cubic_zero_leading_coefficient_falls_back() {
    want(&format!(
        "use roots {{ solveCubic }}\n{CLOSE}\
fn main() -> bool {{
  // x^2 - 4 with the cubic term gone
  let r = 2.0
  let rs = solveCubic(0.0, 1.0, 0.0, -(r * r))
  return closeTo(rs, [-r, r], 1e-12)
}}
"
    ));
}

#[test]
fn cubic_all_zero_is_empty() {
    want(&format!(
        "use roots {{ solveCubic }}\n{CLOSE}\
fn main() -> bool {{
  return closeTo(solveCubic(0.0, 0.0, 0.0, 0.0), [], 1e-12)
}}
"
    ));
}

// Quartic

#[test]
fn quartic_four_real_roots() {
    want(&format!(
        "use roots {{ solveQuartic }}\n{CLOSE}\
fn main() -> bool {{
  // (x + 3)(x + 1)(x - 1)(x - 2) = x^4 + x^3 - 7x^2 - x + 6
  let r1 = -3.0
  let r2 = -1.0
  let r3 = 1.0
  let r4 = 2.0
  // multiply out (x + 3)(x + 1) = x^2 + 4x + 3 and (x - 1)(x - 2) = x^2 - 3x + 2
  let p = 4.0
  let q = 3.0
  let s = -3.0
  let t = 2.0
  let rs = solveQuartic(1.0, p + s, q + p * s + t, p * t + q * s, q * t)
  return closeTo(rs, [r1, r2, r3, r4], 1e-12)
}}
"
    ));
}

#[test]
fn quartic_two_real_roots() {
    want(&format!(
        "use roots {{ solveQuartic }}\n{CLOSE}\
fn main() -> bool {{
  // (x - 1)(x - 2)(x^2 + 1): only 1 and 2 are real
  let r1 = 1.0
  let r2 = 2.0
  // (x - 1)(x - 2) = x^2 - 3x + 2, times (x^2 + 1)
  let rs = solveQuartic(1.0, -3.0, 3.0, -3.0, 2.0)
  return closeTo(rs, [r1, r2], 1e-12)
}}
"
    ));
}

#[test]
fn quartic_no_real_roots() {
    want(&format!(
        "use roots {{ solveQuartic }}\n{CLOSE}\
fn main() -> bool {{
  // (x^2 + 1)(x^2 + 2) = x^4 + 3x^2 + 2
  return closeTo(solveQuartic(1.0, 0.0, 3.0, 0.0, 2.0), [], 1e-12)
}}
"
    ));
}

#[test]
fn quartic_biquadratic() {
    want(&format!(
        "use roots {{ solveQuartic }}\n{CLOSE}\
fn main() -> bool {{
  // x^4 - 5x^2 + 4 = (x - 2)(x - 1)(x + 1)(x + 2)
  let rs = solveQuartic(1.0, 0.0, -5.0, 0.0, 4.0)
  return closeTo(rs, [-2.0, -1.0, 1.0, 2.0], 1e-12)
}}
"
    ));
}

#[test]
fn quartic_zero_leading_coefficient_falls_back() {
    want(&format!(
        "use roots {{ solveQuartic }}\n{CLOSE}\
fn main() -> bool {{
  // (x - 2)^3 with the quartic term gone
  let r = 2.0
  let rs = solveQuartic(0.0, 1.0, -(3.0 * r), 3.0 * r * r, -(r * r * r))
  return closeTo(rs, [r], 1e-12)
}}
"
    ));
}

#[test]
fn quartic_all_zero_is_empty() {
    want(&format!(
        "use roots {{ solveQuartic }}\n{CLOSE}\
fn main() -> bool {{
  return closeTo(solveQuartic(0.0, 0.0, 0.0, 0.0, 0.0), [], 1e-12)
}}
"
    ));
}

// Review findings (2026-12-18): multiple roots, tiny roots, huge-plus-tiny, near-double pairs,
// overflow and scale. Each case is exact by construction or checked by residual.

/// `closeRel`: same count, each root within `rel` of the expected one, relative to its size
/// (absolute below 1e-300); `rootOf`: whether `<x>` is a root of `<co>` (highest degree first)
/// by its residual relative to the sum of its terms' sizes; `allFinite`.
const CHECKS: &str = "\
fn closeRel(rs: [f64], ys: [f64], rel: f64) -> bool {
  if rs.count != ys.count { return false }
  for i in 0 ..< ys.count {
    if abs(rs[i] - ys[i]) > rel * max(abs(ys[i]), 1e-300) { return false }
  }
  return true
}
fn rootOf(co: [f64], x: f64, tol: f64) -> bool {
  var v = 0.0
  var size = 0.0
  for c in co {
    v = v * x + c
    size = size * abs(x) + abs(c)
  }
  return abs(v) <= tol * size
}
fn rootOfSafe(co: [f64], x: f64, tol: f64) -> bool {
  // residual relative to the terms' sizes, evaluated in 1/x when |x| > 1 so no power overflows
  var v = 0.0
  var size = 0.0
  if abs(x) <= 1.0 {
    for c in co {
      v = v * x + c
      size = size * abs(x) + abs(c)
    }
  } else {
    let y = 1.0 / x
    var i = co.count - 1
    while i >= 0 {
      v = v * y + co[i]
      size = size * abs(y) + abs(co[i])
      i -= 1
    }
  }
  return abs(v) <= tol * size
}
fn sound(co: [f64], rs: [f64]) -> bool {
  for i in 0 ..< rs.count {
    if rs[i] - rs[i] != 0.0 { return false }
    if i > 0 && rs[i] <= rs[i - 1] { return false }
    if rootOfSafe(co, rs[i], 1e-9) == false { return false }
  }
  return true
}
fn allFinite(rs: [f64]) -> bool {
  for r in rs {
    if r - r != 0.0 { return false }
  }
  return true
}
fn has(rs: [f64], y: f64, rel: f64) -> bool {
  for r in rs {
    if abs(r - y) <= rel * abs(y) { return true }
  }
  return false
}
";

fn program(uses: &str, body: &str) -> String {
    format!("use roots {{ {uses} }}\n{CLOSE}{CHECKS}fn main() -> bool {{\n{body}\n}}\n")
}

#[test]
fn cubic_double_root_integer_pairs_all_found() {
    // (x - a)^2 (x - b) for every integer a != b in -6...6, zero among them: the roots a and b
    want(&program(
        "solveCubic",
        "  for a in -6 ..< 7 {
    for b in -6 ..< 7 {
      if a != b {
        let fa = f64(a)
        let fb = f64(b)
        let rs = solveCubic(1.0, -(2.0 * fa + fb), fa * fa + 2.0 * fa * fb, -(fa * fa * fb))
        let ys = [min(fa, fb), max(fa, fb)]
        if closeTo(rs, ys, 1e-7) == false { return false }
      }
    }
  }
  return true",
    ));
}

#[test]
fn cubic_named_double_roots_from_the_review() {
    // (x + 1)^2 (x - 6) returned [6]; (x + 6)^2 (x - 1) returned [1]; (x + 6)^2 (x + 1) split in three
    want(&program(
        "solveCubic",
        "  let a = closeRel(solveCubic(1.0, -4.0, -11.0, -6.0), [-1.0, 6.0], 1e-7)
  let b = closeRel(solveCubic(1.0, 11.0, 24.0, -36.0), [-6.0, 1.0], 1e-7)
  let c = closeRel(solveCubic(1.0, 13.0, 48.0, 36.0), [-6.0, -1.0], 1e-7)
  return a && b && c",
    ));
}

#[test]
fn quartic_double_root_integer_quadruples_all_found() {
    // (x - a)^2 (x - b)(x - c) for integers in -4...4 with b < c, both different from a
    want(&program(
        "solveQuartic",
        "  for a in -4 ..< 5 {
    for b in -4 ..< 5 {
      for c in b + 1 ..< 5 {
        if a != b && a != c {
          let fa = f64(a)
          let fb = f64(b)
          let fc = f64(c)
          // (x^2 - 2a x + a^2)(x^2 - (b + c) x + b c)
          let s = fb + fc
          let pr = fb * fc
          let rs = solveQuartic(1.0, -(2.0 * fa + s), fa * fa + 2.0 * fa * s + pr,
            -(fa * fa * s + 2.0 * fa * pr), fa * fa * pr)
          if rs.count != 3 { return false }
          // sorted ascending: the three distinct values in order
          let lo = min(fa, min(fb, fc))
          let hi = max(fa, max(fb, fc))
          let ys = [lo, fa + fb + fc - lo - hi, hi]
          if closeTo(rs, ys, 1e-7) == false { return false }
        }
      }
    }
  }
  return true",
    ));
}

#[test]
fn quartic_two_double_roots_and_a_triple_root() {
    want(&program(
        "solveQuartic",
        "  // (x - 1)^2 (x + 2)^2 = x^4 + 2x^3 - 3x^2 - 4x + 4
  let a = closeRel(solveQuartic(1.0, 2.0, -3.0, -4.0, 4.0), [-2.0, 1.0], 1e-7)
  // (x - 3)^3 (x + 1) = x^4 - 8x^3 + 18x^2 - 27 ... expanded: (x^3 - 9x^2 + 27x - 27)(x + 1)
  let b = solveQuartic(1.0, -8.0, 18.0, 0.0, -27.0)
  // (x - 2)^4
  let c = solveQuartic(1.0, -8.0, 24.0, -32.0, 16.0)
  return a && b.count == 2 && abs(b[0] + 1.0) < 1e-5 && abs(b[1] - 3.0) < 1e-5 && c.count == 1 && abs(c[0] - 2.0) < 1e-3",
    ));
}

#[test]
fn quadratic_tiny_roots_stay_two() {
    // sameRoot used an absolute tolerance: 1e-12 and 3e-12 collapsed to one
    want(&program(
        "solveQuadratic",
        "  let a = closeRel(solveQuadratic(1.0, -4e-12, 3e-24), [1e-12, 3e-12], 1e-9)
  let b = closeRel(solveQuadratic(1.0, -3e-9, 2e-18), [1e-9, 2e-9], 1e-9)
  return a && b",
    ));
}

#[test]
fn cubic_and_quartic_tiny_roots_stay_separate() {
    want(&program(
        "solveCubic, solveQuartic",
        "  let a = closeRel(solveCubic(1.0, -6e-12, 11e-24, -6e-36), [1e-12, 2e-12, 3e-12], 1e-9)
  // (x - 1e-12)(x - 2e-12)(x - 3e-12)(x - 4e-12)
  let b = closeRel(solveQuartic(1.0, -1e-11, 35e-24, -50e-36, 24e-48), [1e-12, 2e-12, 3e-12, 4e-12], 1e-9)
  return a && b",
    ));
}

#[test]
fn quadratic_never_merges_an_infinity_with_a_root() {
    // 5e-324 x^2 + x + 1: one root is -1, the other (-2e323) does not fit an f64 and is left out
    want(&program(
        "solveQuadratic",
        "  let rs = solveQuadratic(5e-324, 1.0, 1.0)
  return allFinite(rs) && closeRel(rs, [-1.0], 1e-12)",
    ));
}

#[test]
fn quartic_huge_plus_tiny_roots_all_found() {
    // roots -1000, -0.002, -0.0012, -0.001: Ferrari returned [-1000, 0.000597] (a non-root)
    want(&program(
        "solveQuartic",
        "  let co = [1.0, 1000.0042, 4.2000056, 0.0056000024, 2.4e-06]
  let rs = solveQuartic(co[0], co[1], co[2], co[3], co[4])
  if rs.count != 4 { return false }
  for r in rs {
    if rootOf(co, r, 1e-12) == false { return false }
  }
  return closeRel(rs, [-1000.0, -0.002, -0.0012, -0.001], 1e-6)",
    ));
}

#[test]
fn quartic_four_real_roots_with_a_huge_resolvent() {
    // the review's second case: 4 real roots, Ferrari returned [-141402.657, 0.2296], the second not a root
    want(&program(
        "solveQuartic",
        "  let co = [1.0, 141402.37785723267, -39500.443419888, 2170.5300933712301, -0.36060149995094015]
  let rs = solveQuartic(co[0], co[1], co[2], co[3], co[4])
  if rs.count != 4 { return false }
  for r in rs {
    if rootOf(co, r, 1e-12) == false { return false }
  }
  return true",
    ));
}

#[test]
fn cubic_near_double_pairs_at_1e_minus_4_and_1e_minus_6() {
    // (x - 0.5)(x - 0.5 - d)(x + 3): both roots of the pair listed, for d above the wall
    want(&program(
        "solveCubic",
        "  var ok = true
  for d in [1e-4, 1e-6] {
    let r1 = 0.5
    let r2 = 0.5 + d
    let r3 = -3.0
    let rs = solveCubic(1.0, -(r1 + r2 + r3), r1 * r2 + r1 * r3 + r2 * r3, -(r1 * r2 * r3))
    if closeRel(rs, [r3, r1, r2], 1e-7) == false { ok = false }
  }
  return ok",
    ));
}

#[test]
fn quartic_near_double_pairs_at_1e_minus_4_and_1e_minus_6() {
    want(&program(
        "solveQuartic",
        "  var ok = true
  for d in [1e-4, 1e-6] {
    // (x - 0.5)(x - 0.5 - d) * (x + 3)(x - 2)
    let s = 1.0 + d
    let pr = 0.5 * (0.5 + d)
    // (x^2 - s x + pr)(x^2 + x - 6)
    let rs = solveQuartic(1.0, 1.0 - s, -6.0 - s + pr, 6.0 * s + pr, -6.0 * pr)
    if closeRel(rs, [-3.0, 0.5, 0.5 + d, 2.0], 1e-7) == false { ok = false }
  }
  return ok",
    ));
}

#[test]
fn near_double_pair_below_the_wall_keeps_a_root_there() {
    // roots 1.8894147, 48.6087473 and 48.6087504 (6e-8 apart: below the 1e-7 wall, so the pair may
    // merge): the small root and one root at 48.60875 are always there
    want(&program(
        "solveCubic",
        "  let rs = solveCubic(1.0, -99.106908738212184, 2546.4944496974958, -4464.3285181529473)
  return allFinite(rs) && has(rs, 1.8894147, 1e-6) && has(rs, 48.60875, 1e-6)",
    ));
}

#[test]
fn overflow_gives_finite_roots_only() {
    want(&program(
        "solveQuadratic, solveCubic, solveQuartic",
        "  // x^2 + 1e200 x + 1: roots about -1e200 and -1e-200
  let a = closeRel(solveQuadratic(1.0, 1e200, 1.0), [-1e200, -1e-200], 1e-9)
  // x^2 + 1e155 x + 1e155: -1e155 and -1
  let b = closeRel(solveQuadratic(1.0, 1e155, 1e155), [-1e155, -1.0], 1e-9)
  // 1e-310 x^2 + x - 1: roots 1 and about -1e310 (not an f64): the first only
  let c = closeRel(solveQuadratic(1e-310, 1.0, -1.0), [1.0], 1e-9)
  // x^3 = 1e300
  let d = closeRel(solveCubic(1.0, 0.0, 0.0, -1e300), [1e100], 1e-9)
  // 1e300 (x^3 + x^2 + x - 1)
  let e = closeRel(solveCubic(1e300, 1e300, 1e300, -1e300), [0.5436890126920764], 1e-12)
  return a && b && c && d && e",
    ));
}

#[test]
fn quartic_overflow_keeps_the_finite_large_roots() {
    // x^4 - 1e200 x^2 + 1e10: the roots +-1e100 are kept; the +-1e-90 pair is 1e190 smaller than
    // the largest (past the quartic's promised 1e-60 span) and may be left out, never nan or inf
    want(&program(
        "solveQuartic",
        "  let rs = solveQuartic(1.0, 0.0, -1e200, 0.0, 1e10)
  // 1e-300 x^4 + x^3 - 1: -1e300 is kept (1 is past the span)
  let ts = solveQuartic(1e-300, 1.0, 0.0, 0.0, -1.0)
  return allFinite(rs) && has(rs, 1e100, 1e-9) && has(rs, -1e100, 1e-9) && allFinite(ts) && has(ts, -1e300, 1e-9)",
    ));
}

#[test]
fn scaled_polynomials_keep_their_roots() {
    // (x - 1)(x - 2)(x - 3)(x - 4) = x^4 - 10x^3 + 35x^2 - 50x + 24, times 10^k
    for k in [-100, -77, 0, 77, 100] {
        let src = program(
            "solveQuadratic, solveCubic, solveQuartic",
            &format!(
                "  let s = 1e{k}
  let q = closeRel(solveQuadratic(s, -3.0 * s, 2.0 * s), [1.0, 2.0], 1e-9)
  let c = closeRel(solveCubic(s, -6.0 * s, 11.0 * s, -6.0 * s), [1.0, 2.0, 3.0], 1e-9)
  let r = closeRel(solveQuartic(s, -10.0 * s, 35.0 * s, -50.0 * s, 24.0 * s), [1.0, 2.0, 3.0, 4.0], 1e-9)
  return q && c && r"
            ),
        );
        assert_eq!(common::show(&src), "true", "scale 1e{k}: {src}");
    }
}

#[test]
fn rescaled_roots_keep_their_roots() {
    // the same roots scaled instead of the coefficients: roots 1e-100 ... 4e-100 and 1e100 ... 4e100
    for k in [-100, 100] {
        let src = program(
            "solveCubic",
            &format!(
                "  let u = 1e{k}
  let rs = solveCubic(1.0, -6.0 * u, 11.0 * u * u, -6.0 * u * u * u)
  return closeRel(rs, [1.0 * u, 2.0 * u, 3.0 * u], 1e-9)"
            ),
        );
        assert_eq!(common::show(&src), "true", "root scale 1e{k}: {src}");
    }
}

#[test]
fn huge_root_ratio_never_returns_a_non_root() {
    // true roots -1e170, 1, 2: the small ones may be dropped (scaled constant underflows), but 3 is no root
    want(&program(
        "solveCubic, solveQuartic",
        "  let c = [1.0, 1e170, -3e170, 2e170]
  let rs = solveCubic(c[0], c[1], c[2], c[3])
  let q = [1.0, 1e170, -6e170, 1.1e171, -6e170]
  let ts = solveQuartic(q[0], q[1], q[2], q[3], q[4])
  return sound(c, rs) && has(rs, -1e170, 1e-9) && sound(q, ts) && has(ts, -1e170, 1e-9)",
    ));
}

#[test]
fn quadratic_extreme_coefficients_keep_the_truth() {
    want(&program(
        "solveQuadratic",
        "  // 1e300 x^2 + x + 1e-300: complex roots, so none (it returned [-1e-300, -0])
  let a = solveQuadratic(1e300, 1.0, 1e-300).count == 0
  // the roots are +-2.73e-199, normal doubles (it returned [0])
  let co = [-2.0892778635522588e+227, -3.4039161811925692e-279, 1.556555964267463e-170]
  let rs = solveQuadratic(co[0], co[1], co[2])
  let r = sqrt(1.556555964267463e-170) / sqrt(2.0892778635522588e+227)
  return a && sound(co, rs) && closeRel(rs, [-r, r], 1e-9)",
    ));
}

#[test]
fn cubic_with_a_tiny_leading_coefficient_keeps_its_finite_roots() {
    // roots -4.92e116, 4.92e116, 1.25e122: it returned only the first two, with backward error 2e-6
    want(&program(
        "solveCubic",
        "  let co = [-3.0289548540267014e-179, 3.796281588681439e-57, -1.3711947119852172e-158, -9.194969222520604e+176]
  let rs = solveCubic(co[0], co[1], co[2], co[3])
  return sound(co, rs) && rs.count == 3 && has(rs, 1.25e122, 1e-2)",
    ));
}
