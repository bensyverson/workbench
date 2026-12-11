//! `.clamped()` (the IR's `Clamp`) compiles, and the LIR engine agrees with bench-eval and the IR
//! interpreter on every operand type the checker lets one take: `int in`, `f64 in` and `f32 in`
//! ranges (`[range.into]`: the operand is the range's own type, and the bounds are finite, ordered
//! and whole for `int`, exact in an `f32`), at the operand values that are the edges: the bounds
//! themselves, one either side, `nan` (which is `<lo>`, `[settle.clamped]`), both infinities,
//! `-0.0` (which `clamp` keeps when it is inside the range), and the extremes of each type.

use crate::lir_common;
use crate::run_common;

use bench_rt::Budget;
use lir_common::*;
use run_common::*;

/// The tree, the IR interpreter and the LIR on `src`'s `main`; the LIR must compile it. The three
/// agree on value (to the bit, `nan` payload aside), trap and counts; and so does the LIR at one
/// short of each count the run used. Returns the tree's account.
fn same_all(src: &str) -> String {
    let c = checked(src);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let b = Budget {
        steps: 5_000,
        depth: 50,
        cells: 5_000,
    };
    let t = tree(&c, "main", Vec::new(), b);
    let i = ir(&c, &p, "main", Vec::new(), b);
    assert!(agree(&t, &i), "{src}\n  tree {}\n  ir   {}", account(&t), account(&i));
    let r = lir_run(&c, &p, "main", Vec::new(), b).unwrap_or_else(|e| panic!("{src}: {e}"));
    assert!(
        agree_n(&t, &r),
        "{src}\n  tree {}\n  lir  {}",
        account_n(&t),
        account_n(&r)
    );
    // And one short of each count the run used.
    let n = t.counts;
    for cut in [
        Budget {
            steps: n.steps.saturating_sub(1),
            ..b
        },
        Budget {
            depth: n.depth.saturating_sub(1),
            ..b
        },
        Budget {
            cells: n.cells.saturating_sub(1),
            ..b
        },
    ] {
        let t = tree(&c, "main", Vec::new(), cut);
        let r = lir_run(&c, &p, "main", Vec::new(), cut).expect("compiled");
        assert!(
            agree_n(&t, &r),
            "{src} cut {cut:?}\n  tree {}\n  lir  {}",
            account_n(&t),
            account_n(&r)
        );
    }
    account_n(&t)
}

/// The `let <x>: <range> = (<v>).clamped()` form of a ranged place, held to the range.
fn clamped(range: &str, ty: &str, v: &str) -> String {
    format!("fn main() -> {range} {{ let a: {ty} = {v}\nreturn a.clamped() }}")
}

#[test]
fn an_int_is_clamped_at_every_edge_of_its_range() {
    for range in [
        "int in -2147483648...2147483647",
        "int in -10...10",
        "int in 3...3",
        "int in 0...7",
        "int in -2147483648...-2147483647",
    ] {
        for x in [
            "-2147483648",
            "-1000",
            "-11",
            "-10",
            "-1",
            "0",
            "1",
            "3",
            "7",
            "10",
            "11",
            "1000",
            "2147483647",
        ] {
            same_all(&clamped(range, "int", x));
        }
    }
}

#[test]
fn a_clamped_int_in_a_let_keeps_its_value() {
    // The hint's own spelling: the clamp feeds a ranged `let`, which is read back.
    for x in ["-1000", "-10", "0", "10", "1000"] {
        same_all(&format!(
            "fn main() -> int {{ let a: int = {x}\nlet b: int in -10...10 = a.clamped()\nreturn int(b) }}"
        ));
    }
}

#[test]
fn an_f64_is_clamped_with_nan_both_infinities_and_minus_zero() {
    for range in [
        "f64 in 0.0...1.0",
        "f64 in -2.5...2.5",
        "f64 in 0.0...0.0",
        "f64 in -1.0e300...1.0e300",
    ] {
        for x in [
            "nan", "inf", "-inf", "-1.0e300", "-100.0", "-2.5", "-0.0", "0.0", "0.5", "1.0", "2.5", "100.0", "1.0e300",
        ] {
            same_all(&clamped(range, "f64", x));
        }
    }
}

#[test]
fn an_f32_is_clamped_with_nan_both_infinities_and_minus_zero() {
    for range in ["f32 in -2.5...2.5", "f32 in 0.0...1.0", "f32 in -8388608.0...8388608.0"] {
        for x in [
            "nan", "inf", "-inf", "-1.0e7", "-3.0", "-2.5", "-0.0", "0.0", "0.25", "1.0", "2.5", "3.0", "1.0e7",
        ] {
            same_all(&clamped(range, "f32", &format!("f32({x})")));
        }
    }
}

#[test]
fn a_clamped_call_of_a_computed_value_in_a_loop() {
    // The per-frame shape: a step accumulates, then clamps the computed value into the
    // function's ranged result.
    same_all(
        "fn main() -> f64 in 0.0...100.0 { var s = 0.0\nvar k = 1.0\nfor i in 0 ..< 5 { k = k * 3.0 - 2.5\ns = s + f64(i) }\nreturn (k + s).clamped() }",
    );
    // And the clamp of a value that came through a function call, held to a ranged `let`.
    same_all(
        "fn g(x: f64) -> f64 { return x * 2.0 - 1.0 }\nfn main() -> f64 { let a: f64 in -1.0...1.0 = g(3.0).clamped()\nlet b: f64 in -1.0...1.0 = g(-3.0).clamped()\nreturn a + b }",
    );
}

#[test]
fn ranged_bounds_may_be_constants() {
    same_all("let LO: f64 = -2.5\nlet HI: f64 = 2.5\nfn main() -> f64 in LO...HI { return (7.0).clamped() }");
    same_all("let LO: f64 = -2.5\nlet HI: f64 = 2.5\nfn main() -> f64 in LO...HI { return (nan).clamped() }");
}

#[test]
fn the_clamp_fills_an_optional_place_and_a_ranged_parameter() {
    // The checker holds a clamp to an optional place (`range_in` looks through the `?`) and to a
    // function's ranged parameter; both are the same `Clamp` under the place.
    same_all("fn main() -> f64 in 0.0...1.0? { return (2.5).clamped() }");
    same_all(
        "fn g(x: f64 in 0.0...1.0) -> f64 { return x }\nfn main() -> f64 { return g((2.5).clamped()) + g((nan).clamped()) }",
    );
}
