//! The guarded spellings' formulas, written out in Rust beside the GLSL the emitter prints and held
//! to bench-math over edge values: the text itself is not run here (no GPU, no validator), so this
//! pins what the guard means. Special values only; a driver's `pow` and `atan` are held to the
//! kit's tolerance by the browser parity script.

use bench_math as m;

fn same(a: f32, b: f32) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

fn values() -> Vec<f32> {
    let mut v = vec![
        0.0,
        -0.0,
        0.5,
        -0.5,
        1.5,
        -1.5,
        2.5,
        -2.5,
        0.499_999_97,
        2.500_000_2,
        8_388_607.5,
        1e10,
        -1e10,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        3.0,
        -3.0,
        2.0,
        -2.0,
        0.25,
    ];
    v.extend((-40..40).map(|k| k as f32 / 8.0));
    v
}

// float wb_round_half_up(float x) { float r = floor(x); return x - r >= 0.5 ? r + 1.0 : r; }
fn round_half_up(x: f32) -> f32 {
    let r = x.floor();
    if x - r >= 0.5 { r + 1.0 } else { r }
}

// float a = abs(x); float r = floor(a); float m = a - r >= 0.5 ? r + 1.0 : r; return x < 0.0 ? -m : m;
fn round_half_away(x: f32) -> f32 {
    let a = x.abs();
    let r = a.floor();
    let mm = if a - r >= 0.5 { r + 1.0 } else { r };
    if x < 0.0 { -mm } else { mm }
}

#[test]
fn the_round_half_guards_mean_what_bench_means() {
    for x in values() {
        let up = m::round_half_up(x as f64) as f32;
        // The sign of a zero result is JavaScript's (`Math.round(-0.4)` is -0); GLSL's floor cannot
        // see it, so only the value is held.
        assert!(
            same(round_half_up(x), up) || (round_half_up(x) == 0.0 && up == 0.0),
            "roundHalfUp({x}): {} vs {up}",
            round_half_up(x)
        );
        let away = m::round_half_away(x as f64) as f32;
        assert!(
            same(round_half_away(x), away) || (round_half_away(x) == 0.0 && away == 0.0),
            "roundHalfAway({x})"
        );
    }
}

// The classification of wb_pow: x == 0 and y == 0 first, then a negative base with a whole y.
fn pow_class(x: f32, y: f32) -> f32 {
    if y == 0.0 {
        return 1.0;
    }
    if x == 0.0 {
        return if y > 0.0 {
            0.0
        } else if y < 0.0 {
            f32::INFINITY
        } else {
            y
        };
    }
    if x < 0.0 {
        if y != y.floor() {
            return f32::NAN;
        }
        let mag = (-x).powf(y);
        return if y.rem_euclid(2.0) == 1.0 { -mag } else { mag };
    }
    x.powf(y)
}

#[test]
fn the_pow_guard_classifies_special_arguments_as_bench_does() {
    for x in values() {
        for y in values() {
            let want = m::pow(x as f64, y as f64) as f32;
            let got = pow_class(x, y);
            // Zero's sign aside, the class (NaN, infinity, zero, sign) matches; finite values to 1e-5.
            let ok = if want.is_nan() || got.is_nan() {
                want.is_nan() && got.is_nan()
            } else if want.is_infinite() || got.is_infinite() {
                want == got
                    || (want.is_infinite() && got.is_infinite() && want.is_sign_negative() == got.is_sign_negative())
            } else if want == 0.0 || got == 0.0 {
                want == 0.0 && got == 0.0
            } else {
                ((want - got) / want).abs() < 1e-5
            };
            // Known edges the guard does not claim: a base of -1 or 1 with an infinite exponent
            // (JavaScript's NaN and 1), a zero base with a negative exponent (its sign is the base zero's, which GLSL cannot see), and an overflow the driver's pow may flush differently.
            let edge = (x.abs() == 1.0 && y.is_infinite())
                || x.is_infinite()
                || y.is_infinite()
                || (x == 0.0 && y < 0.0)
                || (x == 1.0 && y.is_nan());
            assert!(ok || edge, "pow({x}, {y}): guard {got}, bench {want}");
        }
    }
}

// float wb_atan2(float y, float x) { return (x == 0.0 && y == 0.0) ? 0.0 : atan(y, x); }
#[test]
fn the_atan2_guard_gives_zero_where_glsl_is_undefined() {
    let guard = |y: f32, x: f32| if x == 0.0 && y == 0.0 { 0.0 } else { y.atan2(x) };
    for (y, x) in [(0.0f32, 0.0f32), (-0.0, 0.0), (0.0, -0.0)] {
        // JavaScript gives 0 for (0, 0) and pi for (0, -0); the guard keeps the value 0 only for
        // the undefined case, so the signed-zero rows are the edge it does not claim.
        let want = m::atan2(y as f64, x as f64) as f32;
        if x.is_sign_positive() && y.is_sign_positive() {
            assert_eq!(guard(y, x), want);
        }
    }
    for (y, x) in [(1.0f32, 2.0f32), (-1.0, 2.0), (3.0, -4.0), (0.0, 5.0)] {
        assert!((guard(y, x) - m::atan2(y as f64, x as f64) as f32).abs() < 1e-6);
    }
}

#[test]
fn the_sqrt_and_log_guards_give_ieee_results_for_the_undefined_inputs() {
    let sqrt = |x: f32| if x < 0.0 { f32::NAN } else { x.sqrt() };
    let log = |x: f32| {
        if x < 0.0 {
            f32::NAN
        } else if x == 0.0 {
            f32::NEG_INFINITY
        } else {
            x.ln()
        }
    };
    for x in values() {
        let (s, l) = (m::sqrt(x as f64) as f32, m::log(x as f64) as f32);
        assert!(same(sqrt(x), s) || ((sqrt(x) - s).abs() < 1e-6 * s.abs()), "sqrt({x})");
        assert!(
            same(log(x), l) || ((log(x) - l).abs() <= 1e-5 * l.abs().max(1.0)),
            "log({x}): {} vs {l}",
            log(x)
        );
    }
}

// float wb_asin(float x) { return abs(x) > 1.0 ? NAN : asin(x); }  (wb_acos alike)
// float wb_cbrt(float x) { return x == 0.0 ? x : sign(x) * pow(abs(x), 1.0 / 3.0); }
#[test]
fn the_cbrt_guard_keeps_sign_and_zero_and_is_close_to_benchs() {
    let guard = |x: f32| {
        if x == 0.0 {
            x
        } else {
            x.signum() * x.abs().powf(1.0 / 3.0)
        }
    };
    for x in [-27.0f32, -8.0, -0.5, -1e-3, 1e-3, 0.5, 1.0, 8.0, 27.0, 1e10, -1e-30] {
        let want = m::cbrt(x as f64) as f32;
        assert!(
            ((guard(x) - want) / want).abs() < 1e-5,
            "cbrt({x}): guard {}, bench {want}",
            guard(x)
        );
    }
    assert!(guard(-0.0).is_sign_negative() && guard(-0.0) == 0.0);
}

#[test]
fn the_asin_and_acos_guards_give_nan_outside_the_unit_interval() {
    let asin = |x: f32| if x.abs() > 1.0 { f32::NAN } else { x.asin() };
    let acos = |x: f32| if x.abs() > 1.0 { f32::NAN } else { x.acos() };
    for x in [1.0001f32, -1.5, 3.0, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(asin(x).is_nan() && m::asin(x as f64).is_nan(), "asin({x})");
        assert!(acos(x).is_nan() && m::acos(x as f64).is_nan(), "acos({x})");
    }
    for x in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
        assert!((asin(x) - m::asin(x as f64) as f32).abs() < 1e-6);
        assert!((acos(x) - m::acos(x as f64) as f32).abs() < 1e-6);
    }
}
