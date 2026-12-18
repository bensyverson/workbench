//! Run-time rules about numbers and how they print.
use crate::common;

use bench_eval::Val;

// ---- conversions and comparison ----
rt!(
    convert_widening,
    "num.convert",
    "fn main() -> int { let a: u16 = 7\nreturn int(a) + 1 }",
    "8"
);
rt!(
    convert_whole_float,
    "num.convert",
    "fn main() -> int { let x: f64 = 3.0\nreturn int(x) }",
    "3"
);
rt!(
    convert_fraction_traps,
    "num.convert",
    "fn main() -> int { let x: f64 = 2.5\nreturn int(x) }",
    "trap:conversion"
);
rt!(
    convert_too_big_traps,
    "num.convert",
    "fn main() -> u8 { let n: int = 300\nreturn u8(n) }",
    "trap:conversion"
);
rt!(
    convert_nan_traps,
    "num.convert",
    "fn main() -> int { let x: f64 = nan\nreturn int(x) }",
    "trap:conversion"
);
rt!(
    convert_to_float_is_exact,
    "num.convert",
    "fn main() -> f64 { let n: int = 5\nreturn f64(n) / 2.0 }",
    "2.5"
);
rt!(
    convert_f32_rounds_once,
    "decide.conversions",
    "fn main() -> String { let a: f64 = 0.1\nlet b = f32(a)\nreturn \"{b}\" }",
    "\"0.1\""
);
// No comparison across types (Ben, 2026-12-05): one side is converted first. These compared
// across types before the ruling.
rt!(
    compare_after_converting,
    "num.compare-types",
    "fn main() -> bool { let a: int = -1\nlet b: u32 = 5\nreturn a < int(b) }",
    "true"
);
rt!(
    compare_f64_f32_exact_value,
    "settle.compare-example",
    "fn main() -> (bool, bool) { let a: f64 = 0.1\nlet b = f32(a)\nlet c: f64 = 0.5\nlet d = f32(c)\nreturn (a == f64(b), c == f64(d)) }",
    "(false, true)"
);

// ---- operators ----
rt!(
    div_truncates,
    "num.div-rem-pow",
    "fn main() -> (int, int) { let a: int = 7\nlet b: int = -2\nlet c: int = -7\nreturn (a / b, c / 2) }",
    "(-3, -3)"
);
rt!(
    rem_takes_dividend_sign,
    "num.div-rem-pow",
    "fn main() -> (int, f64) { let a: int = -7\nlet f: f64 = 5.5\nreturn (a % 12, f % 2.0) }",
    "(-7, 1.5)"
);
rt!(
    pow_ints,
    "num.div-rem-pow",
    "fn main() -> int { let b: int = 2\nreturn b ** 10 }",
    "1024"
);
rt!(
    pow_zero_zero,
    "num.div-rem-pow",
    "fn main() -> int { let b: int = 0\nreturn b ** 0 }",
    "1"
);
rt!(
    wrap_ops,
    "num.wrap-sat-bits",
    "fn main() -> (u8, int, u32) { let a: u8 = 250\nlet c: int = 2147483647\nlet m: u32 = 4000000000\nreturn (a +% 10, c +% 1, m *% 3) }",
    "(4, -2147483648, 3410065408)"
);
rt!(
    sat_ops,
    "num.wrap-sat-bits",
    "fn main() -> (u8, u8) { let a: u8 = 250\nlet b: u8 = 3\nreturn (a +| 10, b -| 5) }",
    "(255, 0)"
);
rt!(
    bit_ops,
    "num.wrap-sat-bits",
    "fn main() -> (int, int, int, int) { let a: int = 12\nreturn ((a & 10) | 1, a ^ 5, ~a, a << 4) }",
    "(9, 9, -13, 192)"
);
rt!(
    compound_assign,
    "num.operators",
    "fn main() -> int { var a = 10\na += 5\na -= 3\na *= 2\na /= 5\na %= 3\nreturn a }",
    "1"
);
rt!(
    ieee_zero_and_nan,
    "num.ieee",
    "fn main() -> (bool, bool, bool, bool) { let z: f64 = -0.0\nlet n: f64 = nan\nlet i: f64 = inf\nreturn (z == 0.0, n == n, n.isNan, i.isFinite) }",
    "(true, false, true, false)"
);
rt!(
    neg_zero_literal,
    "settle.float-edges",
    "fn main() -> f64 { let z: f64 = -0.0\nreturn 1.0 / z }",
    "-inf"
);
rt!(
    float_div_rem_by_zero,
    "settle.float-edges",
    "fn main() -> (f64, f64, f64) { let z: f64 = 0.0\nreturn (1.0 / z, z / z, 5.0 % z) }",
    "(inf, nan, nan)"
);
rt!(
    f32_rounds_every_operation,
    "settle.float-edges",
    "fn main() -> (String, String) { let a: f32 = 0.1\nlet b: f32 = 0.2\nlet x: f64 = 0.1\nlet y: f64 = 0.2\nreturn (\"{a + b}\", \"{x + y}\") }",
    "(\"0.3\", \"0.30000000000000004\")"
);
rt!(
    float_pow_operator_is_pow,
    "settle.float-edges",
    "fn main() -> bool { let a: f64 = 2.0\nreturn a ** 0.5 == pow(a, 0.5) }",
    "true"
);

// ---- integer edges ----
rt!(
    int_min_div_neg_one,
    "settle.int-edges",
    "fn main() -> int { let m: int = -2147483648\nlet d: int = -1\nreturn m / d }",
    "trap:overflow"
);
rt!(
    abs_of_int_min,
    "settle.int-edges",
    "fn main() -> int { let m: int = -2147483648\nreturn abs(m) }",
    "trap:overflow"
);
rt!(
    add_overflow,
    "guarantee.runs",
    "fn main() -> int { let m: int = 2147483647\nreturn m + 1 }",
    "trap:overflow"
);
rt!(
    mul_overflow_u32,
    "guarantee.runs",
    "fn main() -> u32 { let m: u32 = 4000000000\nreturn m * 3 }",
    "trap:overflow"
);
rt!(
    sub_below_zero_unsigned,
    "settle.int-edges",
    "fn main() -> u8 { let a: u8 = 1\nlet b: u8 = 2\nreturn a - b }",
    "trap:overflow"
);
rt!(
    rem_by_zero_traps,
    "settle.int-edges",
    "fn main() -> int { let z: int = 0\nreturn 5 % z }",
    "trap:division-by-zero"
);
rt!(
    div_by_zero_traps,
    "guarantee.runs",
    "fn main() -> int { let z: int = 0\nreturn 5 / z }",
    "trap:division-by-zero"
);
rt!(
    neg_unsigned_traps_unless_zero,
    "settle.int-edges",
    "fn main() -> u8 { let a: u8 = 1\nreturn -a }",
    "trap:overflow"
);
rt!(
    neg_unsigned_zero,
    "settle.int-edges",
    "fn main() -> u8 { let a: u8 = 0\nreturn -a }",
    "0"
);
rt!(
    shift_right_signed_and_unsigned,
    "settle.int-edges",
    "fn main() -> (int, u32) { let a: int = -8\nlet b: u32 = 4294967295\nreturn (a >> 1, b >> 28) }",
    "(-4, 15)"
);
rt!(
    bit_not_within_width,
    "settle.int-edges",
    "fn main() -> u8 { let a: u8 = 5\nreturn ~a }",
    "250"
);
rt!(
    shift_count_masked,
    "decide.shift",
    "fn main() -> (int, int, u8) { let a: int = 1\nlet b: u8 = 1\nreturn (a << 33, a << -1, b << 9) }",
    "(2, -2147483648, 2)"
);
rt!(
    shift_loses_bits,
    "decide.shift",
    "fn main() -> u8 { let a: u8 = 255\nreturn a << 4 }",
    "240"
);
rt!(
    negative_exponent_traps,
    "decide.neg-exponent",
    "fn main() -> int { let e: int = -1\nlet b: int = 2\nreturn b ** e }",
    "trap:negative-exponent"
);
rt!(
    int_pow_overflow_traps,
    "settle.int-edges",
    "fn main() -> int { let b: int = 2\nreturn b ** 31 }",
    "trap:overflow"
);
rt!(
    int_pow_traps_exactly_when_the_power_does_not_fit,
    "settle.int-edges",
    "fn main() -> (int, int, u32, u32, int) { let two: int = 2\nlet m: int = -2\nlet a: u32 = 65535\nlet z: int = 0\nreturn (two ** 30, m ** 31, a ** 2, a ** 0, z ** 5) }",
    "(1073741824, -2147483648, 4294836225, 1, 0)"
);
rt!(
    int_pow_two_to_the_31_overflows,
    "settle.int-edges",
    "fn main() -> int { let two: int = 2\nreturn two ** 31 }",
    "trap:overflow"
);
rt!(
    int_pow_minus_two_to_the_32_overflows,
    "settle.int-edges",
    "fn main() -> int { let m: int = -2\nreturn m ** 32 }",
    "trap:overflow"
);
rt!(
    int_pow_u32_just_past_the_range_overflows,
    "settle.int-edges",
    "fn main() -> u32 { let a: u32 = 65536\nreturn a ** 2 }",
    "trap:overflow"
);
rt!(
    int_pow_huge_exponent_of_a_big_base_overflows_without_looping,
    "settle.int-edges",
    "fn main() -> int { let b: int = 3\nlet e: int = 2147483647\nreturn b ** e }",
    "trap:overflow"
);
rt!(
    int_pow_big_exponent_of_one,
    "settle.int-edges",
    "fn main() -> int { let b: int = 1\nlet e: int = 2147483647\nreturn b ** e }",
    "1"
);

// ---- math functions ----
rt!(
    math_basic,
    "num.math-fns",
    "fn main() -> (f64, f64, f64, f64, f64) { let a: f64 = 16.0\nreturn (sqrt(a), hypot(3.0, 4.0), hypot(1.0, 2.0, 2.0), floor(-1.5), trunc(-1.5)) }",
    "(4, 5, 3, -2, -1)"
);
rt!(
    sign_keeps_zero_sign,
    "num.math-fns",
    "fn main() -> (f64, f64, f64) { let z: f64 = -0.0\nlet n: f64 = nan\nreturn (1.0 / sign(z), sign(-3.0), sign(n)) }",
    "(-inf, -1, nan)"
);
rt!(
    abs_min_max_ints,
    "num.abs-min-max-int",
    "fn main() -> (int, int, int) { let a: int = -5\nreturn (abs(a), min(3, 2), max(3, 2)) }",
    "(5, 2, 3)"
);
rt!(
    min_max_nan_and_zero,
    "num.minmax",
    "fn main() -> (f64, f64, f64) { let n: f64 = nan\nlet z: f64 = 0.0\nlet m: f64 = -0.0\nreturn (min(n, 1.0), 1.0 / min(z, m), 1.0 / max(m, z)) }",
    "(nan, -inf, inf)"
);
rt!(
    rounding_names,
    "num.round",
    "fn main() -> (f64, f64, f64, f64) { let a: f64 = -2.5\nlet b: f64 = 2.5\nreturn (roundHalfUp(a), roundHalfAway(a), roundHalfEven(b), roundHalfEven(3.5)) }",
    "(-2, -3, 2, 4)"
);
rt!(
    parse_numbers,
    "num.parse",
    "fn main() -> (int?, int?, int?, int?, int?) { let a = \"12\"\nlet b = \"x\"\nlet c = \"2147483648\"\nlet d = \"-3\"\nlet e = \"+3\"\nreturn (a.toInt(), b.toInt(), c.toInt(), d.toInt(), e.toInt()) }",
    "(12, none, none, -3, none)"
);
rt!(
    parse_floats,
    "decide.conversions",
    "fn main() -> (f64?, f64?, f64?, f64?, f64?, f64?) { let a = \" 1\"\nlet b = \"1e3\"\nlet c = \".5\"\nlet d = \"1.\"\nlet e = \"-inf\"\nlet f = \"nan\"\nreturn (a.toF64(), b.toF64(), c.toF64(), d.toF64(), e.toF64(), f.toF64()) }",
    "(none, 1000, 0.5, 1, -inf, nan)"
);
rt!(
    parse_floats_bare_point,
    "decide.conversions",
    "fn main() -> (f64?, f64?, f64?, f64?, f64?, f64?, f64?, f64?, f64?, f64?, f64?) { return (\"-.5\".toF64(), \"1.e3\".toF64(), \"+.5e-2\".toF64(), \".\".toF64(), \"-.\".toF64(), \".e5\".toF64(), \"1..2\".toF64(), \" 1.\".toF64(), \"\".toF64(), \"0x1\".toF64(), \"1.5.\".toF64()) }",
    "(-0.5, 1000, 0.005, none, none, none, none, none, none, none, none)"
);
rt!(
    char_of_surrogate_is_none,
    "decide.conversions",
    "fn main() -> (Char?, Char?, Char?) { let a: int = 55296\nlet b: int = 1114112\nlet c: int = 65 \nreturn (Char(a), Char(b), Char(c)) }",
    "(none, none, 'A')"
);

fn bits(src: &str) -> u64 {
    match common::value(src) {
        Val::F64(x) => x.to_bits(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn math_bits_come_from_bench_math() {
    let _rule = "num.math-bits";
    let cases: [(&str, f64); 6] = [
        ("sin(1.0)", bench_math::sin(1.0)),
        ("cos(1.0)", bench_math::cos(1.0)),
        ("tan(1.0)", bench_math::tan(1.0)),
        ("exp(1.0)", bench_math::exp(1.0)),
        ("log(10.0)", bench_math::log(10.0)),
        ("atan2(1.0, 2.0)", bench_math::atan2(1.0, 2.0)),
    ];
    for (e, want) in cases {
        let src = format!("fn main() -> f64 {{ return {e} }}");
        assert_eq!(bits(&src), want.to_bits(), "{e}");
    }
}

/// Spacing between `a` and `b` in units in the last place (both finite, same sign).
fn ulps(a: f64, b: f64) -> u64 {
    (a.to_bits() as i64 - b.to_bits() as i64).unsigned_abs()
}

#[test]
#[allow(
    clippy::approx_constant,
    reason = "the table holds the correctly rounded values as printed"
)]
fn asin_acos_cbrt_table_is_within_one_ulp_of_the_correctly_rounded_value() {
    let _rule = "num.math-fns";
    // Correctly rounded results (from the exact value, checked against 40-digit references), one ulp allowed.
    let table: [(&str, f64); 24] = [
        ("asin(0.0)", 0.0),
        ("asin(1.0)", 1.5707963267948966),
        ("asin(-1.0)", -1.5707963267948966),
        ("asin(0.5)", 0.5235987755982989),
        ("asin(-0.5)", -0.5235987755982989),
        ("acos(0.0)", 1.5707963267948966),
        ("acos(1.0)", 0.0),
        ("acos(-1.0)", 3.141592653589793),
        ("acos(0.5)", 1.0471975511965979),
        ("acos(-0.5)", 2.0943951023931957),
        ("cbrt(0.0)", 0.0),
        ("cbrt(1.0)", 1.0),
        ("cbrt(-1.0)", -1.0),
        ("cbrt(8.0)", 2.0),
        ("cbrt(-8.0)", -2.0),
        ("cbrt(27.0)", 3.0),
        ("cbrt(0.5)", 0.7937005259840998),
        ("cbrt(-0.5)", -0.7937005259840998),
        ("cbrt(2.0)", 1.2599210498948732),
        ("cbrt(1e300)", 1e100),
        ("cbrt(-1e300)", -1e100),
        ("cbrt(1e-300)", 1e-100),
        ("cbrt(5e-324)", 1.7031839360032603e-108),
        ("cbrt(0.001)", 0.1),
    ];
    for (e, want) in table {
        let src = format!("fn main() -> f64 {{ return {e} }}");
        let got = f64::from_bits(bits(&src));
        assert!(ulps(got, want) <= 1, "{e}: got {got:e}, want {want:e}");
    }
}

#[test]
fn asin_acos_cbrt_bits_come_from_bench_math() {
    let _rule = "num.math-bits";
    let cases: [(&str, f64); 6] = [
        ("asin(0.3)", bench_math::asin(0.3)),
        ("acos(-0.7)", bench_math::acos(-0.7)),
        ("cbrt(10.0)", bench_math::cbrt(10.0)),
        ("cbrt(-10.0)", bench_math::cbrt(-10.0)),
        ("asin(0.99)", bench_math::asin(0.99)),
        ("acos(0.99)", bench_math::acos(0.99)),
    ];
    for (e, want) in cases {
        let src = format!("fn main() -> f64 {{ return {e} }}");
        assert_eq!(bits(&src), want.to_bits(), "{e}");
    }
}

#[test]
fn asin_acos_outside_the_unit_interval_are_nan_as_sqrt_of_a_negative_is() {
    let _rule = "num.math-fns";
    for e in [
        "asin(1.5)",
        "asin(-1.5)",
        "acos(1.0000001)",
        "acos(-2.0)",
        "asin(inf)",
        "acos(nan)",
        "sqrt(-1.0)",
    ] {
        let src = format!("fn main() -> f64 {{ return {e} }}");
        assert!(f64::from_bits(bits(&src)).is_nan(), "{e}");
    }
}

#[test]
fn cbrt_keeps_the_sign_of_zero_and_of_infinity() {
    let _rule = "num.math-fns";
    let src = "fn main() -> f64 { let z: f64 = -0.0\nreturn cbrt(z) }";
    assert_eq!(bits(src), (-0.0f64).to_bits());
    let src = "fn main() -> f64 { return cbrt(-inf) }";
    assert_eq!(f64::from_bits(bits(src)), f64::NEG_INFINITY);
}

#[test]
fn asin_acos_cbrt_on_f32_compute_in_f64_and_round_once() {
    let _rule = "decide.math";
    for (e, want) in [
        ("asin(x)", bench_math::asin(0.3f32 as f64)),
        ("acos(x)", bench_math::acos(0.3f32 as f64)),
        ("cbrt(x)", bench_math::cbrt(0.3f32 as f64)),
    ] {
        let src = format!("fn main() -> f64 {{ let x: f32 = 0.3\nlet y = {e}\nreturn f64(y) }}");
        assert_eq!(bits(&src), ((want as f32) as f64).to_bits(), "{e}");
    }
}

#[test]
fn decide_math_f32_computes_in_f64_and_rounds_once() {
    let _rule = "decide.math";
    let src = "fn main() -> f64 { let x: f32 = 1.5\nlet y = sin(x)\nreturn f64(y) }";
    let want = (bench_math::sin(1.5) as f32) as f64;
    assert_eq!(bits(src), want.to_bits());
}

#[test]
fn pow_is_benchs_own() {
    let _rule = "num.pow";
    let src = "fn main() -> f64 { let a: f64 = 2.0\nlet b: f64 = -0.5\nreturn pow(a, b) }";
    assert_eq!(bits(src), bench_math::pow(2.0, -0.5).to_bits());
}

// ---- printing ----
rt!(
    shortest_print,
    "str.shortest",
    "fn main() -> String { return \"{0.1} {12.0} {-3.5} {1e21} {1e-7} {123456789012345680000.0} {0.000001}\" }",
    "\"0.1 12 -3.5 1e+21 1e-7 123456789012345680000 0.000001\""
);
rt!(
    shortest_print_specials,
    "str.shortest",
    "fn main() -> String { let z: f64 = -0.0\nreturn \"{z} {inf} {-inf} {nan}\" }",
    "\"0 inf -inf nan\""
);
rt!(
    fixed_rounds_the_exact_value,
    "str.fixed",
    "fn main() -> String { return \"{1.005:.2} {2.5:.0} {0.125:.2} {-2.5:.0} {1.5:.0}\" }",
    "\"1.00 3 0.13 -3 2\""
);
rt!(
    fixed_keeps_negative_sign,
    "str.fixed",
    "fn main() -> String { let z: f64 = -0.0\nreturn \"{-0.001:.2} {0.0:.2} {z:.2} {1e21:.2}\" }",
    "\"-0.00 0.00 0.00 1e+21\""
);
rt!(
    commas,
    "str.commas",
    "fn main() -> String { let n: int = 3000000\nlet m: int = -1234567\nreturn \"{n:,} {m:,} {999:,} {1234.5:,.2}\" }",
    "\"3,000,000 -1,234,567 999 1,234.50\""
);
rt!(
    hex_prints_each_int_type,
    "str.hex",
    "fn main() -> String { let a: int = -1\nlet b: u8 = 255\nlet c: u32 = 4000000000\nlet d: i64 = -1\nlet e: u64 = 18446744073709551615\nlet g: u8 = 15\nlet h: i16 = -1\nreturn \"{a:x} {b:x} {c:x} {d:x} {e:x} {g:04x} {a:X} {h:x}\" }",
    "\"ffffffff ff ee6b2800 ffffffffffffffff ffffffffffffffff 000f FFFFFFFF ffff\""
);
rt!(
    hex_pads_to_at_least_the_width,
    "str.hex",
    "fn main() -> String { let a: int = 255\nlet b: u32 = 3735928559\nreturn \"{a:08x} {b:08x} {a:04x} {b:02X}\" }",
    "\"000000ff deadbeef 00ff DEADBEEF\""
);
rt!(
    interpolation_types,
    "decide.interpolation-types",
    "enum Color { red, green }\nfn main() -> String { let c = Color.green\nreturn \"{c} {'x'} {true} {\"s\"} {7}\" }",
    "\"green x true s 7\""
);
rt!(
    string_escapes_run,
    "str.escapes",
    "fn main() -> int { return \"a\\nb\\t\\{\\}\\\"\".chars.count }",
    "7"
);

// ---- the printing routines directly ----
#[test]
fn js_number_layout() {
    use bench_eval::fmt::*;
    let _rule = "str.shortest";
    assert_eq!(js_f64(0.1 + 0.2), "0.30000000000000004");
    assert_eq!(js_f64(1e21), "1e+21");
    assert_eq!(js_f64(1.5e-7), "1.5e-7");
    assert_eq!(js_f64(-0.0), "0");
    assert_eq!(js_f64(100.0), "100");
    assert_eq!(js_f64(f64::MIN_POSITIVE * 0.5), "1.1125369292536007e-308");
    assert_eq!(js_f64(f64::MAX), "1.7976931348623157e+308");
    assert_eq!(js_f32(0.1f32 as f64), "0.1");
    assert_eq!(js_f32(16777216.0), "16777216");
    assert_eq!(js_f32(1e-7f32 as f64), "1e-7");
}

#[test]
fn to_fixed_matches_javascript() {
    use bench_eval::fmt::*;
    let _rule = "str.fixed";
    // Values checked against node's toFixed.
    assert_eq!(to_fixed(1.005, 2), "1.00");
    assert_eq!(to_fixed(1.45, 1), "1.4");
    assert_eq!(to_fixed(8.345, 2), "8.35");
    assert_eq!(to_fixed(0.5, 0), "1");
    assert_eq!(to_fixed(-0.5, 0), "-1");
    assert_eq!(to_fixed(5e-324, 3), "0.000");
    assert_eq!(to_fixed(123456789.0, 3), "123456789.000");
    assert_eq!(to_fixed(0.1, 20), "0.10000000000000000555");
    assert_eq!(to_fixed(1e20, 2), "100000000000000000000.00");
    assert_eq!(group_commas("-1234567.891"), "-1,234,567.891");
    assert_eq!(group_commas("12"), "12");
}

#[test]
fn to_hex_takes_two_s_complement_and_pads() {
    use bench_eval::fmt::*;
    let _rule = "str.hex";
    // A negative prints its two's complement at the type's width.
    assert_eq!(to_hex(-1, 8, false, 0), "ff");
    assert_eq!(to_hex(-1, 16, false, 0), "ffff");
    assert_eq!(to_hex(-1, 32, false, 0), "ffffffff");
    assert_eq!(to_hex(-1, 64, false, 0), "ffffffffffffffff");
    assert_eq!(to_hex(-2147483648, 32, true, 0), "80000000");
    // A value wider than the text needs is not cut: u64's largest prints sixteen digits.
    assert_eq!(to_hex(i128::from(u64::MAX), 64, false, 0), "ffffffffffffffff");
    // Padding adds zeros in front, to at least the width.
    assert_eq!(to_hex(255, 8, false, 4), "00ff");
    assert_eq!(to_hex(255, 8, true, 4), "00FF");
    assert_eq!(to_hex(255, 8, false, 2), "ff");
    assert_eq!(to_hex(0, 8, false, 3), "000");
}

// ---- [str.fixed]: 0 to 100 places, as toFixed ----
#[test]
fn a_hundred_places_print_the_exact_value_and_a_larger_n_is_not_run() {
    let _rule = "str.fixed";
    let text = common::show("fn main() -> String { let x = 0.1\nreturn \"{x:.100}\" }");
    // The exact value of the double nearest 0.1, then zeros, 100 places in all.
    let want = format!("0.{:0<100}", "1000000000000000055511151231257827021181583404541015625");
    assert_eq!(text, format!("\"{want}\""));
    // `.101` is refused by the checker, so there is nothing to run.
    let c = bench_check::check_source("bench 1\nfn main() -> String { let x = 0.1\nreturn \"{x:.101}\" }\n");
    assert!(!c.ok());
    assert!(matches!(
        bench_eval::Program::new(&c, bench_eval::Budget::default()),
        Err(bench_eval::RunError::NotChecked)
    ));
}

#[test]
fn a_cell_budget_smaller_than_the_places_traps_before_formatting() {
    let _rule = "str.fixed";
    let b = bench_eval::Budget {
        cells: 50,
        ..bench_eval::Budget::default()
    };
    assert_eq!(
        common::show_with("fn main() -> String { let x = 0.1\nreturn \"{x:.100}\" }", b),
        "trap:cells"
    );
}

// ---- [decide.int-pow]: the exact power, and overflow exactly when it does not fit ----

rt!(
    int_pow_zero_exponent_is_one_even_for_zero,
    "decide.int-pow",
    "fn main() -> (int, u8, u32, int) { let z: int = 0\nlet u: u8 = 0\nlet w: u32 = 0\nlet m: int = -7\nreturn (z ** 0, u ** 0, w ** 0, m ** 0) }",
    "(1, 1, 1, 1)"
);

rt!(
    int_pow_range_edges_of_every_type,
    "decide.int-pow",
    "fn main() -> (int, i16, u8, u16, u32) { let m: int = -2\nlet s: i16 = -2\nlet b: u8 = 2\nlet h: u16 = 2\nlet w: u32 = 3\nreturn (m ** 31, s ** 15, b ** 7, h ** 15, w ** 20) }",
    "(-2147483648, -32768, 128, 32768, 3486784401)"
);

#[test]
fn int_pow_one_past_the_edge_overflows_in_every_type() {
    let _rule: &str = "decide.int-pow";
    for (ty, exp) in [("int", 31), ("i16", 15), ("u8", 8), ("u16", 16), ("u32", 32)] {
        let src = format!("fn main() -> {ty} {{ let b: {ty} = 2\nreturn b ** {exp} }}");
        assert_eq!(common::show(&src), "trap:overflow", "{ty} 2 ** {exp}");
        let ok = format!("fn main() -> {ty} {{ let b: {ty} = 2\nreturn b ** {} }}", exp - 1);
        assert!(!common::show(&ok).starts_with("trap"), "{ty} 2 ** {}", exp - 1);
    }
}

rt!(
    int_pow_overflows_though_every_step_before_it_fits,
    "decide.int-pow",
    "fn main() -> u32 { let a: u32 = 65536\nreturn a ** 2 }",
    "trap:overflow"
);

rt!(
    int_pow_of_minus_one_alternates_for_a_huge_exponent,
    "decide.int-pow",
    "fn main() -> (int, int) { let m: int = -1\nlet e: int = 2147483647\nlet f: int = 2147483646\nreturn (m ** e, m ** f) }",
    "(-1, 1)"
);

rt!(
    int_pow_negative_exponent_is_its_own_trap_not_overflow,
    "decide.int-pow",
    "fn main() -> int { let b: int = 2147483647\nlet e: int = -1\nreturn b ** e }",
    "trap:negative-exponent"
);
