//! The kit's `chance` package: the input extremes (a uniform of exactly 0 and the largest value
//! below 1, in f64 and in f32 separately), unit-length cosine directions for every unit normal
//! including straight down, the hash across and within streams, `intBelow` at its edges, and a
//! dice statistics example that is not graphics. (The moment and chi-square oracle belongs to an
//! independent reviewer; these are the author's own cases.)

use crate::common;

fn want(src: &str) {
    assert_eq!(common::show(src), "true", "chance: {src}");
}

const EXTREMES: &str = "use chance { normalPair, inDisk, onSphere, hashUniform, intBelow }

let nearOne: f64 = 0.9999999999999999

fn finite(x: f64) -> bool {
  return x - x == 0.0
}

fn main() -> bool {
  // a uniform of exactly 0: the normal's logarithm sees 1, not 0
  let z0 = normalPair(0.0, 0.0)
  let d0 = inDisk(0.0, 0.0)
  let s0 = onSphere(0.0, 0.0)
  // the largest value below 1 in f64: the radius stays finite
  let z1 = normalPair(nearOne, nearOne)
  let s1 = onSphere(nearOne, 0.5)
  let ok0 = finite(z0.x) && finite(z0.y) && d0.x == 0.0 && d0.y == 0.0 &&
    finite(s0.x) && finite(s0.y) && finite(s0.z)
  let ok1 = finite(z1.x) && finite(z1.y) && finite(s1.x) && finite(s1.y) && finite(s1.z)
  // and the samples themselves behave at the edges
  let unit0 = abs(sqrt(s0.x * s0.x + s0.y * s0.y + s0.z * s0.z) - 1.0) < 1e-12
  let h = hashUniform(0, 0)
  let h2 = hashUniform(123456789, 7)
  let ib = intBelow(nearOne, 6)
  return ok0 && ok1 && unit0 && finite(h) && h >= 0.0 && h < 1.0 &&
    finite(h2) && h2 >= 0.0 && h2 < 1.0 && ib >= 0 && ib < 6
}
";

#[test]
fn uniforms_at_zero_and_just_under_one_give_finite_results() {
    want(EXTREMES);
}

const DIRS: &str = "use chance { cosineDirection, cosineDirectionf }

let nearOne: f64 = 0.9999999999999999

// The direction has unit length and its cosine with the normal is sqrt(1 - u1), so it is in
// the normal's hemisphere. A nan fails both comparisons.
fn good(n: vec3, u1: f64, u2: f64) -> bool {
  let v = cosineDirection(n, u1, u2)
  return abs(length(v) - 1.0) < 1e-12 && abs(dot(v, n) - sqrt(1.0 - u1)) < 1e-7
}

fn goodf(n: vec3f, u1: f32, u2: f32) -> bool {
  let v = cosineDirectionf(n, u1, u2)
  return abs(length(v) - f32(1.0)) < f32(1e-5) && abs(dot(v, n) - sqrt(f32(1.0) - u1)) < f32(1e-3)
}

fn main() -> bool {
  // straight down and up, a z of -0.0 and 0.0, a z near 0 of both signs, and near (0, 0, -1)
  let normals = [
    vec3(0.0, 0.0, -1.0), vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0 * -1.0), vec3(1.0, 0.0, 0.0),
    vec3(0.0, 1.0, 1e-18), vec3(0.0, 1.0, -1e-18), vec3(-0.6, 0.8, -1e-300),
    vec3(1e-9, 0.0, -1.0), vec3(0.0, -1e-9, -1.0), normalize(vec3(1e-4, -1e-4, -1.0)),
    normalize(vec3(1.0, 1.0, -1.0)), normalize(vec3(-2.0, 3.0, 5.0)),
  ]
  for n in normals {
    for u1 in [0.0, 0.3, 0.5, nearOne] {
      for u2 in [0.0, 0.25, 0.7, nearOne] {
        if good(n, u1, u2) == false || goodf(vec3f(n), f32(u1 * 0.9999999), f32(u2)) == false {
          return false
        }
      }
    }
  }
  return true
}
";

#[test]
fn cosine_direction_is_finite_and_unit_for_every_unit_normal() {
    want(DIRS);
}

const HASH: &str = "use chance { hashUniform }

// The draft's fault was stream 1 being stream 0 shifted by a fixed key offset: with its
// multipliers, 213608135. Two streams must agree neither at one key nor at that offset, and each
// must look uniform on its own.
fn main() -> bool {
  var sameAtKey = 0
  var shifted = 0
  for k in 0 ..< 1000 {
    if hashUniform(k, 0) == hashUniform(k, 1) {
      sameAtKey += 1
    }
    if hashUniform(k, 1) == hashUniform(k -% 213608135, 0) {
      shifted += 1
    }
  }
  if sameAtKey > 2 || shifted > 2 {
    return false
  }
  // each stream individually looks uniform over 1000 keys
  var ok = true
  for s in 0 ..< 4 {
    var sum = 0.0
    for k in 0 ..< 1000 {
      let h = hashUniform(k, s)
      if h < 0.0 || h >= 1.0 {
        ok = false
      }
      sum += h
    }
    let mean = sum / 1000.0
    if abs(mean - 0.5) > 0.05 {
      ok = false
    }
  }
  // determinism: the same pair always gives the same value
  return ok && hashUniform(42, 3) == hashUniform(42, 3)
}
";

#[test]
fn hash_streams_are_independent_across_and_within() {
    want(HASH);
}

#[test]
fn hash_of_key_zero_and_stream_zero_is_not_zero() {
    want(
        "use chance { hashUniform, hashUniformf }
fn main() -> bool {
  return hashUniform(0) != 0.0 && hashUniformf(0) != f32(0.0)
}
",
    );
}

const INTBELOW: &str = "use chance { intBelow }

let nearOne: f64 = 0.9999999999999999

fn main() -> bool {
  // a uniform of 0 gives 0; the largest below 1 never rounds up to count
  if intBelow(0.0, 6) != 0 { return false }
  if intBelow(nearOne, 6) != 5 { return false }
  if intBelow(nearOne, 1) != 0 { return false }
  // every count in range for a spread of uniforms
  for count in 1 ..< 7 {
    for u in [0.0, 0.1, 0.5, 0.9, nearOne] {
      let n = intBelow(u, count)
      if n < 0 || n >= count {
        return false
      }
    }
  }
  return true
}
";

#[test]
fn int_below_holds_the_range_at_every_edge() {
    want(INTBELOW);
}

/// No int is in `0 ..< count` then, so there is no answer to give: it stops, as taking an item
/// from an empty list does.
#[test]
fn int_below_stops_on_a_count_of_zero_or_less() {
    for count in ["0", "-1", "-2147483647"] {
        let src = format!("use chance {{ intBelow }}\nfn main() -> int {{\n  return intBelow(0.5, {count})\n}}\n");
        assert_eq!(common::show(&src), "trap:index", "count {count}");
    }
}

// An f32 does not hold every int past 16777216, and `f32(count)` can round up past `count`.
// The f32 form cannot stop a shader, so for a count of 0 or less it gives 0.
const INTBELOWF: &str = "use chance { intBelowf }

fn main() -> bool {
  for count in [1, 2, 6, 16777216, 16777217, 16777219, 33554435, 100000001, 2147483583, 2147483647] {
    for u in [f32(0.0), f32(0.5), f32(0.9999999), f32(0.99999994), f32(1.0)] {
      let n = intBelowf(u, count)
      if n < 0 || n >= count {
        return false
      }
    }
  }
  return intBelowf(f32(0.5), 0) == 0 && intBelowf(f32(0.5), -3) == 0 &&
    intBelowf(f32(0.99999994), 6) == 5
}
";

#[test]
fn int_below_f32_stays_in_range_for_large_counts() {
    want(INTBELOWF);
}

// With the key 332322589, stream 0, the mixer's low 30 bits are all ones: the largest value the
// hash can reach, which an f32 cannot hold if 30 bits are kept.
#[test]
fn the_f32_hash_stays_below_one_at_its_largest() {
    want(
        "use chance { hashUniform, hashUniformf }
fn main() -> bool {
  let h = hashUniformf(332322589)
  return h < f32(1.0) && h == f32(0.99999994) && hashUniform(332322589) == 1073741823.0 / 1073741824.0
}
",
    );
}

const DICE: &str = "use chance { hashUniform, intBelow }

// A statistics example that is not graphics: 6000 rolls of a fair die from the hash, every face
// near its fair share of 1000 (a chi-square would do; the author's own case only bounds it).
fn main() -> bool {
  var counts: [int] = [0, 0, 0, 0, 0, 0]
  var sum = 0
  for i in 0 ..< 6000 {
    let face = intBelow(hashUniform(i, 0), 6)
    counts[face] += 1
    sum += face + 1
  }
  var ok = true
  for c in counts {
    if c < 800 || c > 1200 {
      ok = false
    }
  }
  let mean = f64(sum) / 6000.0
  return ok && abs(mean - 3.5) < 0.2
}
";

#[test]
fn a_dice_example_rolls_even_faces_from_the_hash() {
    want(DICE);
}

const F32: &str = "use chance { normalPairf, onSpheref, cosineDirectionf, hashUniformf, intBelowf }

// The f32 forms: the largest uniform below 1 is NOT the f64 one (it rounds to 1.0 here), so the
// f32 nearOne is 0.99999994, and every sampler must stay finite at 0 and at it.
let nearOneF: f32 = 0.99999994

fn fin(x: f32) -> bool {
  return x - x == 0.0
}

fn main() -> bool {
  let a = normalPairf(0.0, 0.0)
  let b = normalPairf(nearOneF, nearOneF)
  let s = onSpheref(nearOneF, 0.5)
  let d = cosineDirectionf(vec3f(0.0, 0.0, -1.0), nearOneF, 0.0)
  let l = sqrt(d.x * d.x + d.y * d.y + d.z * d.z)
  let h = hashUniformf(9, 1)
  let i = intBelowf(nearOneF, 6)
  return fin(a.x) && fin(a.y) && fin(b.x) && fin(b.y) &&
    fin(s.x) && fin(s.y) && fin(s.z) &&
    fin(d.x) && fin(d.y) && fin(d.z) && abs(l - 1.0) < 1e-5 &&
    fin(h) && h >= 0.0 && h < 1.0 && i >= 0 && i < 6
}
";

#[test]
fn the_f32_forms_hold_at_their_own_extremes() {
    want(F32);
}

// A GPU's `log(1.0)` may be a hair above 0 (GLSL ES allows an absolute error of 2^-21 there), so
// the f32 `1.0 - u1` can act as if it were above 1. A `u1` a hair below 0 does the same here.
#[test]
fn the_f32_normal_pair_survives_a_log_a_hair_above_zero() {
    want(
        "use chance { normalPairf }
fn main() -> bool {
  let p = normalPairf(-1e-7, 0.3)
  return p.x == p.x && p.y == p.y
}
",
    );
}
