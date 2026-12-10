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
    let src = "fn main(n: int) -> int { return n.abs() }";
    assert!(needs(src).contains(&Need::Trap));
    // The float `abs` and `min`/`max` on integers never trap.
    let src = "fn main() -> f32 { let x: f32 = -5.0\nreturn abs(x) + f32(min(3, 4)) }";
    assert!(!needs(src).contains(&Need::Trap));
}

/// Saturating `+|` has no GPU form (bench-gpu refuses it R002), yet the slot check passes it, so
/// `wb check` is clean for a lambda the surface leaf's compile then refuses.
#[test]
fn a_saturating_add_is_refused_by_the_slot_check_too() {
    let full = "bench 1\npub builder Shader { pixel: gpu (vec2f) -> vec4f }\npub language Shader {}\n\
        pub let p = Shader().pixel((uv) => { let n: int = 3\nreturn vec4f(f32(n +| 4), 0.0, 0.0, 1.0) })\n";
    let c = bench_check::check_source(full);
    assert!(c.ok());
    let f = check_gpu_slots(&c);
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "R002");
    assert_eq!(f[0].need, Some(bench_ir::Need::Saturating));
    assert_eq!(
        f[0].message,
        "A `gpu` function cannot use a saturating operation (`n +| 4`)."
    );
    assert!(f[0].tip.contains("`+%`"), "{}", f[0].tip);
}

#[test]
fn a_saturating_subtract_is_refused_and_a_wrapping_one_is_not() {
    let shader = |op: &str| {
        format!(
            "bench 1\npub builder Shader {{ pixel: gpu (vec2f) -> vec4f }}\npub language Shader {{}}\n\
        pub let p = Shader().pixel((uv) => {{ let n: int = 3\nreturn vec4f(f32(n {op} 4), 0.0, 0.0, 1.0) }})\n"
        )
    };
    let c = bench_check::check_source(&shader("-|"));
    assert!(c.ok());
    let f = check_gpu_slots(&c);
    assert_eq!(f.len(), 1, "{f:#?}");
    assert_eq!(f[0].code, "R002");
    let c = bench_check::check_source(&shader("-%"));
    assert!(c.ok());
    assert!(check_gpu_slots(&c).is_empty());
}

/// Every trapping operation is its own R007 finding, in the lambda and in what it calls, so one run
/// shows all of them (a need keeps only its first cause, so the check used to list one).
#[test]
fn each_trapping_operation_of_a_gpu_function_is_its_own_finding() {
    let full = "bench 1\npub builder Shader { pixel: gpu (vec2f) -> vec4f }\npub language Shader {}\n\
        fn bump(n: int) -> int { return n + 1 }\n\
        fn twice(n: int) -> int { return n * 2 }\n\
        pub let p = Shader().pixel((uv) => vec4f(f32(bump(3)), f32(twice(4)), f32(int(uv.x)), 1.0))\n";
    let c = bench_check::check_source(full);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let f = check_gpu_slots(&c);
    let traps: Vec<_> = f.iter().filter(|s| s.code == "R007").collect();
    assert_eq!(traps.len(), 3, "{f:#?}");
    let at = |s: &bench_ir::ProfileFinding| full[s.span.range.start..s.span.range.end].to_string();
    let mut shown: Vec<String> = traps.iter().map(|s| at(s)).collect();
    shown.sort();
    assert_eq!(shown, ["int(uv.x)", "n * 2", "n + 1"]);
    // Other needs stay one finding each: an f64 read many times is one R001.
    let many = "bench 1\npub builder Shader { pixel: gpu (vec2f) -> vec4f }\npub language Shader {}\n\
        pub let p = Shader().pixel((uv) => vec4f(f32(f64(uv.x)), f32(f64(uv.y)), f32(f64(uv.x) * 2.0), 1.0))\n";
    let c = bench_check::check_source(many);
    let f = check_gpu_slots(&c);
    assert_eq!(f.iter().filter(|s| s.code == "R001").count(), 1, "{f:#?}");
}

/// A conversion's R007 tip names the three steps to a whole number and the page that shows them, where
/// an arithmetic one's names the wrapping operators.
#[test]
fn a_trapping_conversion_tip_names_floor_clamp_convert() {
    let full = "bench 1\npub builder Shader { pixel: gpu (vec2f) -> vec4f }\npub language Shader {}\n\
        pub let p = Shader().pixel((uv) => { let n: int = 2147483647\nreturn vec4f(f32(int(uv.x)), f32(n + 1), 0.0, 1.0) })\n";
    let c = bench_check::check_source(full);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let f = check_gpu_slots(&c);
    let at = |s: &bench_ir::ProfileFinding| full[s.span.range.start..s.span.range.end].to_string();
    let conv = f.iter().find(|s| at(s) == "int(uv.x)").expect("the conversion");
    for word in ["floor", "clamped", "[gpu.whole]"] {
        assert!(conv.tip.contains(word), "{word}: {}", conv.tip);
    }
    let add = f.iter().find(|s| at(s) == "n + 1").expect("the addition");
    assert!(
        add.tip.contains("+%") && !add.tip.contains("[gpu.whole]"),
        "{}",
        add.tip
    );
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

/// rev71 probe: a saturating add stays legal on the CPU, and a gpu slot that does not reach it is clean.
#[test]
fn a_saturating_add_the_gpu_slot_does_not_reach_is_not_refused() {
    let full = "bench 1\npub builder Shader { pixel: gpu (vec2f) -> vec4f }\npub language Shader {}\n\
        fn cpu(n: int) -> int { return n +| 4 }\n\
        pub let p = Shader().pixel((uv) => vec4f(uv.x, uv.y, 0.0, 1.0))\n";
    let c = bench_check::check_source(full);
    assert!(c.ok(), "{:?}", c.diagnostics);
    assert!(check_gpu_slots(&c).is_empty());
    assert!(needs("fn main(n: int) -> int { return n +| 4 }").contains(&Need::Saturating));
}
