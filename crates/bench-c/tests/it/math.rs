//! bench_math.c against the goldens of crates/bench-math/tests/golden, bit for bit, under every
//! optimization level and compiler a machine has. The functions with no golden file (the two other
//! roundings, fmod) are held to bench-math's Rust on a generated sample written in the same format.

use crate::cc::{self, Cc};
use std::path::Path;
use std::process::Command;

const GOLDEN_FNS: &[&str] = &[
    "sin", "cos", "tan", "asin", "acos", "cbrt", "exp", "log", "sign", "round", "atan2", "pow", "hypot", "hypot3",
];
const GENERATED_FNS: &[&str] = &["round_away", "round_even", "fmod"];

fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Edge values, halves around random integers, and random bit patterns.
fn samples(n: usize) -> Vec<f64> {
    let mut v: Vec<f64> = vec![
        0.0,
        -0.0,
        0.5,
        -0.5,
        1.5,
        -1.5,
        2.5,
        -2.5,
        0.49999999999999994,
        -0.49999999999999994,
        4503599627370495.5,
        4503599627370496.0,
        1e300,
        -1e300,
        f64::MIN_POSITIVE,
        5e-324,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        7.0,
        -7.0,
        3.0,
    ];
    let mut s = 0x1234_5678_9abc_def0u64;
    for _ in 0..n {
        let r = splitmix(&mut s);
        v.push(match r % 4 {
            0 => f64::from_bits(splitmix(&mut s)),
            1 => ((splitmix(&mut s) % 2001) as f64 - 1000.0) / 2.0,
            2 => ((splitmix(&mut s) % 200_001) as f64 - 100_000.0) / 1000.0,
            _ => (splitmix(&mut s) as i64 as f64) / 1e6,
        });
    }
    v
}

fn write_generated(dir: &Path) {
    use bench_math as m;
    let mut s = 7u64;
    let xs = samples(2000);
    let line = |args: &[f64], r: f64| {
        let mut l = String::new();
        for a in args {
            l.push_str(&format!("{:016x} ", a.to_bits()));
        }
        l.push_str(&format!("{:016x}\n", r.to_bits()));
        l
    };
    let (mut away, mut even, mut fm) = (String::new(), String::new(), String::new());
    for &x in &xs {
        away.push_str(&line(&[x], m::round_half_away(x)));
        even.push_str(&line(&[x], m::round_half_even(x)));
        let y = xs[(splitmix(&mut s) % xs.len() as u64) as usize];
        fm.push_str(&line(&[x, y], x % y));
    }
    std::fs::write(dir.join("round_away.txt"), away).unwrap();
    std::fs::write(dir.join("round_even.txt"), even).unwrap();
    std::fs::write(dir.join("fmod.txt"), fm).unwrap();
}

fn run_with(cc: &Cc, opt: &[&str]) {
    let dir = cc::scratch("math");
    let exe = dir.join("math_check");
    let c = cc::c_dir();
    let check = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/math_check.c");
    cc::compile(cc, &[&check, &c.join("bench_math.c")], &exe, opt)
        .unwrap_or_else(|e| panic!("{} {opt:?}: bench_math.c does not compile cleanly:\n{e}", cc.name));
    write_generated(&dir);
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bench-math/tests/golden");
    for (d, names) in [(golden.as_path(), GOLDEN_FNS), (dir.as_path(), GENERATED_FNS)] {
        let out = cc::run_limited(Command::new(&exe).arg(d).args(names), None, cc::run_limit()).unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success(),
            "{} {opt:?}: some case differs\n{text}{}",
            cc.name,
            String::from_utf8_lossy(&out.stderr)
        );
        for l in text.lines() {
            let w: Vec<&str> = l.split(' ').collect();
            assert!(
                w[1].parse::<u32>().unwrap() >= 2000,
                "{} {opt:?}: too few cases: {l}",
                cc.name
            );
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

fn every_compiler(opt: &[&str]) {
    let ccs = cc::compilers();
    assert!(!ccs.is_empty(), "no C compiler (clang or gcc) on PATH");
    cc::gcc_missing_note();
    for c in &ccs {
        run_with(c, opt);
    }
}

#[test]
fn every_golden_case_is_bit_exact_at_o0() {
    every_compiler(&["-O0"]);
}

#[test]
fn every_golden_case_is_bit_exact_at_o1() {
    every_compiler(&["-O1"]);
}

#[test]
fn every_golden_case_is_bit_exact_at_o2() {
    every_compiler(&["-O2"]);
}

/// The negative control: the test can fail. With contraction on, sin, cos, exp, hypot3 and the others
/// give other bits on a machine whose compiler fuses (clang on arm64); on one that cannot fuse (x86-64
/// without FMA), nothing changes and the check says so instead of failing.
#[test]
fn contraction_would_break_the_goldens_where_the_compiler_can_fuse() {
    let Some(cc) = cc::compilers().into_iter().find(|c| c.name == "clang") else {
        return;
    };
    let dir = cc::scratch("math-fp");
    let exe = dir.join("math_check");
    let check = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/math_check.c");
    let src = cc::c_dir().join("bench_math.c");
    let built = Command::new(cc.exe)
        .args(["-std=c11", "-O2", "-ffp-contract=fast", "-I"])
        .arg(cc::c_dir())
        .arg("-o")
        .arg(&exe)
        .arg(&check)
        .arg(&src)
        .arg("-lm")
        .output()
        .unwrap();
    assert!(built.status.success());
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bench-math/tests/golden");
    let out = Command::new(&exe).arg(&golden).args(GOLDEN_FNS).output().unwrap();
    let fused = cfg!(target_arch = "aarch64");
    if fused {
        assert!(
            !out.status.success(),
            "-ffp-contract=fast changed no bits on arm64: the check cannot fail"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// C's own undefined behavior (a signed left shift that overflows, a signed overflow, a bad float cast, a
/// stray access) is not caught by comparing bits: an optimizer may use it. clang's sanitizers catch it.
#[test]
fn every_golden_case_runs_free_of_undefined_behavior() {
    if cc::compilers().iter().any(|c| c.name == "clang") {
        run_with(
            &cc::compilers()[0],
            &[
                "-O1",
                "-fsanitize=undefined,float-cast-overflow,address",
                "-fno-sanitize-recover=all",
            ],
        );
    }
}

/// Random inputs (edge values, halves, random bit patterns, tiny and huge exponents) for all seventeen
/// functions, the expected bits from bench-math's Rust: the goldens are sampled from V8's own tests and a
/// branch they miss would pass them.
#[test]
fn random_inputs_give_bench_maths_bits_at_o2() {
    use bench_math as m;
    let cc = cc::compilers().remove(0);
    let dir = cc::scratch("math-fuzz");
    let exe = dir.join("math_check");
    let check = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/math_check.c");
    cc::compile(&cc, &[&check, &cc::c_dir().join("bench_math.c")], &exe, &["-O2"]).unwrap();
    let mut s = 99u64;
    let xs = samples(30_000);
    let pick = |s: &mut u64| xs[(splitmix(s) % xs.len() as u64) as usize];
    let bits = |v: f64| format!("{:016x} ", v.to_bits());
    let mut files: Vec<(&str, String)> = Vec::new();
    type F1 = fn(f64) -> f64;
    type F2 = fn(f64, f64) -> f64;
    let ones: [(&str, F1); 12] = [
        ("sin", m::sin),
        ("cos", m::cos),
        ("tan", m::tan),
        ("asin", m::asin),
        ("acos", m::acos),
        ("cbrt", m::cbrt),
        ("exp", m::exp),
        ("log", m::log),
        ("sign", m::sign),
        ("round", m::round_half_up),
        ("round_away", m::round_half_away),
        ("round_even", m::round_half_even),
    ];
    for (name, f) in ones {
        let mut t = String::new();
        for &x in &xs {
            t.push_str(&format!("{}{}\n", bits(x), bits(f(x)).trim_end()));
        }
        files.push((name, t));
    }
    let twos: [(&str, F2); 4] = [
        ("atan2", m::atan2),
        ("pow", m::pow),
        ("hypot", m::hypot),
        ("fmod", |a, b| a % b),
    ];
    for (name, f) in twos {
        let mut t = String::new();
        for &x in &xs {
            let y = pick(&mut s);
            t.push_str(&format!("{}{}{}\n", bits(x), bits(y), bits(f(x, y)).trim_end()));
        }
        files.push((name, t));
    }
    let mut t = String::new();
    for &x in &xs {
        let (y, z) = (pick(&mut s), pick(&mut s));
        t.push_str(&format!(
            "{}{}{}{}\n",
            bits(x),
            bits(y),
            bits(z),
            bits(m::hypot3(x, y, z)).trim_end()
        ));
    }
    files.push(("hypot3", t));
    let names: Vec<&str> = files.iter().map(|(n, _)| *n).collect();
    for (n, t) in &files {
        std::fs::write(dir.join(format!("{n}.txt")), t).unwrap();
    }
    let out = Command::new(&exe).arg(&dir).args(&names).output().unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A user who builds the exported C without `-ffp-contract=off` (clang's default fuses within an
/// expression, and bench_math.c is full of `a * b + c`) must still get bench-math's bits.
#[test]
fn bench_math_c_keeps_its_bits_when_the_compiler_is_told_to_contract() {
    if cc::compilers().iter().any(|c| c.name == "clang") {
        // clang's own default; an explicit `-ffp-contract=fast` (or -Ofast) overrides the pragma, and is the
        // builder's to keep out
        run_with(&cc::compilers()[0], &["-O2", "-ffp-contract=on"]);
    }
}
