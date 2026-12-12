//! fail(...) as an operand of an eager binary (+, -, ==, ...): the failure rises where the
//! fail stands, after the operands before it ran; the IR interpreter and bench-eval give the
//! same failure and the same counts. && and || keep their right operand lazy, so a fail there
//! rises only when the branch does. A fail in any other operand position stays refused.

use crate::run_common::*;
use bench_rt::Budget;

/// Each case: a program, and what both engines must report (the account's head).
const CASES: &[(&str, &str)] = &[
    // The audit's form: a fail operand of an arithmetic, in a return and in a let.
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
    // An integer operand: the placeholder's type comes from it.
    (
        "fn main() -> int fails { let x: int = 1\nreturn x + fail(\"m\") }",
        "failed",
    ),
    // A comparison takes its type from the checker (bool) and still fails.
    (
        "fn main() -> bool fails { let x: f64 = 1.0\nreturn x == fail(\"m\") }",
        "failed",
    ),
    // A call before the fail runs: the counts carry its charge.
    (
        "fn g() -> f64 { return 1.0 }\nfn main() -> f64 fails { return g() + fail(\"m\") }",
        "failed",
    ),
    // && and ||: the right operand stays lazy, so the fail rises only when the branch does.
    (
        "fn main() -> bool fails { let b: bool = true\nreturn b && fail(\"m\") }",
        "failed",
    ),
    (
        "fn main() -> bool fails { let b: bool = false\nreturn b || fail(\"m\") }",
        "failed",
    ),
    // What must still work: a bare fail, and a coalesce's fail arm.
    ("fn main() -> f64 fails { return fail(\"m\") }", "failed"),
    (
        "fn main() -> f64 fails { let o: f64? = none\nreturn o ?? fail(\"m\") }",
        "failed",
    ),
];

#[test]
fn a_fail_operand_gives_the_tree_failure_and_counts() {
    for (src, head) in CASES {
        let (t, i) = both(src, "main", Budget::default()).unwrap_or_else(|| panic!("does not lower:\n{src}"));
        let at = account(&t);
        assert!(at.starts_with(head), "{src}\n  tree: {at}");
        assert!(at.contains("m"), "{src}\n  tree: {at}");
        assert!(agree(&t, &i), "{src}\n  tree {at}\n  ir   {}", account(&i));
    }
}

/// A fail in a lazy arm that does not run gives its branch's value, not a failure.
#[test]
fn a_fail_operand_of_a_branch_that_does_not_run_is_not_reached() {
    let src = "fn main() -> bool fails { let b: bool = false\nreturn b && fail(\"m\") }";
    let (t, i) = both(src, "main", Budget::default()).expect("lowers");
    assert!(agree(&t, &i), "{} vs {}", account(&t), account(&i));
    assert!(account(&t).starts_with("value false"), "{}", account(&t));
}

/// A fail in another operand position (a call's argument) stays refused, as it was.
#[test]
fn a_fail_in_a_call_argument_is_still_refused() {
    let src = "fn g(x: f64) -> f64 { return x }\nfn main() -> f64 fails { return g(fail(\"m\")) }";
    assert!(
        both(src, "main", Budget::default()).is_none(),
        "the refusal is gone:\n{src}"
    );
}
