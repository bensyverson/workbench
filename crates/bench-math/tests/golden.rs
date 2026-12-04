//! Bit-for-bit comparison with the exact oracle (`scripts/parity/math-oracle/`:
//! V8's fdlibm, compiled without fused multiply-add). Each line of
//! `tests/golden/<fn>.txt` is the arguments then the result, as hex u64 words.
//! Every NaN compares equal to every NaN. V8 itself is a separate cross-check
//! (`node scripts/parity/math-goldens.mjs --v8-check`), not part of this gate.

use bench_math as m;

fn canon(bits: u64) -> u64 {
    if f64::from_bits(bits).is_nan() {
        0x7ff8_0000_0000_0000
    } else {
        bits
    }
}

fn check(name: &str, text: &str, f: &dyn Fn(&[f64]) -> f64) {
    let (mut bad, mut n) = (0, 0);
    let mut first = String::new();
    for line in text.lines() {
        let mut w: Vec<u64> = line
            .split(' ')
            .map(|h| u64::from_str_radix(h, 16).expect("hex word"))
            .collect();
        let want = w.pop().unwrap();
        let args: Vec<f64> = w.iter().map(|&b| f64::from_bits(b)).collect();
        let got = f(&args).to_bits();
        n += 1;
        if canon(got) != canon(want) {
            bad += 1;
            if first.is_empty() {
                first = format!("{name}({w:x?}) want {want:016x} got {got:016x}");
            }
        }
    }
    assert!(n > 0, "{name}: empty golden file");
    assert_eq!(bad, 0, "{name}: {bad} of {n} cases differ; first: {first}");
}

macro_rules! golden {
    ($test:ident, $file:literal, $f:expr) => {
        #[test]
        fn $test() {
            check($file, include_str!(concat!("golden/", $file, ".txt")), &$f);
        }
    };
}

golden!(sin, "sin", |a| m::sin(a[0]));
golden!(cos, "cos", |a| m::cos(a[0]));
golden!(tan, "tan", |a| m::tan(a[0]));
golden!(asin, "asin", |a| m::asin(a[0]));
golden!(acos, "acos", |a| m::acos(a[0]));
golden!(atan, "atan", |a| m::atan(a[0]));
golden!(exp, "exp", |a| m::exp(a[0]));
golden!(log, "log", |a| m::log(a[0]));
golden!(log2, "log2", |a| m::log2(a[0]));
golden!(log10, "log10", |a| m::log10(a[0]));
golden!(cbrt, "cbrt", |a| m::cbrt(a[0]));
golden!(sqrt, "sqrt", |a| m::sqrt(a[0]));
golden!(floor, "floor", |a| m::floor(a[0]));
golden!(ceil, "ceil", |a| m::ceil(a[0]));
golden!(trunc, "trunc", |a| m::trunc(a[0]));
golden!(round_half_up, "round", |a| m::round_half_up(a[0]));
golden!(sign, "sign", |a| m::sign(a[0]));
golden!(abs, "abs", |a| m::abs(a[0]));
golden!(atan2, "atan2", |a| m::atan2(a[0], a[1]));
golden!(pow, "pow", |a| m::pow(a[0], a[1]));
golden!(hypot, "hypot", |a| m::hypot(a[0], a[1]));
golden!(min, "min", |a| m::min(a[0], a[1]));
golden!(max, "max", |a| m::max(a[0], a[1]));
golden!(hypot3, "hypot3", |a| m::hypot3(a[0], a[1], a[2]));

// The functions V8 has no equivalent for, checked against their stated rules.

fn bits(x: f64) -> u64 {
    x.to_bits()
}

#[test]
fn round_half_away_follows_the_spec() {
    let cases = [
        (2.5, 3.0),
        (-2.5, -3.0),
        (0.5, 1.0),
        (-0.5, -1.0),
        (1.5, 2.0),
        (-1.5, -2.0),
        (2.4, 2.0),
        (-2.4, -2.0),
        (0.49999999999999994, 0.0),
        (-0.49999999999999994, -0.0),
        (4503599627370495.5, 4503599627370496.0),
        (1e300, 1e300),
        (-0.0, -0.0),
        (0.0, 0.0),
        (f64::INFINITY, f64::INFINITY),
        (f64::NEG_INFINITY, f64::NEG_INFINITY),
    ];
    for (x, want) in cases {
        assert_eq!(bits(m::round_half_away(x)), bits(want), "round_half_away({x})");
    }
    assert!(m::round_half_away(f64::NAN).is_nan());
}

#[test]
fn round_half_even_follows_the_spec() {
    let cases = [
        (2.5, 2.0),
        (3.5, 4.0),
        (-2.5, -2.0),
        (-3.5, -4.0),
        (0.5, 0.0),
        (-0.5, -0.0),
        (1.5, 2.0),
        (2.4, 2.0),
        (2.6, 3.0),
        (-2.6, -3.0),
        (0.49999999999999994, 0.0),
        (-0.2, -0.0),
        (4503599627370495.5, 4503599627370496.0),
        (1e300, 1e300),
        (-0.0, -0.0),
        (f64::INFINITY, f64::INFINITY),
    ];
    for (x, want) in cases {
        assert_eq!(bits(m::round_half_even(x)), bits(want), "round_half_even({x})");
    }
    assert!(m::round_half_even(f64::NAN).is_nan());
}

#[test]
fn round_half_up_names_its_halves() {
    assert_eq!(m::round_half_up(-2.5), -2.0);
    assert_eq!(m::round_half_up(2.5), 3.0);
    assert_eq!(bits(m::round_half_up(-0.3)), bits(-0.0));
}

#[test]
fn hypot_n_agrees_with_the_fixed_arities() {
    assert_eq!(m::hypot_n(&[]), 0.0);
    assert_eq!(m::hypot_n(&[-3.0]), 3.0);
    assert_eq!(bits(m::hypot_n(&[3.0, 4.0])), bits(m::hypot(3.0, 4.0)));
    assert_eq!(bits(m::hypot_n(&[1.0, 2.0, 3.0])), bits(m::hypot3(1.0, 2.0, 3.0)));
    assert_eq!(m::hypot_n(&[1.0, 2.0, 2.0, 4.0]), 5.0);
    assert_eq!(m::hypot_n(&[f64::NAN, f64::INFINITY, 1.0, 2.0]), f64::INFINITY);
    assert!(m::hypot_n(&[f64::NAN, 1.0, 2.0, 3.0]).is_nan());
    assert_eq!(m::hypot_n(&[0.0, -0.0, 0.0, 0.0]), 0.0);
}
