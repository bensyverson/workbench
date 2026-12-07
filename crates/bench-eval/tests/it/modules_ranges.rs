//! The run-time side of MODULES.md's number ranges: `.clamped()` (`[range.into]`,
//! `[settle.clamped]`) and the conversion written with an alias, which traps `conversion` out of
//! range (`[decide.range-conversion]`).

use crate::common;

macro_rules! rt {
    ($name:ident, $id:expr, $src:expr, $want:expr) => {
        #[test]
        fn $name() {
            let _rule: &str = $id;
            assert_eq!(common::show($src), $want);
        }
    };
}

rt!(
    clamped_holds_to_the_range,
    "range.into",
    "fn hold(x: f64) -> f64 in 0...1 { return x.clamped() }\nfn main() -> (f64, f64, f64) { return (hold(-3.0), hold(0.25), hold(7.0)) }",
    "(0, 0.25, 1)"
);
rt!(
    clamped_int,
    "range.into",
    "fn hold(x: int) -> int in 1...8 { return x.clamped() }\nfn main() -> (int, int, int) { return (hold(-3), hold(5), hold(80)) }",
    "(1, 5, 8)"
);
rt!(
    clamped_nan_is_lo,
    "settle.clamped",
    "fn hold(x: f64) -> f64 in 0.25...1 { return x.clamped() }\nfn main() -> f64 { return hold(nan) }",
    "0.25"
);
rt!(
    conversion_in_range,
    "decide.range-conversion",
    "type Unit = f64 in 0...1\nfn main() -> f64 { let u: Unit = Unit(0.75)\nreturn u }",
    "0.75"
);
rt!(
    conversion_out_of_range_traps,
    "decide.range-conversion",
    "type Unit = f64 in 0...1\nfn main() -> f64 { let x: f64 = 1.5\nlet u: Unit = Unit(x)\nreturn u }",
    "trap:conversion"
);
rt!(
    conversion_nan_traps,
    "decide.range-conversion",
    "type Unit = f64 in 0...1\nfn main() -> f64 { let u: Unit = Unit(nan)\nreturn u }",
    "trap:conversion"
);

// Added for the review's surviving mutants: a clamp that is not a no-op, and a float given to an
// `int in` conversion.
rt!(
    clamp_moves_both_ends_of_a_float_range,
    "settle.clamped",
    "fn hold(x: f64) -> f64 in 0.25...1 { return x.clamped() }\nfn main() -> (f64, f64, f64, f64) { return (hold(-5.0), hold(1.5), hold(0.25), hold(1.0)) }",
    "(0.25, 1, 0.25, 1)"
);
rt!(
    clamp_int_moves_both_ends,
    "settle.clamped",
    "fn hold(x: int) -> int in -2...3 { return x.clamped() }\nfn main() -> (int, int, int, int) { return (hold(-9), hold(9), hold(-2), hold(3)) }",
    "(-2, 3, -2, 3)"
);
rt!(
    conversion_of_a_fraction_into_an_int_range_traps,
    "decide.range-conversion",
    "type U = int in 0...9\nfn main() -> int { let x: f64 = 2.5\nlet u: U = U(x)\nreturn u }",
    "trap:conversion"
);
rt!(
    conversion_into_an_int_range_in_range,
    "decide.range-conversion",
    "type U = int in 0...9\nfn main() -> int { let x: f64 = 4.0\nlet u: U = U(x)\nreturn u }",
    "4"
);

// `f32 in` (the GPU's float-to-int route, `[gpu.whole]`): the same clamp over an `f32`, and `nan` is `lo`.
rt!(
    an_f32_range_clamps_a_floored_float,
    "gpu.whole",
    "fn hold(x: f32) -> f32 in -2.0...8.0 { return floor(x).clamped() }\nfn main() -> (f32, f32, f32, f32) { return (hold(-9.5), hold(3.75), hold(80.0), hold(f32(nan))) }",
    "(-2, 3, 8, -2)"
);
