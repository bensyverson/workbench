//! rev60f: what the interpreter traps on or bench-gpu refuses must be a need `needs_of` reports, so the
//! `gpu` slot check refuses it with its code (the spec's R007 and R006).

use crate::run_common::*;
use bench_ir::{Need, check_gpu_slots, needs_of};
use bench_rt::Budget;

fn needs(src: &str) -> Vec<Need> {
    let c = checked(src);
    let p = lowered(&c, "main").expect("lowers");
    needs_of(&p, p.entries[0].1).into_iter().map(|n| n.need).collect()
}

/// `abs` of the least `int` traps `overflow` in the interpreter, so the check must say Trap.
#[test]
fn int_abs_is_a_trap_need() {
    let src = "fn main() -> int { let n: int = 0 -% 2147483647 -% 1\nreturn abs(n) }";
    let c = checked(src);
    let e = tree(&c, "main", Vec::new(), Budget::default());
    assert!(account(&e).starts_with("trap overflow"), "{}", account(&e));
    assert!(needs(src).contains(&Need::Trap));
    let src = "fn main() -> int { let n: int = 5\nreturn n.abs() }";
    assert!(needs(src).contains(&Need::Trap));
    // The float `abs` and `min`/`max` on integers never trap.
    let src = "fn main() -> f32 { let x: f32 = -5.0\nreturn abs(x) + f32(min(3, 4)) }";
    assert!(!needs(src).contains(&Need::Trap));
}

/// Saturating `+|` has no GPU form (bench-gpu refuses it R002), yet the slot check passes it, so
/// `wb check` is clean for a lambda the surface leaf's compile then refuses.
#[test]
#[ignore = "red probe for 1fldqC: the slot check admits +| that bench-gpu refuses R002"]
fn red_probe_a_saturating_add_is_refused_by_the_slot_check_too() {
    let full = "bench 1\npub builder Shader { pixel: gpu (vec2f) -> vec4f }\npub language Shader {}\n\
        pub let p = Shader().pixel((uv) => { let n: int = 3\nreturn vec4f(f32(n +| 4), 0.0, 0.0, 1.0) })\n";
    let c = bench_check::check_source(full);
    assert!(c.ok());
    assert!(!check_gpu_slots(&c).is_empty());
}

/// Float `%` has no GPU form (R006): the slot check says so, as `wb check` is to list it.
#[test]
fn a_float_remainder_is_refused_r006() {
    let full = "bench 1\npub builder Shader { pixel: gpu (vec2f) -> vec4f }\npub language Shader {}\n\
        pub let p = Shader().pixel((uv) => vec4f(uv.x % 2.0, 0.0, 0.0, 1.0))\n";
    let c = bench_check::check_source(full);
    assert!(c.ok());
    let f = check_gpu_slots(&c);
    assert_eq!(f.iter().map(|s| s.code).collect::<Vec<_>>(), ["R006"], "{f:#?}");
    // The floored spelling still passes.
    let full = full.replace("uv.x % 2.0", "uv.x - 2.0 * floor(uv.x / 2.0)");
    let c = bench_check::check_source(&full);
    assert!(check_gpu_slots(&c).is_empty());
}
