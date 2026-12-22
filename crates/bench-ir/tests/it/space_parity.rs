//! Every function of the kit's `space` package, in both forms, through the IR interpreter beside the
//! tree walker: the two agree to the bit (the package's own tests in bench-eval hold the numbers).

use crate::run_common;
use bench_rt::Budget;
use run_common::*;

const PROGRAM: &str = "\
use space { identityMat3, diagonal, fromRows, apply, compose, transpose, determinant, inverse, noTurn, aboutAxis, composeTurns, reversed, renormalized, slerp, turn, turnBack, toMat3, advanceWorld, advanceLocal, rateWorld, rateLocal, addScaled, toWorld, toLocal, composePlacements, inversePlacement, lookAt, basisAlong, inBasis, Placement, identityMat3f, diagonalf, fromRowsf, applyf, composef, transposef, determinantf, inversef, noTurnf, aboutAxisf, composeTurnsf, reversedf, renormalizedf, slerpf, turnf, turnBackf, toMat3f, advanceWorldf, advanceLocalf, rateWorldf, rateLocalf, addScaledf, toWorldf, toLocalf, composePlacementsf, inversePlacementf, lookAtf, basisAlongf, inBasisf, Placementf }
fn runf64() -> [vec3] {
  var out: [vec3] = []
  let n = 60
  for i in 0 ..< n {
    let k = f64(i)
    let a = vec3(cos(k * 0.7), sin(k * 1.3), cos(k * 2.1))
    let b = vec3(sin(k * 0.4) * 3.0, k * 0.01, -cos(k))
    let up = if i % 3 == 0 { a } else { vec3(0.0, 0.0, 1.0) }
    let m = compose(fromRows(a, b, cross(a, b) + a), diagonal(b + a * 4.0))
    out.push(apply(transpose(m), a) * determinant(m))
    let inv = inverse(m)
    if inv != none { out.push(apply(inv, b)) }
    out.push(apply(identityMat3(), a))
    let q = composeTurns(aboutAxis(a, k), reversed(renormalized(noTurn())))
    let s = slerp(q, advanceWorld(q, b, 0.5), f64(i) / f64(n))
    let r = addScaled(advanceLocal(s, b, 0.25), rateWorld(q, b), 0.1)
    let w = renormalized(addScaled(r, rateLocal(q, b), pi / 30.0))
    out.push(turn(w, a) + turnBack(w, b) + apply(toMat3(w), a))
    let at = composePlacements(Placement(at: a, rotation: q), inversePlacement(Placement(at: b, rotation: w)))
    out.push(toWorld(at, a) + toLocal(at, b))
    let c = lookAt(a, b, up)
    let d = basisAlong(a)
    out.push(inBasis(c, b) + c.right + c.up * 3.0 + c.forward * 7.0)
    out.push(inBasis(d, b) + d.right + d.up * 3.0)
  }
  return out
}
fn runf32() -> [vec3f] {
  var out: [vec3f] = []
  let n = 60
  for i in 0 ..< n {
    let k = f32(i)
    let a = vec3f(cos(k * 0.7), sin(k * 1.3), cos(k * 2.1))
    let b = vec3f(sin(k * 0.4) * 3.0, k * 0.01, -cos(k))
    let up = if i % 3 == 0 { a } else { vec3f(0.0, 0.0, 1.0) }
    let m = composef(fromRowsf(a, b, cross(a, b) + a), diagonalf(b + a * 4.0))
    out.push(applyf(transposef(m), a) * determinantf(m))
    let inv = inversef(m)
    if inv != none { out.push(applyf(inv, b)) }
    out.push(applyf(identityMat3f(), a))
    let q = composeTurnsf(aboutAxisf(a, k), reversedf(renormalizedf(noTurnf())))
    let s = slerpf(q, advanceWorldf(q, b, 0.5), f32(i) / f32(n))
    let r = addScaledf(advanceLocalf(s, b, 0.25), rateWorldf(q, b), 0.1)
    let w = renormalizedf(addScaledf(r, rateLocalf(q, b), f32(pi) / 30.0))
    out.push(turnf(w, a) + turnBackf(w, b) + applyf(toMat3f(w), a))
    let at = composePlacementsf(Placementf(at: a, rotation: q), inversePlacementf(Placementf(at: b, rotation: w)))
    out.push(toWorldf(at, a) + toLocalf(at, b))
    let c = lookAtf(a, b, up)
    let d = basisAlongf(a)
    out.push(inBasisf(c, b) + c.right + c.up * 3.0 + c.forward * 7.0)
    out.push(inBasisf(d, b) + d.right + d.up * 3.0)
  }
  return out
}
fn main() -> ([vec3], [vec3f]) { return (runf64(), runf32()) }
";

#[test]
fn every_space_function_agrees_on_both_engines() {
    let (tree, ir) = both(PROGRAM, "main", Budget::default()).expect("lowers");
    assert!(account(&tree).starts_with("value "), "{}", account(&tree));
    assert!(agree(&tree, &ir), "tree {} vs ir {}", account(&tree), account(&ir));
}
