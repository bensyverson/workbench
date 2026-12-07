//! rev60f: what the slot check (bench-ir `needs_of`) admits, lowering must take: `[gpu.f64]` lets
//! `f32(<k>)` of an `f64` known at build time through, a top-level `let` among them.

use crate::common::*;
use crate::lir_interp::V;
use bench_gpu::*;

fn p_build(extra: &str, body: &str) -> Built {
    build(&format!("{extra}\nfn p(uv: vec2f) -> vec4f {{\n{body}\n}}\n"), &["p"])
}

#[test]
fn f32_of_a_top_level_f64_let_lowers_and_agrees() {
    let b = p_build("let kk: f64 = 0.25 * 3.0", "return vec4f(f32(kk), uv.x, 0.0, 1.0)");
    let e = b.entry("p", 0);
    let m = b.module(e);
    agree(&b, &m, e, &[], &[V::Vec(vec![0.5, 0.25])], "f32(kk)");
    // An `f64` that is computed on the way is still refused.
    let b = p_build("let kk: f64 = 0.25", "return vec4f(f32(kk * 2.0), 0.0, 0.0, 1.0)");
    let r = b.refusals(b.entry("p", 0));
    assert!(r.iter().any(|n| n.code == Code::R001), "{r:?}");
}
