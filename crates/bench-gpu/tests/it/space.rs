//! The kit's `space` package in a `gpu` function: every f32 function lowers, and the lowering's
//! test interpreter gives the IR interpreter's bits at pixels that reach the edge cases.

use crate::common::*;
use crate::lir_interp::V;
use bench_check::check_source;
use bench_gpu::*;

const NAMES: &str = "Mat3f, Quatf, Placementf, Basisf, identityMat3f, diagonalf, fromRowsf, applyf, \
composef, transposef, determinantf, inversef, noTurnf, aboutAxisf, composeTurnsf, reversedf, \
renormalizedf, slerpf, turnf, turnBackf, toMat3f, advanceWorldf, advanceLocalf, rateWorldf, \
rateLocalf, addScaledf, toWorldf, toLocalf, composePlacementsf, inversePlacementf, lookAtf, \
basisAlongf, inBasisf";

/// A pixel function that calls every export, its inputs built from the pixel so nothing folds.
fn source() -> String {
    format!(
        "use space {{ {NAMES} }}
fn p(uv: vec2f) -> vec4f {{
  let v = vec3f(uv.x, uv.y, 0.0)
  let axis = vec3f(uv.x, 0.0, uv.y)
  let m = composef(identityMat3f(), fromRowsf(v + vec3f(1.0, 0.0, 0.0), diagonalf(v).col1,
    vec3f(0.0, 0.0, 1.0)))
  var out = applyf(transposef(m), axis) * determinantf(m)
  let i = inversef(m)
  if i != none {{ out = out + applyf(i, v) }}
  let q = composeTurnsf(aboutAxisf(axis, uv.x), reversedf(renormalizedf(noTurnf())))
  let s = slerpf(q, advanceWorldf(q, v, 0.5), uv.y)
  let r = addScaledf(advanceLocalf(s, v, 0.25), rateWorldf(q, v), 0.1)
  let w = renormalizedf(addScaledf(r, rateLocalf(q, v), 0.1))
  out = out + turnf(w, axis) + turnBackf(w, v) + applyf(toMat3f(w), v)
  let at = composePlacementsf(Placementf(at: v, rotation: q), inversePlacementf(Placementf(at: axis, rotation: w)))
  out = out + toWorldf(at, v) + toLocalf(at, axis)
  let eye = vec3f(uv.x, uv.y, 2.0)
  let b = lookAtf(eye, v, vec3f(0.0, 0.0, 1.0))
  let c = basisAlongf(v - vec3f(0.0, 0.0, uv.x))
  out = out + inBasisf(b, v) + inBasisf(c, axis) + b.up + c.right
  return vec4f(out.x, out.y, out.z, 1.0)
}}"
    )
}

/// `source` checked and lowered with the kit's built-in `space`.
fn built() -> (Built, Module, Entry) {
    let b = build(&source(), &["p"]);
    let e = b.entry("p", 0);
    let m = b.module(e);
    (b, m, e)
}

#[test]
fn every_f32_function_lowers_and_agrees_with_the_ir() {
    let (b, m, e) = built();
    let found = verify(&m);
    assert!(found.is_empty(), "{found:?}");
    let glsl = emit(&m).source;
    for name in NAMES.split(", ").filter(|n| n.starts_with(char::is_lowercase)) {
        assert!(glsl.contains(name), "no {name} in the GLSL");
    }
    // the pixels include the zero vector and zero axis, and directions along the fixed up
    let pixels: [[f32; 2]; 6] = [
        [0.0, 0.0],
        [0.3, 0.7],
        [1.0, 0.0],
        [0.0, -1.0],
        [-1.0, 0.5],
        [2.5, -0.0],
    ];
    for [x, y] in pixels {
        agree(&b, &m, e, &[], &[V::Vec(vec![x, y])], &format!("pixel {x}, {y}"));
    }
}

#[test]
fn a_captured_basis_placement_and_matrix_pass_the_gpu_slot_check() {
    let src = "bench 1
use space { Basisf, Mat3f, Placementf, noTurnf, identityMat3f, lookAtf, applyf, toLocalf }
fn take(f: gpu (vec2f) -> vec4f) -> int { return 0 }
fn go() -> int {
  let b = lookAtf(vec3f(0.0, 0.0, 3.0), vec3f(0.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0))
  let p = Placementf(at: vec3f(0.0, 0.0, 0.0), rotation: noTurnf())
  let m = identityMat3f()
  return take((uv) => {
    let c = applyf(m, toLocalf(p, b.forward + b.right * uv.x + b.up * uv.y))
    return vec4f(c.x, c.y, c.z, 1.0)
  })
}
";
    let c = check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let found = bench_ir::check_gpu_slots(&c);
    assert!(
        found.is_empty(),
        "{:?}",
        found.iter().map(|f| f.code).collect::<Vec<_>>()
    );
}
