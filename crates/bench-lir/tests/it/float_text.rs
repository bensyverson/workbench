//! Float text on the LIR engine against bench-rt's own: `show` of an `f64` and an `f32` is
//! bench-rt's `fmt::js_f64` and `js_f32` digit for digit, `{<x>:.<n>}` and `{<x>:,}` are its
//! `to_fixed` and `group_commas`, and `toF64` is bench-eval's, over seeded
//! random values (every bit pattern, short and long decimals, exact ties between neighbors) and
//! the edge cases. The fast suite takes a fixed sample; the prerelease run a seeded one (12,000 of each); the release run a million.

use crate::run_common;

use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine, Outcome, Val};
use run_common::*;
use std::rc::Rc;
use wb_sweep::Sweep;

const HUGE: Budget = Budget {
    steps: u64::MAX / 2,
    depth: 100,
    cells: u64::MAX / 2,
};

const SRC: &str = "bench 1
fn show64(xs: [f64]) -> [String] { var out: [String] = []\nfor x in xs { out.push(\"{x}\") }\nreturn out }
fn show32(xs: [f32]) -> [String] { var out: [String] = []\nfor x in xs { out.push(\"{x}\") }\nreturn out }
fn parse(xs: [String]) -> [f64?] { var out: [f64?] = []\nfor x in xs { out.push(x.toF64()) }\nreturn out }
";

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// Every `stride`th exponent from `lo`, with `hi` and the `keep` ones.
fn exponents(lo: i32, hi: i32, keep: &[i32], stride: usize) -> Vec<i32> {
    let mut v: Vec<i32> = (lo..=hi).step_by(stride).collect();
    v.extend([hi].into_iter().chain(keep.iter().copied()));
    v.sort_unstable();
    v.dedup();
    v
}

fn edge_f64(stride: usize) -> Vec<f64> {
    let mut v = vec![
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.1,
        0.2,
        0.1 + 0.2,
        0.5,
        1.5,
        2.5,
        1e21,
        1e22,
        1e-6,
        1e-7,
        123456789012345680000.0,
        1.2345678901234567e20,
        9007199254740993.0,
        4.9e-324,
        5e-324,
        2.2250738585072014e-308,
        2.225073858507201e-308,
        1.7976931348623157e308,
        f64::MIN_POSITIVE,
        f64::EPSILON,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        100.0,
        1e100,
        1e-100,
        5e-324 * 3.0,
        8.41e21,
        2.0f64.powi(53),
        2.0f64.powi(-1022),
        2.0f64.powi(-1074),
        2.0f64.powi(1023),
    ];
    // The ends, and the two sides of the subnormal boundary, at any stride.
    for e in exponents(-1074, 1023, &[-1023, -1022], stride) {
        let p = 2.0f64.powi(e);
        for x in [
            p,
            f64::from_bits(p.to_bits() + 1),
            f64::from_bits(p.to_bits().saturating_sub(1)),
        ] {
            v.push(x);
        }
    }
    for e in exponents(-323, 308, &[], stride) {
        v.push(format!("1e{e}").parse().unwrap());
        v.push(format!("9.5e{e}").parse().unwrap());
    }
    v
}

fn edge_f32(stride: usize) -> Vec<f64> {
    let mut v: Vec<f64> = vec![
        0.0,
        1.0,
        0.1f32 as f64,
        16777216.0,
        16777217.0f32 as f64,
        f32::MAX as f64,
        f32::MIN_POSITIVE as f64,
        1e-45f32 as f64,
        3.4028235e38f32 as f64,
        1e10f32 as f64,
        f64::from(1.175_494_4e-38f32),
    ];
    for e in exponents(-149, 127, &[-127, -126], stride) {
        let p = 2.0f32.powi(e);
        for x in [
            p,
            f32::from_bits(p.to_bits() + 1),
            f32::from_bits(p.to_bits().saturating_sub(1)),
        ] {
            v.push(x as f64);
        }
    }
    v
}

fn run_strings(e: &mut LirEngine, entry: &str, xs: Vec<Val>) -> Vec<String> {
    let run = e.execute(entry, vec![Val::List(Rc::new(xs))], HUGE);
    match &run.result {
        Ok(Outcome::Value(Val::List(items))) => items.iter().map(|s| s.as_str().to_string()).collect(),
        other => panic!("{entry}: {other:?}"),
    }
}

fn setup() -> (bench_check::Checked, bench_ir::Program) {
    let c = bench_check::check_source(SRC);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = bench_ir::lower(&c, &["show64", "show32", "parse"]).expect("lowers");
    (c, p)
}

fn engine(p: &bench_ir::Program) -> LirEngine<'_> {
    LirEngine::new(p, &["show64", "show32", "parse"]).expect("compiles")
}

/// `stride` thins the edge values' exponents: 1 is every one.
fn show_checks(n: usize, seed: u64, stride: usize) {
    let (_c, p) = setup();
    let mut e = engine(&p);
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ seed);
    let mut f64s = edge_f64(stride);
    let mut f32s = edge_f32(stride);
    for i in 0..n {
        // Every bit pattern, and a number of a few digits scaled (the short ones are the usual).
        let x = match i % 3 {
            0 => f64::from_bits(rng.next()),
            1 => (rng.next() % 1_000_000) as f64 / 10f64.powi((rng.next() % 12) as i32),
            _ => (rng.next() as i64 % 1_000_000_000_000) as f64 * 10f64.powi((rng.next() % 40) as i32 - 20),
        };
        f64s.push(x);
        let y = match i % 3 {
            0 => f32::from_bits(rng.next() as u32),
            1 => (rng.next() % 100_000) as f32 / 10f32.powi((rng.next() % 8) as i32),
            _ => (rng.next() as i32 % 1_000_000) as f32 * 10f32.powi((rng.next() % 20) as i32 - 10),
        };
        f32s.push(f64::from(y));
    }
    for chunk in f64s.chunks(500) {
        let got = run_strings(&mut e, "show64", chunk.iter().map(|x| Val::F64(*x)).collect());
        for (x, g) in chunk.iter().zip(&got) {
            assert_eq!(*g, bench_rt::fmt::js_f64(*x), "f64 {x:e} ({:016x})", x.to_bits());
        }
    }
    for chunk in f32s.chunks(500) {
        let got = run_strings(&mut e, "show32", chunk.iter().map(|x| Val::F64(*x)).collect());
        for (x, g) in chunk.iter().zip(&got) {
            assert_eq!(
                *g,
                bench_rt::fmt::js_f32(*x),
                "f32 {x:e} ({:08x})",
                (*x as f32).to_bits()
            );
        }
    }
}

/// The exact decimal of `(2m + 1) * 2^-k` (the midpoint between two neighbors in [1, 2) when
/// `k = 53`): the digits of `(2m + 1) * 5^k` with the point `k` from the right.
fn midpoint(m: u64, k: u32) -> String {
    let mut digits: Vec<u8> = (2 * m + 1).to_string().bytes().map(|b| b - b'0').rev().collect();
    for _ in 0..k {
        let mut carry = 0;
        for d in &mut digits {
            let v = *d * 5 + carry;
            *d = v % 10;
            carry = v / 10;
        }
        while carry > 0 {
            digits.push(carry % 10);
            carry /= 10;
        }
    }
    let text: String = digits.iter().rev().map(|d| (b'0' + d) as char).collect();
    let k = k as usize;
    let text = format!("{}{text}", "0".repeat((k + 1).saturating_sub(text.len())));
    let (int, frac) = text.split_at(text.len() - k);
    format!("{int}.{frac}")
}

fn parse_strings(n: usize, seed: u64) -> Vec<String> {
    let mut rng = Rng(0xD1B5_4A32_D192_ED03 ^ seed);
    let mut v: Vec<String> = [
        "0",
        "-0",
        "1",
        "1.5",
        ".5",
        "1.",
        "-.5",
        "1.e3",
        ".e5",
        ".",
        "1e3",
        "1E-3",
        "inf",
        "-inf",
        "nan",
        "",
        "e5",
        "1e",
        "1e+",
        "+",
        "-",
        "--1",
        "1..2",
        "1.2.3",
        " 1",
        "1 ",
        "0x10",
        "1_0",
        "1e400",
        "-1e400",
        "1e-400",
        "4.9e-324",
        "2.4703282292062327e-324",
        "2.4703282292062328e-324",
        "2.2250738585072011e-308",
        "2.2250738585072012e-308",
        "1.7976931348623157e308",
        "1.7976931348623158e308",
        "1.7976931348623159e308",
        "9007199254740993",
        "9007199254740992.5",
        "1.00000000000000011102230246251565404236316680908203125",
        "1.00000000000000011102230246251565404236316680908203126",
        "0.000000000000000000000000000001",
        "00001.5000",
        "123456789012345678901234567890e-20",
        "5e-324",
        "2e-324",
        "3e-324",
        "1e23",
        "8.41e21",
        "+nan",
        "-nan",
        "Infinity",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for i in 0..n {
        let s = match i % 5 {
            // Digits, a point somewhere, an exponent.
            0 => {
                let digits = 1 + rng.next() % 30;
                let mut t: String = (0..digits).map(|_| (b'0' + (rng.next() % 10) as u8) as char).collect();
                if rng.next().is_multiple_of(2) {
                    let at = (rng.next() % (digits + 1)) as usize;
                    t.insert(at, '.');
                }
                if !rng.next().is_multiple_of(3) {
                    t += &format!("e{}", (rng.next() % 700) as i64 - 350);
                }
                if rng.next().is_multiple_of(4) {
                    t.insert(0, '-');
                }
                t
            }
            // The shortest text of a random float, and a long one of it.
            1 => format!("{:e}", f64::from_bits(rng.next())),
            2 => format!("{:.25e}", f64::from_bits(rng.next())),
            // The tie between two neighbors, and a hair above it.
            3 => {
                let m = rng.next() & ((1 << 52) - 1);
                midpoint(m, 53)
            }
            _ => {
                let m = rng.next() & ((1 << 52) - 1);
                format!("{}1", midpoint(m, 53))
            }
        };
        v.push(s);
    }
    v
}

fn parse_checks(n: usize, seed: u64) {
    let (c, p) = setup();
    let mut e = engine(&p);
    let texts = parse_strings(n, seed);
    for chunk in texts.chunks(500) {
        let args = vec![Val::List(Rc::new(chunk.iter().map(|s| Val::str(s)).collect()))];
        let run = e.execute("parse", args.clone(), HUGE);
        let want = tree(&c, "parse", args, HUGE);
        assert!(agree_n_value(&want, &run), "{chunk:?}");
    }
}

fn agree_n_value(a: &bench_rt::Execution, b: &bench_rt::Execution) -> bool {
    format!("{:?}", a.result) == format!("{:?}", b.result)
}

#[test]
fn show_of_floats_is_bench_rts_on_edge_cases_and_a_sample() {
    // Every sixth exponent: the far ones cost the most to print, and the prerelease test below prints every one.
    show_checks(1_500, 0, 6);
}

#[test]
fn to_f64_is_bench_evals_on_edge_cases_and_a_sample() {
    parse_checks(1_500, 0);
}

/// The prerelease run: every edge case and a seeded sample of 12,000 random values; `WB_SWEEP=full`
/// is a million of each. A new seed each run: see `wb-sweep`.
fn seeded(sweep: &Sweep) -> (usize, u64) {
    (
        sweep.count(12_000, 1_000_000),
        u64::from(sweep.seed()) | u64::from(sweep.seed()) << 32,
    )
}

#[test]
#[ignore = "prerelease"]
fn show_of_random_floats_is_bench_rts() {
    let sweep = Sweep::new();
    let (n, seed) = seeded(&sweep);
    show_checks(n, seed, 1);
}

#[test]
#[ignore = "prerelease"]
fn to_f64_of_random_texts_is_bench_evals() {
    let sweep = Sweep::new();
    let (n, seed) = seeded(&sweep);
    parse_checks(n, seed);
}

/// Every format a float takes: its spec, and the places it asks for.
const SPECS: [(&str, Option<usize>); 13] = [
    (".0", Some(0)),
    (".1", Some(1)),
    (".2", Some(2)),
    (".3", Some(3)),
    (".5", Some(5)),
    (".10", Some(10)),
    (".17", Some(17)),
    (".20", Some(20)),
    (".40", Some(40)),
    (".100", Some(100)),
    (",", None),
    (",.0", Some(0)),
    (",.2", Some(2)),
];

/// bench-rt's text of a float under a spec (`print` in bench-ir's `interp/prim.rs`).
fn fixed_want(x: f64, single: bool, spec: &str, places: Option<usize>) -> String {
    let text = match places {
        Some(n) => bench_rt::fmt::to_fixed(x, n),
        None if single => bench_rt::fmt::js_f32(x),
        None => bench_rt::fmt::js_f64(x),
    };
    if spec.starts_with(',') {
        bench_rt::fmt::group_commas(&text)
    } else {
        text
    }
}

/// Values where rounding is hard: exact ties at each place, carries through nines, the 1e21
/// switch, negatives that round to zero.
fn fixed_edges() -> Vec<f64> {
    let mut v = vec![
        -0.0,
        -0.0000001,
        -0.5,
        0.5,
        1.5,
        2.5,
        -2.5,
        0.125,
        0.375,
        1.005,
        1.005 - f64::EPSILON,
        9.995,
        99.995,
        999.9999999,
        0.05,
        0.0005,
        0.000049,
        1e20,
        1e21,
        -1e21,
        9.999999999999999e20,
        123456789.125,
        -1234567.0,
        1000.0,
        100.0,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        f64::MAX,
        f64::MIN_POSITIVE,
        5e-324,
        -5e-324,
        4503599627370495.5,
    ];
    for k in 0..60 {
        v.push(2f64.powi(-k));
        v.push(-(2f64.powi(-k)) * 5.0);
    }
    v
}

fn fixed_checks(n: usize, seed: u64) {
    let mut src = String::from("bench 1\n");
    let mut entries = Vec::new();
    for (i, (spec, _)) in SPECS.iter().enumerate() {
        for ty in ["f64", "f32"] {
            let name = format!("{ty}_{i}");
            src += &format!(
                "fn {name}(xs: [{ty}]) -> [String] {{ var out: [String] = []\nfor x in xs {{ out.push(\"{{x:{spec}}}\") }}\nreturn out }}\n"
            );
            entries.push(name);
        }
    }
    let c = bench_check::check_source(&src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let names: Vec<&str> = entries.iter().map(String::as_str).collect();
    let p = bench_ir::lower(&c, &names).expect("lowers");
    let mut e = LirEngine::new(&p, &names).expect("compiles");
    let mut rng = Rng(0xA076_1D64_78BD_642F ^ seed);
    let mut f64s = fixed_edges();
    let mut f32s: Vec<f64> = fixed_edges().iter().map(|x| f64::from(*x as f32)).collect();
    for i in 0..n {
        let x = match i % 4 {
            0 => f64::from_bits(rng.next()),
            1 => (rng.next() % 1_000_000) as f64 / 10f64.powi((rng.next() % 12) as i32),
            // A binary fraction: an exact tie at some place.
            2 => (rng.next() as i64 % 1_000_000) as f64 / f64::from(1u32 << (rng.next() % 24)),
            _ => (rng.next() as i64 % 1_000_000_000_000) as f64 * 10f64.powi((rng.next() % 40) as i32 - 20),
        };
        f64s.push(x);
        let y = match i % 4 {
            0 => f32::from_bits(rng.next() as u32),
            1 => (rng.next() % 100_000) as f32 / 10f32.powi((rng.next() % 8) as i32),
            2 => (rng.next() as i32 % 100_000) as f32 / (1u32 << (rng.next() % 16)) as f32,
            _ => (rng.next() as i32 % 1_000_000) as f32 * 10f32.powi((rng.next() % 20) as i32 - 10),
        };
        f32s.push(f64::from(y));
    }
    // The edge values go through every spec; the random ones are dealt among the specs, so
    // `n` counts values, not values times specs.
    let edges = fixed_edges().len();
    for (values, ty) in [(&f64s, "f64"), (&f32s, "f32")] {
        for (i, (spec, places)) in SPECS.iter().enumerate() {
            let mine: Vec<f64> = values[..edges]
                .iter()
                .chain(values[edges..].iter().skip(i).step_by(SPECS.len()))
                .copied()
                .collect();
            for chunk in mine.chunks(500) {
                let got = run_strings(
                    &mut e,
                    &format!("{ty}_{i}"),
                    chunk.iter().map(|x| Val::F64(*x)).collect(),
                );
                assert_eq!(got.len(), chunk.len());
                for (x, g) in chunk.iter().zip(&got) {
                    assert_eq!(
                        *g,
                        fixed_want(*x, ty == "f32", spec, *places),
                        "{ty} {x:e} ({:016x}) as {{x:{spec}}}",
                        x.to_bits()
                    );
                }
            }
        }
    }
}

#[test]
fn fixed_and_comma_formats_of_floats_are_bench_rts_on_edge_cases_and_a_sample() {
    fixed_checks(1_300, 0);
}

#[test]
#[ignore = "prerelease"]
fn fixed_and_comma_formats_of_random_floats_are_bench_rts() {
    let sweep = Sweep::new();
    let (n, seed) = seeded(&sweep);
    fixed_checks(n, seed);
}
