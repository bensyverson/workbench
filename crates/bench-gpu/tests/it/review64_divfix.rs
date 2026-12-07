//! Review 64 probe: R007's division refusal must name only a way out that lowers.

use bench_check::check_source;
use bench_gpu::*;
use bench_ir::lower as lower_ir;

/// The refusal messages of `d(4, 2)` reached from a pixel function; empty when it lowers.
fn refusals(helpers: &str) -> Vec<String> {
    let text =
        format!("bench 1\n{helpers}\nfn p(uv: vec2f) -> vec4f {{\n  return vec4f(f32(d(4, 2)), 0.0, 0.0, 1.0)\n}}\n");
    let c = check_source(&text);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let prog = lower_ir(&c, &["p"]).expect("lowers");
    let b = crate::common::Built { text, prog };
    match lower(&b.prog, b.entry("p", 0)) {
        Ok(_) => Vec::new(),
        Err(Failure::Refused(r)) => r.into_iter().map(|n| n.message).collect(),
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn a_division_guarded_by_a_test_of_the_divisor_is_refused_and_the_tip_does_not_promise_it() {
    let m = refusals("fn d(n: int, z: int) -> int {\n  if z != 0 { return n / z }\n  return 0\n}\n");
    assert!(
        !m.is_empty(),
        "the proof is not expected to read the test; if it does, restore the tip"
    );
    for text in &m {
        assert!(
            !text.contains("and branch"),
            "the tip names a way out that does not lower: {text}"
        );
    }
}
