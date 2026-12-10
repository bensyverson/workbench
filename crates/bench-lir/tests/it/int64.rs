//! `i64` and `u64` (`[types.table]`, `[num.convert]`): arithmetic, the overflow and conversion
//! traps, the exactness rule of `f64(<i64>)`, collections and the entry's arguments give the same
//! values, traps and counts on the tree walker, the IR interpreter and the LIR interpreter, each
//! checked against the value the language rules give. The compiled wasm engine's half is
//! `crates/bench-wasmi/tests/it/int64.rs`.

use crate::lir_common::*;
use crate::run_common::*;
use bench_rt::{Budget, Val};

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

/// Each case: a `main` returning `String` or a number, and what it shows (`value <show>` or
/// `trap <code>`).
const CASES: &[(&str, &str)] = &[
    // i64 arithmetic past 32 and 53 bits
    (
        "fn main() -> i64 { let a: i64 = 9007199254740993\nreturn a * 1000 + 7 }",
        "value 9007199254740993007",
    ),
    (
        "fn main() -> i64 { let a: i64 = -9223372036854775808\nreturn a }",
        "value -9223372036854775808",
    ),
    (
        "fn main() -> i64 { let a: i64 = 4611686018427387904\nreturn a * -2 }",
        "value -9223372036854775808",
    ),
    (
        "fn main() -> i64 { let a: i64 = 4611686018427387904\nreturn a * 2 }",
        "trap overflow",
    ),
    (
        "fn main() -> i64 { var a: i64 = 9223372036854775807\na += 1\nreturn a }",
        "trap overflow",
    ),
    (
        "fn main() -> i64 { let a: i64 = -9223372036854775808\nreturn a - 1 }",
        "trap overflow",
    ),
    (
        "fn main() -> i64 { let a: i64 = -9223372036854775808\nreturn -a }",
        "trap overflow",
    ),
    (
        "fn main() -> i64 { let a: i64 = -9223372036854775808\nreturn abs(a) }",
        "trap overflow",
    ),
    (
        "fn main() -> i64 { let a: i64 = -9223372036854775808\nreturn a / -1 }",
        "trap overflow",
    ),
    (
        "fn main() -> i64 { let a: i64 = 7\nreturn a / (a - 7) }",
        "trap division-by-zero",
    ),
    (
        "fn main() -> i64 { let a: i64 = -9000000000000000000\nreturn a / 7 }",
        "value -1285714285714285714",
    ),
    (
        "fn main() -> i64 { let a: i64 = -9000000000000000000\nreturn a % 7 }",
        "value -2",
    ),
    (
        "fn main() -> i64 { let a: i64 = 9223372036854775807\nreturn a +% 1 }",
        "value -9223372036854775808",
    ),
    (
        "fn main() -> i64 { let a: i64 = 9223372036854775807\nreturn a *% 3 }",
        "value 9223372036854775805",
    ),
    (
        "fn main() -> i64 { let a: i64 = 9223372036854775807\nreturn a +| 5 }",
        "value 9223372036854775807",
    ),
    (
        "fn main() -> i64 { let a: i64 = -9223372036854775807\nreturn a -| 5 }",
        "value -9223372036854775808",
    ),
    ("fn main() -> i64 { let a: i64 = -8\nreturn a >> 1 }", "value -4"),
    (
        "fn main() -> i64 { let a: i64 = 1\nreturn a << 62 }",
        "value 4611686018427387904",
    ),
    ("fn main() -> i64 { let a: i64 = 5\nreturn ~a }", "value -6"),
    (
        "fn main() -> i64 { let a: i64 = 3\nreturn a ** 39 }",
        "value 4052555153018976267",
    ),
    ("fn main() -> i64 { let a: i64 = 3\nreturn a ** 40 }", "trap overflow"),
    (
        "fn main() -> i64 { let a: i64 = 3\nlet e: i64 = -1\nreturn a ** e }",
        "trap negative-exponent",
    ),
    (
        "fn main() -> bool { let a: i64 = 9007199254740993\nlet b: i64 = 9007199254740992\nreturn a > b && a != b && b < a }",
        "value true",
    ),
    (
        "fn main() -> i64 { let a: i64 = -5000000000\nlet b: i64 = 5000000000\nreturn min(a, b) + max(a, b) + abs(a) }",
        "value 5000000000",
    ),
    // u64: the high bit is a value, not a sign
    (
        "fn main() -> String { let a: u64 = 18446744073709551615\nreturn \"{a}\" }",
        "18446744073709551615",
    ),
    (
        "fn main() -> u64 { let a: u64 = 18446744073709551615\nreturn a + 1 }",
        "trap overflow",
    ),
    (
        "fn main() -> String { let a: u64 = 18446744073709551615\nreturn \"{a +% 1}\" }",
        "\"0\"",
    ),
    (
        "fn main() -> String { let a: u64 = 18446744073709551615\nreturn \"{a / 3}\" }",
        "6148914691236517205",
    ),
    (
        "fn main() -> String { let a: u64 = 18446744073709551615\nreturn \"{a % 10}\" }",
        "\"5\"",
    ),
    (
        "fn main() -> String { let a: u64 = 18446744073709551615\nreturn \"{a >> 1} {a >> 60}\" }",
        "9223372036854775807 15",
    ),
    (
        "fn main() -> String { let a: u64 = 1\nreturn \"{a << 63}\" }",
        "9223372036854775808",
    ),
    (
        "fn main() -> String { let a: u64 = 18446744073709551615\nreturn \"{~a} {a & 255} {a ^ 1}\" }",
        "0 255 18446744073709551614",
    ),
    (
        "fn main() -> bool { let a: u64 = 18446744073709551615\nlet b: u64 = 5\nreturn a > b && b < a && a != b && max(a, b) == a && min(a, b) == b }",
        "value true",
    ),
    ("fn main() -> u64 { let a: u64 = 5\nreturn a - 6 }", "trap overflow"),
    ("fn main() -> u64 { let a: u64 = 5\nreturn -a }", "trap overflow"),
    (
        "fn main() -> u64 { let a: u64 = 18446744073709551615\nreturn a * a }",
        "trap overflow",
    ),
    (
        "fn main() -> u64 { let a: u64 = 6000000000\nreturn a * 3000000000 }",
        "value -446744073709551616",
    ),
    (
        "fn main() -> String { let a: u64 = 10\nreturn \"{a ** 19}\" }",
        "10000000000000000000",
    ),
    ("fn main() -> u64 { let a: u64 = 10\nreturn a ** 20 }", "trap overflow"),
    (
        "fn main() -> String { let a: u64 = 18446744073709551615\nreturn \"{a *% 3} {a -% 18446744073709551615}\" }",
        "18446744073709551613 0",
    ),
    (
        "fn main() -> String { let a: u64 = 18446744073709551610\nreturn \"{a +| 100} {u64(3) -| 5}\" }",
        "18446744073709551615 0",
    ),
    // conversions
    (
        "fn main() -> String { let a: int = -7\nlet b: u32 = 4000000000\nreturn \"{i64(a)} {u64(b)} {i64(b)}\" }",
        "-7 4000000000 4000000000",
    ),
    (
        "fn main() -> int { let a: i64 = 3000000000\nreturn int(a) }",
        "trap conversion",
    ),
    (
        "fn main() -> int { let a: i64 = -2147483648\nreturn int(a) }",
        "value -2147483648",
    ),
    (
        "fn main() -> u32 { let a: u64 = 4294967296\nreturn u32(a) }",
        "trap conversion",
    ),
    ("fn main() -> u64 { let a: i64 = -1\nreturn u64(a) }", "trap conversion"),
    (
        "fn main() -> i64 { let a: u64 = 9223372036854775808\nreturn i64(a) }",
        "trap conversion",
    ),
    (
        "fn main() -> String { let a: u64 = 9223372036854775807\nlet b: i64 = 5\nreturn \"{i64(a)} {u64(b)}\" }",
        "9223372036854775807 5",
    ),
    (
        "fn main() -> f64 { let a: i64 = 9007199254740992\nreturn f64(a) }",
        "value 9007199254740992",
    ),
    (
        "fn main() -> f64 { let a: i64 = 9007199254740993\nreturn f64(a) }",
        "trap conversion",
    ),
    ("fn main() -> f64 { let a: i64 = -42\nreturn f64(a) }", "value -42"),
    (
        "fn main() -> f64 { let a: i64 = 9223372036854775807\nreturn f64(a) }",
        "trap conversion",
    ),
    (
        "fn main() -> f64 { let a: u64 = 18446744073709551615\nreturn f64(a) }",
        "trap conversion",
    ),
    (
        "fn main() -> f64 { let a: u64 = 9223372036854775808\nreturn f64(a) }",
        "value 9223372036854776000",
    ),
    (
        "fn main() -> f64 { let a: i64 = 9007199254740993\nreturn f64RoundHalfEven(a) }",
        "value 9007199254740992",
    ),
    (
        "fn main() -> f64 { let a: i64 = 9007199254740995\nreturn f64RoundHalfEven(a) }",
        "value 9007199254740996",
    ),
    (
        "fn main() -> f64 { let a: i64 = -9007199254740995\nreturn f64RoundHalfEven(a) }",
        "value -9007199254740996",
    ),
    (
        "fn main() -> f64 { let a: u64 = 18446744073709551615\nreturn f64RoundHalfEven(a) }",
        "value 18446744073709552000",
    ),
    (
        "fn main() -> i64 { let x: f64 = 1000000000000000000.0\nreturn i64(x) }",
        "value 1000000000000000000",
    ),
    (
        "fn main() -> i64 { let x: f64 = 9223372036854775808.0\nreturn i64(x) }",
        "trap conversion",
    ),
    (
        "fn main() -> i64 { let x: f64 = -9223372036854775808.0\nreturn i64(x) }",
        "value -9223372036854775808",
    ),
    (
        "fn main() -> String { let x: f64 = 18000000000000000000.0\nreturn \"{u64(x)}\" }",
        "18000000000000000000",
    ),
    (
        "fn main() -> u64 { let x: f64 = 18446744073709551616.0\nreturn u64(x) }",
        "trap conversion",
    ),
    (
        "fn main() -> u64 { let x: f64 = -1.0\nreturn u64(x) }",
        "trap conversion",
    ),
    (
        "fn main() -> i64 { let x: f64 = 2.5\nreturn i64(x) }",
        "trap conversion",
    ),
    // collections, records and equality
    (
        "fn main() -> i64 { let xs: [i64] = [3000000000, 4000000000, -1]\nvar s: i64 = 0\nfor x in xs { s += x }\nreturn s }",
        "value 6999999999",
    ),
    (
        "record P { at: i64, size: u64 }\nfn main() -> bool { let a = P(at: 1700000000000, size: 18446744073709551615)\nlet b = P(at: 1700000000000, size: 18446744073709551615)\nlet c = P(at: 1700000000000, size: 18446744073709551614)\nreturn a == b && a != c }",
        "value true",
    ),
    (
        "fn main() -> int { var m: [u64: int] = [1: 2]\nm[18446744073709551615] = 1\nm[18446744073709551615] = 3\nlet v = m[18446744073709551615] ?? 0\nreturn m.count * 10 + v }",
        "value 23",
    ),
    (
        "fn main() -> int { let xs: [i64] = [5000000000, 5000000000, -5000000000, 7]\nlet s: Set<i64> = Set(xs)\nreturn s.count }",
        "value 3",
    ),
    (
        "fn main() -> String { let xs: [u64] = [18446744073709551615, 5, 9223372036854775808]\nlet s = xs.sorted((a, b) => a < b)\nreturn \"{s[0]} {s[1]} {s[2]}\" }",
        "5 9223372036854775808 18446744073709551615",
    ),
    (
        "fn main() -> String { let a: i64 = -9223372036854775808\nreturn \"{a} {i64(5)}\" }",
        "-9223372036854775808 5",
    ),
    // review 86: a decimals format reads a `u64` by type and keeps all of a 64-bit integer's digits
    (
        "fn main() -> String { let a: u64 = 18446744073709551615\nlet b: i64 = 9007199254740993\nlet c: i64 = -9223372036854775808\nreturn \"{a:.2} {b:.1} {c:.0} {a + 0:.0}\" }",
        "18446744073709551615.00 9007199254740993.0 -9223372036854775808 18446744073709551615",
    ),
    // review 86: the products and differences a mutation of the overflow checks let through
    (
        "fn main() -> i64 { let a: i64 = -1\nlet b: i64 = -9223372036854775808\nreturn a * b }",
        "trap overflow",
    ),
    (
        "fn main() -> i64 { let a: i64 = -9223372036854775808\nlet b: i64 = -1\nreturn a * b }",
        "trap overflow",
    ),
    (
        "fn main() -> String { let a: u64 = 18446744073709551615\nlet b: u64 = 9223372036854775808\nreturn \"{a - 1} {a - b} {b - 1} {a - a}\" }",
        "18446744073709551614 9223372036854775807 9223372036854775807 0",
    ),
    (
        "fn main() -> u64 { let a: u64 = 9223372036854775807\nlet b: u64 = 9223372036854775808\nreturn a - b }",
        "trap overflow",
    ),
    (
        "fn main() -> u64 { let a: u64 = 2\nlet e: u64 = 18446744073709551615\nreturn a ** e }",
        "trap overflow",
    ),
];

/// The tree's account for `src`, and that the IR interpreter agrees with it.
fn tree_ir(src: &str) -> String {
    let c = checked(src);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let t = tree(&c, "main", Vec::new(), B);
    let i = ir(&c, &p, "main", Vec::new(), B);
    assert!(agree(&t, &i), "{src}\n  tree {}\n  ir   {}", account(&t), account(&i));
    account(&t)
}

fn expect(account: &str, want: &str, src: &str) {
    let shown = account.split("; steps").next().unwrap_or(account);
    let ok = if want.starts_with("value ") || want.starts_with("trap ") {
        shown.starts_with(want)
    } else {
        shown.contains(want)
    };
    assert!(ok, "{src}\n  want {want}\n  got  {account}");
}

#[test]
fn tree_and_ir_give_the_language_rules_values() {
    for (src, want) in CASES {
        expect(&tree_ir(src), want, src);
    }
}

#[test]
fn lir_gives_the_tree_values_traps_and_counts() {
    for (src, want) in CASES {
        let got = same_program(src, B);
        expect(&got, want, src);
    }
}

#[test]
fn an_entry_takes_and_returns_64_bit_integers() {
    let src = "fn main(a: i64, b: u64) -> (u64, i64) { return (b +% 1, a * 2) }";
    let c = checked(src);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{e}"));
    let args = vec![Val::Int(-5_000_000_000), Val::Int(-1)];
    let t = tree(&c, "main", args.clone(), B);
    let i = ir(&c, &p, "main", args.clone(), B);
    let l = lir_run(&c, &p, "main", args, B).expect("compiled");
    assert!(agree(&t, &i), "tree {} ir {}", account(&t), account(&i));
    assert!(agree_n(&t, &l), "tree {} lir {}", account_n(&t), account_n(&l));
    assert!(account(&t).starts_with("value (0, -10000000000)"), "{}", account(&t));
}
