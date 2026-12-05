//! The run-time side of MODULES.md's number ranges: `.clamped()` (`[range.into]`,
//! `[settle.clamped]`) and the conversion written with an alias, which traps `conversion` out of
//! range (`[decide.range-conversion]`).

mod common;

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
