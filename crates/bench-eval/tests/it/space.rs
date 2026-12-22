//! The kit's `space` package: bases, 3 by 3 matrices, unit quaternions and placements, in f64 and
//! f32. Each case is a Bench program that answers `true`; the f32 cases are the same text with the
//! f32 names and types put in (`in_f32`), at an f32 tolerance.

use crate::common;

const NAMES: [&str; 33] = [
    "Mat3",
    "Quat",
    "Placement",
    "Basis",
    "identityMat3",
    "diagonal",
    "fromRows",
    "apply",
    "compose",
    "transpose",
    "determinant",
    "inverse",
    "noTurn",
    "aboutAxis",
    "composeTurns",
    "reversed",
    "renormalized",
    "slerp",
    "turn",
    "turnBack",
    "toMat3",
    "advanceWorld",
    "advanceLocal",
    "rateWorld",
    "rateLocal",
    "addScaled",
    "toWorld",
    "toLocal",
    "composePlacements",
    "inversePlacement",
    "lookAt",
    "basisAlong",
    "inBasis",
];

const HELPERS: &str = "\
fn near(a: f64, b: f64) -> bool { return abs(a - b) <= TOL }
fn nearV(a: vec3, b: vec3) -> bool { return near(a.x, b.x) && near(a.y, b.y) && near(a.z, b.z) }
fn nearM(a: Mat3, b: Mat3) -> bool {
  return nearV(a.col0, b.col0) && nearV(a.col1, b.col1) && nearV(a.col2, b.col2)
}
fn nearQ(a: Quat, b: Quat) -> bool { return near(a.w, b.w) && nearV(a.xyz, b.xyz) }
/// Three unit vectors at right angles, right cross up pointing back from forward. A nan fails.
fn frame(b: Basis) -> bool {
  return near(length(b.right), 1.0) && near(length(b.up), 1.0) && near(length(b.forward), 1.0) &&
    near(dot(b.right, b.up), 0.0) && near(dot(b.right, b.forward), 0.0) &&
    near(dot(b.up, b.forward), 0.0) && nearV(cross(b.right, b.up), -b.forward)
}
/// A frame looking along the direction of `d`.
fn looks(b: Basis, d: vec3) -> bool { return frame(b) && nearV(b.forward, normalize(d)) }
";

/// The f64 program text rewritten for the f32 forms.
fn in_f32(src: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    for c in src.chars().chain(std::iter::once('\n')) {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        match word.as_str() {
            "f64" => out += "f32",
            "vec3" => out += "vec3f",
            "pi" => out += "f32(pi)",
            w if NAMES.contains(&w) => {
                out += w;
                out += "f";
            }
            w => out += w,
        }
        word.clear();
        out.push(c);
    }
    out
}

fn program(body: &str, tol: &str) -> String {
    let rest = format!("{}{body}", HELPERS.replace("TOL", tol));
    format!("use space {{ {} }}\n{rest}", NAMES.join(", "))
}

fn program32(body: &str, tol: &str) -> String {
    let rest = format!("{}{body}", HELPERS.replace("TOL", tol));
    let names: Vec<String> = NAMES.iter().map(|n| format!("{n}f")).collect();
    format!("use space {{ {} }}\n{}", names.join(", "), in_f32(&rest))
}

/// Runs the checks of `body`'s `main` in f64 and in f32.
fn both(body: &str) {
    both_within(body, "0.00001");
}

/// `both`, with the f32 run's tolerance.
fn both_within(body: &str, tol32: &str) {
    let src = program(body, "1e-12");
    assert_eq!(common::show(&src), "true", "f64: {src}");
    let src = program32(body, tol32);
    assert_eq!(common::show(&src), "true", "f32: {src}");
}

fn wide(body: &str) {
    let src = program(body, "1e-12");
    assert_eq!(common::show(&src), "true", "f64: {src}");
}

// Bases

/// The basis every 3D trial leg wrote is nan straight along its fixed up; `lookAt` is not.
#[test]
fn looking_straight_along_up_has_a_basis() {
    wide(
        "\
fn legRight(forward: vec3) -> vec3 { return normalize(cross(forward, vec3(0.0, 0.0, 1.0))) }
fn main() -> bool {
  let r = legRight(vec3(0.0, 0.0, -1.0))
  return r.x != r.x
}
",
    );
    both(
        "\
fn main() -> bool {
  let z = vec3(0.0, 0.0, 1.0)
  let down = lookAt(vec3(0.0, 0.0, 5.0), vec3(0.0, 0.0, 0.0), z)
  let above = lookAt(vec3(0.0, 0.0, -5.0), vec3(0.0, 0.0, 0.0), z)
  return looks(down, -z) && nearV(down.right, vec3(1.0, 0.0, 0.0)) && nearV(down.up, vec3(0.0, 1.0, 0.0)) &&
    looks(above, z)
}
",
    );
}

#[test]
fn every_axis_direction_with_every_axis_up_is_a_frame() {
    both(
        "\
fn main() -> bool {
  let axes = [vec3(1.0, 0.0, 0.0), vec3(-1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), vec3(0.0, -1.0, 0.0),
    vec3(0.0, 0.0, 1.0), vec3(0.0, 0.0, -1.0), vec3(1.0, 0.0, -0.0), vec3(-0.0, 1.0, -0.0)]
  let zero = vec3(0.0, 0.0, 0.0)
  for d in axes {
    if !looks(basisAlong(d), d) { return false }
    if !looks(lookAt(zero, d, zero), d) { return false }
    for u in axes {
      if !looks(lookAt(zero, d, u), d) { return false }
    }
  }
  return true
}
",
    );
}

#[test]
fn directions_over_the_sphere_and_near_parallel_up_are_frames() {
    both(
        "\
fn main() -> bool {
  let n = 2001
  let up = vec3(0.0, 0.0, 1.0)
  let zero = vec3(0.0, 0.0, 0.0)
  for i in 0 ..< n {
    let z = 1.0 - 2.0 * f64(i) / f64(n - 1)
    let r = sqrt(max(0.0, 1.0 - z * z))
    let d = vec3(r * cos(f64(i) * 2.4), r * sin(f64(i) * 2.4), z)
    if !looks(basisAlong(d), d) { return false }
    if !looks(lookAt(zero, d, up), d) { return false }
  }
  let offsets: [f64] = [0.0, 1e-30, 1e-17, 1e-12, 1e-9, 1e-7, 1e-6, 2e-6, 5e-6, 1e-5, 2e-5, 1e-4, 1e-2]
  for e in offsets {
    let d = vec3(e, e * 0.5, -1.0)
    let s = vec3(0.3, 0.4, 0.5)
    if !looks(lookAt(zero, d, up), d) { return false }
    if !looks(lookAt(zero, s, s + vec3(e, 0.0, 0.0)), s) { return false }
    if !looks(lookAt(zero, s, -s + vec3(0.0, e, 0.0)), s) { return false }
    if !looks(basisAlong(vec3(1.0, 1.0, e)), vec3(1.0, 1.0, e)) { return false }
    if !looks(basisAlong(vec3(1.0, 1.0, -e)), vec3(1.0, 1.0, -e)) { return false }
  }
  return true
}
",
    );
}

#[test]
fn up_points_toward_the_top_of_the_picture() {
    both(
        "\
fn main() -> bool {
  let b = lookAt(vec3(3.0, 4.0, 2.0), vec3(0.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0))
  let y = lookAt(vec3(0.0, 0.0, 5.0), vec3(0.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0))
  return b.up.z > 0.0 && near(b.right.z, 0.0) && nearV(y.right, vec3(1.0, 0.0, 0.0)) &&
    nearV(y.up, vec3(0.0, 1.0, 0.0))
}
",
    );
}

#[test]
fn a_zero_direction_counts_as_minus_z() {
    both(
        "\
fn main() -> bool {
  let zero = vec3(0.0, 0.0, 0.0)
  let eye = vec3(1.0, 2.0, 3.0)
  let a = basisAlong(zero)
  let b = lookAt(eye, eye, vec3(0.0, 1.0, 0.0))
  let c = lookAt(eye, eye, vec3(1.0, 0.0, 0.0))
  let d = lookAt(eye, eye, zero)
  return nearV(a.right, vec3(1.0, 0.0, 0.0)) && nearV(a.up, vec3(0.0, 1.0, 0.0)) &&
    nearV(a.forward, vec3(0.0, 0.0, -1.0)) &&
    nearV(b.right, a.right) && nearV(b.forward, a.forward) &&
    nearV(c.up, vec3(1.0, 0.0, 0.0)) && nearV(c.forward, a.forward) &&
    nearV(d.right, a.right) && frame(c)
}
",
    );
}

#[test]
fn tiny_and_huge_directions_are_frames() {
    wide(
        "\
fn main() -> bool {
  let zero = vec3(0.0, 0.0, 0.0)
  let sizes: [f64] = [1e-320, 1e-200, 1e200, 1e307]
  for s in sizes {
    let d = vec3(s, s, 0.0)
    if !looks(basisAlong(d), vec3(1.0, 1.0, 0.0)) { return false }
    if !looks(lookAt(zero, d, vec3(0.0, 0.0, s)), vec3(1.0, 1.0, 0.0)) { return false }
  }
  return true
}
",
    );
    let src = program32(
        "\
fn main() -> bool {
  let zero = vec3(0.0, 0.0, 0.0)
  let sizes: [f64] = [1e-44, 1e-30, 1e30]
  for s in sizes {
    let d = vec3(s, s, 0.0)
    if !looks(basisAlong(d), vec3(1.0, 1.0, 0.0)) { return false }
    if !looks(lookAt(zero, d, vec3(0.0, 0.0, s)), vec3(1.0, 1.0, 0.0)) { return false }
  }
  return true
}
",
        "0.00001",
    );
    assert_eq!(common::show(&src), "true", "{src}");
}

#[test]
fn in_basis_gives_right_up_and_forward_parts() {
    both(
        "\
fn main() -> bool {
  let b = lookAt(vec3(0.0, -5.0, 0.0), vec3(0.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0))
  return nearV(inBasis(b, vec3(1.0, 2.0, 3.0)), vec3(1.0, 3.0, 2.0))
}
",
    );
}

// Matrices

const MATS: &str = "\
fn m1() -> Mat3 { return fromRows(vec3(2.0, 1.0, 0.0), vec3(0.0, 1.0, -1.0), vec3(1.0, 0.0, 3.0)) }
fn m2() -> Mat3 { return fromRows(vec3(1.0, 2.0, 3.0), vec3(0.0, 1.0, 4.0), vec3(5.0, 6.0, 0.0)) }
";

#[test]
fn rows_columns_and_products() {
    both(&format!(
        "{MATS}\
fn main() -> bool {{
  let v = vec3(1.0, -2.0, 3.0)
  let a = m1()
  let b = m2()
  return nearV(a.col0, vec3(2.0, 0.0, 1.0)) &&
    nearV(apply(a, v), vec3(0.0, -5.0, 10.0)) &&
    nearV(apply(compose(a, b), v), apply(a, apply(b, v))) &&
    nearV(apply(compose(b, a), v), apply(b, apply(a, v))) &&
    nearV(transpose(a).col0, vec3(2.0, 1.0, 0.0)) &&
    nearM(compose(identityMat3(), a), a) &&
    nearV(apply(diagonal(vec3(2.0, 3.0, 4.0)), v), vec3(2.0, -6.0, 12.0)) &&
    near(determinant(a), 5.0) && near(determinant(b), 1.0)
}}
"
    ));
}

#[test]
fn inverse_of_an_invertible_matrix() {
    both(&format!(
        "{MATS}\
fn check(m: Mat3) -> bool {{
  let i = inverse(m)
  if i == none {{ return false }}
  return nearM(compose(m, i), identityMat3()) && nearM(compose(i, m), identityMat3())
}}
fn main() -> bool {{
  let i = inverse(m2())
  if i == none {{ return false }}
  return nearM(i, fromRows(vec3(-24.0, 18.0, 5.0), vec3(20.0, -15.0, -4.0), vec3(-5.0, 4.0, 1.0))) &&
    check(m1()) && check(diagonal(vec3(1e-13, 1e-13, 1e-13))) && check(diagonal(vec3(1e13, 1.0, 1e-13)))
}}
"
    ));
}

#[test]
fn a_singular_matrix_has_no_inverse() {
    both(
        "\
fn main() -> bool {
  let whole = fromRows(vec3(1.0, 2.0, 3.0), vec3(4.0, 5.0, 6.0), vec3(7.0, 8.0, 9.0))
  let rounded = fromRows(vec3(0.1, 0.2, 0.3), vec3(0.4, 0.5, 0.6), vec3(0.7, 0.8, 0.9))
  let flat = diagonal(vec3(1.0, 1.0, 0.0))
  let twice = fromRows(vec3(1.0, 3.0, 7.0), vec3(1.0, 3.0, 7.0), vec3(0.3, 0.1, 0.9))
  let thirds = fromRows(vec3(1.0, 1.0, 2.0) / 3.0, vec3(1.0, 2.0, 3.0) / 7.0, vec3(2.0, 3.0, 5.0) / 11.0)
  return inverse(whole) == none && inverse(rounded) == none && inverse(flat) == none &&
    inverse(twice) == none && inverse(thirds) == none &&
    inverse(diagonal(vec3(0.0, 0.0, 0.0))) == none && inverse(transpose(rounded)) == none
}
",
    );
}

/// Entries near the ends of the float give none or a finite answer, never inf or nan.
#[test]
fn an_inverse_is_finite() {
    wide(
        "\
fn main() -> bool {
  let i = inverse(diagonal(vec3(1e-320, 1.0, 1.0)))
  let j = inverse(diagonal(vec3(1e200, 1e200, 1e200)))
  if j == none { return false }
  return i == none && j.col0.x == 1.0 / 1e200
}
",
    );
    let src = program32(
        "fn main() -> bool { return inverse(diagonal(vec3(1e-44, 1.0, 1.0))) == none }\n",
        "0.00001",
    );
    assert_eq!(common::show(&src), "true", "{src}");
}

// Quaternions

#[test]
fn turns_follow_the_right_hand_and_the_outer_one_is_first() {
    both(
        "\
fn main() -> bool {
  let x = vec3(1.0, 0.0, 0.0)
  let y = vec3(0.0, 1.0, 0.0)
  let z = vec3(0.0, 0.0, 1.0)
  let a = aboutAxis(z * 4.0, pi / 2.0)
  let b = aboutAxis(x, pi / 2.0)
  return nearV(turn(a, x), y) && nearV(turn(b, y), z) &&
    nearV(turn(composeTurns(a, b), y), turn(a, turn(b, y))) && nearV(turn(composeTurns(a, b), y), z) &&
    nearV(turn(composeTurns(b, a), x), z) && nearV(turnBack(a, y), x) &&
    nearV(turn(reversed(a), y), x) && nearQ(composeTurns(a, reversed(a)), noTurn()) &&
    nearV(turn(noTurn(), vec3(1.0, 2.0, 3.0)), vec3(1.0, 2.0, 3.0))
}
",
    );
}

#[test]
fn a_matrix_and_its_quaternion_agree() {
    both(
        "\
fn main() -> bool {
  let q = aboutAxis(vec3(1.0, -2.0, 0.5), 1.1)
  let p = aboutAxis(vec3(0.0, 1.0, 3.0), -2.3)
  let v = vec3(0.3, 0.7, -0.9)
  return nearV(apply(toMat3(q), v), turn(q, v)) &&
    nearM(toMat3(composeTurns(q, p)), compose(toMat3(q), toMat3(p))) &&
    nearM(toMat3(reversed(q)), transpose(toMat3(q))) && near(determinant(toMat3(q)), 1.0)
}
",
    );
}

#[test]
fn zero_axes_angles_and_quaternions() {
    both(
        "\
fn main() -> bool {
  let zero = vec3(0.0, 0.0, 0.0)
  let x = vec3(1.0, 0.0, 0.0)
  let q = renormalized(Quat(w: 0.0, xyz: zero))
  let h = aboutAxis(x, pi)
  return nearQ(aboutAxis(zero, 1.0), noTurn()) && nearQ(aboutAxis(x, 0.0), noTurn()) &&
    near(h.xyz.x, 1.0) && near(h.w, 0.0) && nearQ(q, noTurn()) &&
    nearQ(renormalized(Quat(w: 3.0, xyz: zero)), noTurn()) &&
    nearQ(renormalized(Quat(w: -2.0, xyz: zero)), Quat(w: -1.0, xyz: zero)) &&
    nearQ(advanceWorld(h, zero, 1.0), h) && nearQ(advanceLocal(h, x, 0.0), h)
}
",
    );
    wide(
        "\
fn main() -> bool {
  let x = vec3(1.0, 0.0, 0.0)
  let zero = vec3(0.0, 0.0, 0.0)
  return nearQ(aboutAxis(x * 1e-300, 1.0), aboutAxis(x, 1.0)) &&
    nearQ(aboutAxis(x * 1e300, 1.0), aboutAxis(x, 1.0)) &&
    nearQ(renormalized(Quat(w: 1e-300, xyz: zero)), noTurn()) &&
    nearQ(renormalized(Quat(w: 1e300, xyz: zero)), noTurn())
}
",
    );
}

#[test]
fn slerp_goes_the_short_way_at_a_constant_rate() {
    both(
        "\
fn main() -> bool {
  let z = vec3(0.0, 0.0, 1.0)
  let a = aboutAxis(z, 0.2)
  let b = aboutAxis(z, 1.4)
  let far = Quat(w: -b.w, xyz: -b.xyz)
  return nearQ(slerp(a, b, 0.0), a) && nearQ(slerp(a, b, 1.0), b) &&
    nearQ(slerp(a, b, 0.25), aboutAxis(z, 0.5)) && nearQ(slerp(a, far, 0.25), aboutAxis(z, 0.5)) &&
    nearQ(slerp(a, b, 1.5), aboutAxis(z, 2.0))
}
",
    );
}

#[test]
fn slerp_between_equal_nearly_equal_and_negated_turns() {
    both(
        "\
fn unit(q: Quat) -> bool { return near(q.w * q.w + dot(q.xyz, q.xyz), 1.0) }
fn main() -> bool {
  let z = vec3(0.0, 0.0, 1.0)
  let x = vec3(1.0, 0.0, 0.0)
  let a = aboutAxis(vec3(1.0, 2.0, 3.0), 0.7)
  let minus = Quat(w: -a.w, xyz: -a.xyz)
  let zero = Quat(w: 0.0, xyz: vec3(0.0, 0.0, 0.0))
  if !nearQ(slerp(a, a, 0.3), a) || !nearQ(slerp(a, minus, 0.3), a) { return false }
  if !nearQ(slerp(noTurn(), noTurn(), 0.5), noTurn()) { return false }
  let gaps: [f64] = [1e-300, 1e-17, 1e-12, 1e-9, 1e-7, 2e-6, 1e-4, 1e-2]
  for g in gaps {
    let near1 = aboutAxis(z, g)
    if !unit(slerp(noTurn(), near1, 0.5)) || !nearQ(slerp(noTurn(), near1, 1.0), near1) { return false }
  }
  // Opposite turns, a quarter turn each way: half a turn apart, both ways as short.
  let l = aboutAxis(x, pi / 2.0)
  let r = aboutAxis(x, -pi / 2.0)
  return unit(slerp(l, r, 0.5)) && nearQ(slerp(l, r, 0.5), noTurn()) &&
    nearQ(slerp(zero, a, 1.0), a) && unit(slerp(zero, zero, 0.5)) &&
    unit(slerp(noTurn(), aboutAxis(x, pi), 0.5))
}
",
    );
}

#[test]
fn advancing_in_the_world_and_in_the_body() {
    both(
        "\
fn main() -> bool {
  let x = vec3(1.0, 0.0, 0.0)
  let y = vec3(0.0, 1.0, 0.0)
  let z = vec3(0.0, 0.0, 1.0)
  let q = aboutAxis(z, pi / 2.0)
  let w = advanceWorld(q, x * 2.0, pi / 4.0)
  let l = advanceLocal(q, x * 2.0, pi / 4.0)
  return nearQ(w, composeTurns(aboutAxis(x, pi / 2.0), q)) &&
    nearQ(l, composeTurns(q, aboutAxis(x, pi / 2.0))) &&
    nearV(turn(w, x), z) && nearV(turn(l, y), z)
}
",
    );
}

#[test]
fn the_rate_is_the_derivative_and_add_scaled_is_the_plain_sum() {
    wide(
        "\
fn close(a: Quat, b: Quat) -> bool {
  return abs(a.w - b.w) < 1e-9 && length(a.xyz - b.xyz) < 1e-9
}
fn main() -> bool {
  let q = aboutAxis(vec3(1.0, -2.0, 0.5), 1.1)
  let w = vec3(0.4, 0.2, -0.7)
  let h = 1e-5
  let dw = rateWorld(q, w)
  let dl = rateLocal(q, w)
  let fw = advanceWorld(q, w, h)
  let bw = advanceWorld(q, w, -h)
  let fl = advanceLocal(q, w, h)
  let bl = advanceLocal(q, w, -h)
  let numw = Quat(w: (fw.w - bw.w) / (2.0 * h), xyz: (fw.xyz - bw.xyz) / (2.0 * h))
  let numl = Quat(w: (fl.w - bl.w) / (2.0 * h), xyz: (fl.xyz - bl.xyz) / (2.0 * h))
  let s = addScaled(q, dw, 3.0)
  return close(dw, numw) && close(dl, numl) && s.w == q.w + dw.w * 3.0 && s.xyz.x == q.xyz.x + dw.xyz.x * 3.0 &&
    s.xyz.y == q.xyz.y + dw.xyz.y * 3.0 && s.xyz.z == q.xyz.z + dw.xyz.z * 3.0 &&
    s.w * s.w + dot(s.xyz, s.xyz) > 1.5
}
",
    );
}

/// A plain sum keeps RK4 at fourth order: halving the step divides the error by about 16.
#[test]
fn an_rk4_built_on_add_scaled_is_fourth_order() {
    wide(
        "\
fn step(q: Quat, w: vec3, h: f64) -> Quat {
  let k1 = rateWorld(q, w)
  let k2 = rateWorld(addScaled(q, k1, h / 2.0), w)
  let k3 = rateWorld(addScaled(q, k2, h / 2.0), w)
  let k4 = rateWorld(addScaled(q, k3, h), w)
  let sum = addScaled(addScaled(addScaled(k1, k2, 2.0), k3, 2.0), k4, 1.0)
  return renormalized(addScaled(q, sum, h / 6.0))
}
fn error(n: int) -> f64 {
  let w = vec3(1.0, 2.0, -0.5)
  var q = noTurn()
  for i in 0 ..< n { q = step(q, w, 2.0 / f64(n)) }
  let exact = aboutAxis(w, length(w) * 2.0)
  return abs(q.w - exact.w) + length(q.xyz - exact.xyz)
}
fn main() -> bool {
  let ratio = error(50) / error(100)
  return ratio > 14.0 && ratio < 18.0
}
",
    );
}

// Placements

#[test]
fn placements_and_their_inverses() {
    both(
        "\
fn main() -> bool {
  let z = vec3(0.0, 0.0, 1.0)
  let a = Placement(at: vec3(1.0, 2.0, 3.0), rotation: aboutAxis(z, pi / 2.0))
  let b = Placement(at: vec3(4.0, 0.0, 0.0), rotation: aboutAxis(vec3(1.0, 1.0, 0.0), 0.8))
  let v = vec3(0.5, -0.25, 2.0)
  let both = composePlacements(a, b)
  let undo = inversePlacement(a)
  return nearV(toWorld(a, vec3(1.0, 0.0, 0.0)), vec3(1.0, 3.0, 3.0)) &&
    nearV(toLocal(a, toWorld(a, v)), v) &&
    nearV(toWorld(both, v), toWorld(a, toWorld(b, v))) &&
    nearV(toWorld(undo, v), toLocal(a, v)) &&
    nearV(toWorld(composePlacements(undo, a), v), v)
}
",
    );
}

// Without the renormalizing, this chain ends 0.0016 off. It is short because every corpus suite runs it too, each on
// a smaller budget than `wb`'s.
#[test]
fn a_long_chain_of_placements_does_not_stretch() {
    assert_eq!(
        common::show(
            "use space { Placementf, aboutAxisf, composePlacementsf, turnf }
fn main() -> bool {
  let step = Placementf(at: vec3f(0.0, 0.0, 0.0), rotation: aboutAxisf(vec3f(0.3, -1.1, 0.7), 2.1))
  var p = step
  for _ in 0 ..< 5000 { p = composePlacementsf(step, p) }
  return abs(length(turnf(p.rotation, vec3f(1.0, 0.0, 0.0))) - 1.0) < 1e-4
}
"
        ),
        "true"
    );
}
