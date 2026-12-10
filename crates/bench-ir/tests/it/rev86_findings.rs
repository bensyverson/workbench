//! Review 86 probes: the `gpu` slot check and 64-bit integers.

use crate::run_common::*;
use bench_ir::check_gpu_slots;

const MODULE: &str = "pub builder Shader { pixel: gpu (vec2f) -> vec4f }\n\
pub language Shader {}\n\
fn grey(v: f32) -> vec4f { return vec4f(v, v, v, 1.0) }\n";

/// Review 86, left open: `type_need` (needs.rs) names only `u8`, `u16` and `i16` (`Need::SmallInt`), so the
/// check of a function in a `gpu` place passes a lambda holding an `i64` or `u64`; only the later GPU
/// lowering (bench-gpu) refuses it. LANGUAGE.md `[num.wide]` and help_codes R002 say the check does.
#[test]
fn a_gpu_slot_lambda_holding_a_64_bit_integer_is_refused_r002() {
    for ty in ["i64", "u64"] {
        let body = format!("{{ let n: {ty} = 5\nlet m = n +% 4\nreturn grey(uv.x) }}");
        let c = checked(&format!("{MODULE}pub let p = Shader().pixel((uv) => {body})"));
        let f = check_gpu_slots(&c);
        assert!(f.iter().any(|s| s.code == "R002"), "{ty}: {f:#?}");
    }
}
