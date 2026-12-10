//! `i64` and `u64` on the compiled engine: values, traps and counts must be bench-eval's, and the
//! program must run compiled (`crates/bench-lir/tests/it/int64.rs` holds the same cases, with the
//! values the language rules give, for the tree, IR and LIR).

use crate::common::ask;

fn compiled(src: &str) {
    let got = ask(src, "main", "");
    assert!(got.starts_with("ok compiled"), "{src}\n{got}");
}

#[test]
fn arithmetic_comparison_and_show_agree_with_bench_eval() {
    for src in [
        "bench 1\nfn main() -> i64 { let a: i64 = 9007199254740993\nreturn a * 1000 + 7 }",
        "bench 1\nfn main() -> i64 { let a: i64 = -9000000000000000000\nreturn a / 7 + a % 7 }",
        "bench 1\nfn main() -> i64 { let a: i64 = 9223372036854775807\nreturn (a +% 1) + (a *% 3) + (a +| 5) }",
        "bench 1\nfn main() -> i64 { let a: i64 = -8\nreturn (a >> 1) + (1 << 62) + ~a }",
        "bench 1\nfn main() -> i64 { let a: i64 = 3\nreturn a ** 39 }",
        "bench 1\nfn main() -> String { let a: u64 = 18446744073709551615\nreturn \"{a} {a +% 1} {a / 3} {a % 10} {a >> 60} {~a} {a & 255}\" }",
        "bench 1\nfn main() -> bool { let a: u64 = 18446744073709551615\nlet b: u64 = 5\nreturn a > b && b < a && a != b && max(a, b) == a && min(a, b) == b }",
        "bench 1\nfn main() -> String { let a: u64 = 10\nreturn \"{a ** 19} {u64(3) -| 5} {a *% 18446744073709551615}\" }",
        "bench 1\nfn main() -> i64 { let xs: [i64] = [3000000000, 4000000000, -1]\nvar s: i64 = 0\nfor x in xs { s += x }\nreturn s }",
        "bench 1\nfn main() -> int { var m: [u64: int] = [1: 2]\nm[18446744073709551615] = 1\nm[18446744073709551615] = 3\nreturn m.count * 10 + (m[18446744073709551615] ?? 0) }",
        "bench 1\nfn main() -> String { let a: u64 = 18446744073709551615\nlet b: i64 = 9007199254740993\nreturn \"{a:.2} {b:.1}\" }",
        "bench 1\nfn main() -> String { let a: u64 = 18446744073709551615\nlet b: i64 = -9223372036854775808\nlet x = match a {\n  9223372036854775808 => \"hi\"\n  18446744073709551615 => \"max\"\n  _ => \"other\"\n}\nlet y = match b {\n  -9223372036854775808 => \"min\"\n  _ => \"other\"\n}\nreturn \"{x} {y}\" }",
        "bench 1\nrecord P { at: i64, size: u64 }\nfn main() -> bool { let a = P(at: 1700000000000, size: 18446744073709551615)\nlet b = P(at: 1700000000000, size: 18446744073709551615)\nreturn a == b }",
    ] {
        compiled(src);
    }
}

#[test]
fn traps_agree_with_bench_eval() {
    for src in [
        "bench 1\nfn main() -> i64 { let a: i64 = 4611686018427387904\nreturn a * 2 }",
        "bench 1\nfn main() -> i64 { var a: i64 = 9223372036854775807\na += 1\nreturn a }",
        "bench 1\nfn main() -> i64 { let a: i64 = -9223372036854775808\nreturn a / -1 }",
        "bench 1\nfn main() -> i64 { let a: i64 = -9223372036854775808\nreturn abs(a) }",
        "bench 1\nfn main() -> i64 { let a: i64 = 7\nreturn a / (a - 7) }",
        "bench 1\nfn main() -> i64 { let a: i64 = 3\nreturn a ** 40 }",
        "bench 1\nfn main() -> u64 { let a: u64 = 18446744073709551615\nreturn a + 1 }",
        "bench 1\nfn main() -> u64 { let a: u64 = 5\nreturn a - 6 }",
        "bench 1\nfn main() -> u64 { let a: u64 = 18446744073709551615\nreturn a * a }",
        "bench 1\nfn main() -> u64 { let a: u64 = 10\nreturn a ** 20 }",
    ] {
        compiled(src);
    }
}

#[test]
fn conversions_agree_with_bench_eval() {
    for src in [
        "bench 1\nfn main() -> String { let a: int = -7\nlet b: u32 = 4000000000\nreturn \"{i64(a)} {u64(b)} {i64(b)}\" }",
        "bench 1\nfn main() -> int { let a: i64 = 3000000000\nreturn int(a) }",
        "bench 1\nfn main() -> u64 { let a: i64 = -1\nreturn u64(a) }",
        "bench 1\nfn main() -> i64 { let a: u64 = 9223372036854775808\nreturn i64(a) }",
        "bench 1\nfn main() -> f64 { let a: i64 = 9007199254740992\nreturn f64(a) }",
        "bench 1\nfn main() -> f64 { let a: i64 = 9007199254740993\nreturn f64(a) }",
        "bench 1\nfn main() -> f64 { let a: u64 = 18446744073709551615\nreturn f64(a) }",
        "bench 1\nfn main() -> f64 { let a: i64 = 9223372036854775807\nreturn f64(a) }",
        "bench 1\nfn main() -> f64 { let a: i64 = 9007199254740995\nreturn f64RoundHalfEven(a) }",
        "bench 1\nfn main() -> f64 { let a: u64 = 18446744073709551615\nreturn f64RoundHalfEven(a) }",
        "bench 1\nfn main() -> i64 { let x: f64 = 1000000000000000000.0\nreturn i64(x) }",
        "bench 1\nfn main() -> i64 { let x: f64 = 9223372036854775808.0\nreturn i64(x) }",
        "bench 1\nfn main() -> String { let x: f64 = 18000000000000000000.0\nreturn \"{u64(x)}\" }",
        "bench 1\nfn main() -> u64 { let x: f64 = -1.0\nreturn u64(x) }",
    ] {
        compiled(src);
    }
}
