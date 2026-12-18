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

#[test]
fn gpu_picture_capture_passes_the_slot_check() {
    // `[decide.gpu]` admits a `Picture` capture: a `texel` call is the GPU's fetch, and the needs
    // sum skips the Bench body, so the profile check sees the fetch, not the bytes it would index.
    let src = "use host { Picture }\nuse shade { texel }\npub builder Shader { pixel: gpu (vec2f) -> vec4f }\npub language Shader {}\nlet image: Picture = Picture(width: 2, height: 2, rgba: Bytes(count: 16))\npub let p = Shader().pixel((uv) => texel(image, 1, 1))\n";
    let c = checked(src);
    let found = check_gpu_slots(&c);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn gpu_user_texel_is_ordinary_bench_to_the_slot_check() {
    // A user function with `shade.texel`'s name and signature is no fetch: its body is held to the
    // GPU's subset like any other, so the index it makes is a trap finding.
    let src = "use host { Picture }\npub builder Shader { pixel: gpu (vec2f) -> vec4f }\npub language Shader {}\nfn texel(pic: Picture, i: int, j: int) -> vec4f { return vec4f(f32(pic.rgba[i]), 0.0, 0.0, 1.0) }\nlet image: Picture = Picture(width: 2, height: 2, rgba: Bytes(count: 16))\npub let p = Shader().pixel((uv) => texel(image, 1, 1))\n";
    let c = checked(src);
    let found = check_gpu_slots(&c);
    assert!(found.iter().any(|f| f.code == "R007"), "{found:?}");
}
