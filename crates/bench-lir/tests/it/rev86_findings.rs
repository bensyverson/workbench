//! Review 86 findings left open for a later leaf: each test states what the language rules give.

use crate::lir_common::*;
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

/// `match` on an `i64` or `u64` subject lowers its literal arms with `i32` compares (`lower/stmt.rs`,
/// `Pat::Int(n) => *n as i32`), so the LIR does not verify (`main#0: an operand is i64, wants i32`)
/// and the compiled engine falls back to the interpreter.
#[test]
fn a_match_on_a_64_bit_integer_runs_on_the_lir() {
    for src in [
        "fn main() -> String { let a: i64 = 5\nreturn match a {\n  5 => \"five\"\n  _ => \"other\"\n} }",
        "fn main() -> String { let a: u64 = 18446744073709551615\nreturn match a {\n  18446744073709551615 => \"max\"\n  _ => \"other\"\n} }",
        "fn main() -> String { let a: i64 = -9223372036854775808\nreturn match a {\n  -9223372036854775808 => \"min\"\n  0 => \"zero\"\n  _ => \"other\"\n} }",
    ] {
        let got = same_program(src, B);
        assert!(!got.contains("other"), "{src}\n{got}");
    }
}
