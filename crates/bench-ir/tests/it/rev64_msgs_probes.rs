//! Review probes for the msgs63 commit (bfd32920): the slot check's tips.

use bench_ir::check_gpu_slots;

/// A trapping `+` whose source text begins with a conversion `int(` gets the arithmetic tip, not the
/// conversion's (`is_conversion` looks at the text's prefix only).
#[test]
fn an_addition_that_starts_with_a_conversion_gets_the_arithmetic_tip() {
    let full = "bench 1\npub builder Shader { pixel: gpu (vec2f) -> vec4f }\npub language Shader {}\n\
        pub let p = Shader().pixel((uv) => vec4f(f32(int(uv.x) + 1), 0.0, 0.0, 1.0))\n";
    let c = bench_check::check_source(full);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let f = check_gpu_slots(&c);
    let at = |s: &bench_ir::ProfileFinding| full[s.span.range.start..s.span.range.end].to_string();
    for s in &f {
        println!("{} @ `{}`: {} || {}", s.code, at(s), s.message, s.tip);
    }
    let add = f.iter().find(|s| at(s) == "int(uv.x) + 1").expect("the addition");
    assert!(!add.tip.contains("[gpu.whole]"), "{}", add.tip);
}
