//! fail(...) as an operand of an eager binary (+, -, ==, ...): the failure rises where the fail
//! stands, after the operands before it ran; the tree walker and the LIR interpreter give the
//! same failure and counts, at the default budget and with each budget cut one short. && and ||
//! keep their right operand lazy, so a fail there rises only when the branch does.

use crate::lir_common::*;
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

/// Each case: a 'main', and what it shows ('value <show>' or 'failed <show>').
const CASES: &[(&str, &str)] = &[
    (
        "fn main() -> f64 fails { let x: f64 = 1.0\nreturn x + fail(\"m\") }",
        "failed",
    ),
    (
        "fn main() -> f64 fails { let x: f64 = 1.0\nreturn fail(\"m\") + x }",
        "failed",
    ),
    (
        "fn main() -> f64 fails { let x: f64 = 1.0\nlet y = x + fail(\"m\")\nreturn y }",
        "failed",
    ),
    (
        "fn main() -> f64 fails { let x: f64 = 1.0\nreturn (x + fail(\"m\")) * 2 }",
        "failed",
    ),
    (
        "fn main() -> int fails { let x: int = 1\nreturn x + fail(\"m\") }",
        "failed",
    ),
    (
        "fn main() -> bool fails { let x: f64 = 1.0\nreturn x == fail(\"m\") }",
        "failed",
    ),
    (
        "fn g() -> f64 { return 1.0 }\nfn main() -> f64 fails { return g() + fail(\"m\") }",
        "failed",
    ),
    (
        "fn main() -> bool fails { let b: bool = true\nreturn b && fail(\"m\") }",
        "failed",
    ),
    (
        "fn main() -> bool fails { let b: bool = false\nreturn b || fail(\"m\") }",
        "failed",
    ),
    (
        "fn main() -> bool fails { let b: bool = false\nreturn b && fail(\"m\") }",
        "value false",
    ),
    ("fn main() -> f64 fails { return fail(\"m\") }", "failed"),
    (
        "fn main() -> f64 fails { let o: f64? = none\nreturn o ?? fail(\"m\") }",
        "failed",
    ),
];

#[test]
fn a_fail_operand_gives_the_tree_failure_and_counts_on_the_lir_too() {
    for (src, head) in CASES {
        let got = same_program(src, B);
        let shown = got.split("; steps").next().unwrap_or(&got);
        assert!(shown.starts_with(head), "{src}\n  want {head}\n  got  {got}");
        if *head == "failed" {
            assert!(shown.contains("m"), "{src}\n  got {got}");
        }
    }
}
