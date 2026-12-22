//! The kit's `march` and `chance` f32 forms from a `gpu` function: the steps and the samplers
//! lower to GLSL with the same names specialized for the state, and the pixel function that calls
//! them carries no refusals.

use crate::common::*;
use bench_gpu::*;

const MARCH: &str = "use march { rk4Stepf, eulerStepf, verletStepf }

fn spin(p: vec2f) -> vec2f {
  return vec2f(-p.y, p.x)
}

fn addScaled(p: vec2f, d: vec2f, h: f32) -> vec2f {
  return p + d * h
}

fn turn(p: vec2f, h: f32) -> vec2f {
  return p + vec2f(-p.y, p.x) * h
}

fn still(p: vec2f, h: f32) -> vec2f {
  return p
}

fn p(uv: vec2f) -> vec4f {
  let a = rk4Stepf(uv, 0.1, spin, addScaled)
  let b = eulerStepf(uv, 0.1, turn, still)
  let c = verletStepf(uv, 0.1, turn, still)
  return vec4f(a.x + b.y + c.x, uv.y, 0.0, 1.0)
}";

#[test]
fn the_march_f32_steps_lower_to_glsl() {
    let b = build(MARCH, &["p"]);
    let e = b.entry("p", 0);
    let (_m, glsl) = compile(&b.prog, e).expect("lowers");
    assert!(
        glsl.source.contains("rk4Stepf"),
        "no rk4Stepf in the GLSL:
{}",
        glsl.source
    );
    assert!(
        glsl.source.contains("eulerStepf"),
        "no eulerStepf in the GLSL:
{}",
        glsl.source
    );
    assert!(
        glsl.source.contains("verletStepf"),
        "no verletStepf in the GLSL:
{}",
        glsl.source
    );
}

const CHANCE: &str = "use chance { normalPairf, onSpheref, cosineDirectionf, hashUniformf, intBelowf }

fn p(uv: vec2f) -> vec4f {
  let n = normalPairf(uv.x, uv.y)
  let s = onSpheref(uv.x, uv.y * 0.5)
  let d = cosineDirectionf(vec3f(0.0, 0.0, -1.0), uv.x, uv.y)
  let h = hashUniformf(7, 1)
  let i = intBelowf(uv.y, 6)
  return vec4f(n.x + s.z + d.x + h + f32(i) * 0.01, uv.y, 0.0, 1.0)
}";

#[test]
fn the_chance_f32_forms_lower_to_glsl() {
    let b = build(CHANCE, &["p"]);
    let e = b.entry("p", 0);
    let (_m, glsl) = compile(&b.prog, e).expect("lowers");
    for name in [
        "normalPairf",
        "onSpheref",
        "cosineDirectionf",
        "hashUniformf",
        "intBelowf",
    ] {
        assert!(
            glsl.source.contains(name),
            "no {name} in the GLSL:
{}",
            glsl.source
        );
    }
}
