//! rev57c: attacks on native `slice` (d48274f3): bounds of every integer type (the lowering clamps
//! with a signed compare, so a u32 bound at or above 2^31 is the thing to try), a long list, an
//! element type with pointers, and `Bytes`, each against bench-eval with every cut budget.

use crate::lir_common;

use bench_rt::Budget;
use lir_common::*;

const B: Budget = Budget {
    steps: 4_000_000,
    depth: 60,
    cells: 4_000_000,
};

/// The lowering clamps with a signed compare, which is right only while a bound is an `int`: the
/// checker must keep refusing a `u32` (or any other width) bound, or a bound at 2^31 or above would
/// clamp to 0 where bench-rt clamps to the end.
#[test]
fn only_an_int_bound_reaches_the_native_clamp() {
    for t in ["u8", "u16", "i16", "u32"] {
        let src = format!("fn main() -> [int] {{ let xs = [1, 2, 3]\nlet a: {t} = 1\nreturn xs.slice(a) }}");
        let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
        assert!(!c.ok(), "a {t} bound checks: the native clamp is signed");
    }
    same_program(
        "fn main() -> [int] { let xs = [1, 2, 3]\nlet a = 2147483647\nreturn xs.slice(0, a) + xs.slice(-a - 1, a) }",
        B,
    );
}

#[test]
fn slices_of_a_long_list_of_counted_items_and_of_pairs() {
    for src in [
        "fn main() -> int { var xs: [String] = []\nfor i in 0..<300 { xs.push(\"s\") }\nreturn xs.slice(10, 290).count }",
        "fn main() -> int { var xs: [(int, String)] = []\nfor i in 0..<40 { xs.push((i, \"s\")) }\nlet ys = xs.slice(5, 30)\nreturn ys.count + ys[0].0 }",
        "fn main() -> [[String]] { let xs = [[\"a\"], [], [\"b\", \"c\"]]\nreturn xs.slice(1).slice(1) }",
    ] {
        same_program(src, B);
    }
}

#[test]
fn slices_of_items_with_every_kind_of_pointer() {
    for src in [
        "fn main() -> int { let xs: [String?] = [\"a\", none, \"c\", none]\nlet ys = xs.slice(1, 4)\nreturn ys.count }",
        "fn main() -> [String?] { let xs: [String?] = [\"a\", none, \"c\", none]\nreturn xs.slice(0, 3) + xs.slice(2) }",
        "fn main() -> int { let xs = [[\"a\": 1], [\"b\": 2, \"c\": 3], [\"d\": 4]]\nlet ys = xs.slice(1)\nreturn ys[0].count + ys.count }",
        "fn main() -> [[String: int]] { var xs = [[\"a\": 1], [\"b\": 2]]\nlet ys = xs.slice(0, 2)\nxs.push([\"z\": 9])\nreturn ys + xs }",
        "record P { name: String, tags: [String] }\nfn main() -> [P] { let xs = [P(name: \"a\", tags: [\"x\"]), P(name: \"b\", tags: []), P(name: \"c\", tags: [\"y\", \"z\"])]\nreturn xs.slice(1).slice(0, 2) + xs }",
        "fn main() -> [Bytes] { let xs = [Bytes([1]), Bytes([2, 3]), Bytes([])]\nreturn xs.slice(1) + xs.slice(0, 1) }",
        "fn main() -> int { var n = 0\nvar xs: [String] = [\"q\"]\nfor i in 0..<50 { xs = xs.slice(0, 1) + xs + xs.slice(1)\nn += xs.count }\nreturn n }",
    ] {
        let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
        assert!(c.ok(), "{src}: {:?}", c.diagnostics.first());
        same_program(src, B);
    }
}
