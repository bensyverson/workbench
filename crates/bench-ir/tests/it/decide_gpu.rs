//! `[decide.gpu]` (MODULES.md): a function that goes into a `gpu (<P>) -> <R>` place is held to the
//! GPU's subset, each construct that leaves it refused with its R code. The passing and refusing
//! cases the rule needs are here, in the `ok!`/`bad!` form `coverage_modules.rs` counts (it reads
//! this file by path); `gpu_slots.rs` holds the finer cases (spans, `via` chains).

use crate::run_common::*;
use bench_ir::check_gpu_slots;

const MODULE: &str = "pub builder Shader { pixel: gpu (vec2f) -> vec4f }\n\
pub language Shader {}\n\
fn grey(v: f32) -> vec4f { return vec4f(v, v, v, 1.0) }\n";

fn codes_of(tail: &str) -> Vec<&'static str> {
    let c = checked(&format!("{MODULE}{tail}"));
    let mut codes: Vec<&'static str> = check_gpu_slots(&c).iter().map(|f| f.code).collect();
    codes.sort_unstable();
    codes.dedup();
    codes
}

macro_rules! ok {
    ($name:ident, $rule:literal, $tail:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            assert_eq!(codes_of($tail), Vec::<&str>::new());
        }
    };
}

macro_rules! bad {
    ($name:ident, $rule:literal, $code:literal, $tail:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $rule;
            assert_eq!(codes_of($tail), [$code]);
        }
    };
}

ok!(
    gpu_subset_passes,
    "decide.gpu",
    "pub let p = Shader().pixel((uv) => {\n  var n: int = 3\n  n = n +% 4\n  var t: f32 = 0.0\n  for i in 0 ..< 4 { t += uv.x }\n  return grey(f32(n) * t)\n})"
);
bad!(
    gpu_f64_refused,
    "decide.gpu",
    "R001",
    "pub let p = Shader().pixel((uv) => grey(f32(f64(uv.x) * 2.0)))"
);
bad!(
    gpu_while_refused,
    "decide.gpu",
    "R002",
    "pub let p = Shader().pixel((uv) => {\n  var n: int = 0\n  while n < 3 { n = n +% 1 }\n  return grey(f32(n))\n})"
);
bad!(
    gpu_recursion_refused,
    "decide.gpu",
    "R004",
    "fn down(n: int) -> int { if n == 0 { return 0 }\nreturn down(n -% 1) }\npub let p = Shader().pixel((uv) => grey(f32(down(3))))"
);
bad!(
    gpu_trap_refused,
    "decide.gpu",
    "R007",
    "pub let p = Shader().pixel((uv) => {\n  let n: int = 2147483647\n  return grey(f32(n + 1))\n})"
);
