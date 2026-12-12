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

/// A position that wants a type of its own refuses an expression whose type a fail inside it
/// left unknown, by name — the bare `fail(...)` refusal's own message — instead of lowering to
/// IR that does not verify or dying internal. The tree still runs the program: the refusal
/// sends the run to the tree, not to a stop.
#[test]
fn a_fail_at_a_position_that_wants_a_type_is_refused_by_name() {
    let cases: &[&str] = &[
        // a condition: an `if`'s, a `while`'s, an `if` expression's
        "fn main() -> f64 fails { let x: f64 = 1.0\nif (x + fail(\"m\")) { return 1.0 }\nreturn 2.0 }",
        "fn main() -> f64 fails { let n: int = 3\nvar c: int = 1\nwhile (n + fail(\"m\")) { c = c + 1 }\nreturn f64(n) }",
        "fn main() -> f64 fails { let x: f64 = 1.0\nlet b: f64 = if (x + fail(\"m\")) { 1.0 } else { 2.0 }\nreturn b }",
        // a match scrutinee
        "fn main() -> f64 fails { let x: f64 = 1.0\nreturn match (x + fail(\"m\")) { _ => 1.0 } }",
        // an index, and an index whose object a fail left unknown
        "fn main() -> f64 fails { let xs: [f64] = [1.0, 2.0]\nlet x: f64 = 1.0\nreturn xs[x + fail(\"m\")] }",
        "fn main() -> f64 fails { let x: f64 = 1.0\nreturn (x + fail(\"m\"))[0] }",
        // a unary operand, and a list, map or tuple item the checker gave no type
        "fn main() -> f64 fails { let x: f64 = 1.0\nreturn -(x + fail(\"m\")) }",
        "fn main() -> f64 fails { let x: f64 = 1.0\nlet xs = [x + fail(\"m\")]\nreturn xs[0] }",
        "fn main() -> f64 fails { let x: f64 = 1.0\nlet m = [\"k\": x + fail(\"m\")]\nreturn m[\"k\", default: 0.0] }",
        "fn main() -> f64 fails { let x: f64 = 1.0\nlet t = (1.0, x + fail(\"m\"))\nreturn t.1 }",
        // `??` whose left operand a fail left unknown
        "fn main() -> f64 fails { let x: f64 = 1.0\nlet y = x + fail(\"m\")\nreturn y ?? 1.0 }",
        // a read of a local a fail left without a type, in a comparison whose use wants
        // another type (the red probe's shape, and its `let` variant)
        "fn main() -> bool fails { let x: f64 = 1.0\nlet y = x + fail(\"m\")\nreturn y > 0.0 }",
        "fn main() -> bool fails { let x: f64 = 1.0\nlet y = x + fail(\"m\")\nlet b: bool = y > 0.0\nreturn b }",
    ];
    for src in cases {
        let c = checked(src);
        let e = match lowered(&c, "main") {
            Ok(_) => panic!("the position is refused by name, but the program lowered:\n{src}"),
            Err(e) => e,
        };
        assert!(!e.internal, "{src}\n  {e}");
        assert!(
            e.message.contains("`fail(...)` inside a larger expression"),
            "{src}\n  {e}"
        );
        let at = account(&tree(&c, "main", Vec::new(), Budget::default()));
        assert!(at.starts_with("failed"), "{src}\n  tree: {at}");
        assert!(at.contains("m"), "{src}\n  tree: {at}");
    }
}

/// The positions beside a refusal keep lowering: the same fail binary where the use's type is
/// known, or where the placeholder serves, and the reads of a fail-made-unknown local a
/// comparison lowers at the local's own type.
#[test]
fn the_positions_beside_a_refusal_still_lower_and_run() {
    let cases: &[&str] = &[
        // a condition that is a comparison: the checker types it bool, the placeholder takes it
        "fn main() -> f64 fails { let x: f64 = 1.0\nif ((x + fail(\"m\")) > 0.0) { return 1.0 }\nreturn 2.0 }",
        // a comparison whose operand is a fail-made-unknown local read at the local's own type
        "fn main() -> f64 fails { let x: f64 = 1.0\nlet y = x + fail(\"m\")\nif y > 0.0 { return 1.0 }\nreturn 2.0 }",
        // a read of such a local where the use's type is another: the placeholder takes the use's
        "fn main() -> bool fails { let x: f64 = 1.0\nlet y = x + fail(\"m\")\nlet z: bool = y\nreturn z }",
        // a map read whose key a fail left unknown: the key never runs, the read verifies
        "fn main() -> f64 fails { let x: f64 = 1.0\nlet m: [String: f64] = [\"k\": 1.0]\nreturn m[x + fail(\"m\"), default: 0.0] }",
        // a call argument and an annotated list item: the use's type is known
        "fn g(v: f64) -> f64 { return v }\nfn main() -> f64 fails { let x: f64 = 1.0\nreturn g(x + fail(\"m\")) }",
        "fn main() -> f64 fails { let x: f64 = 1.0\nlet xs: [f64] = [x + fail(\"m\")]\nreturn xs[0] }",
    ];
    for src in cases {
        let (t, i) = both(src, "main", Budget::default()).unwrap_or_else(|| panic!("does not lower:\n{src}"));
        let at = account(&t);
        assert!(at.starts_with("failed"), "{src}\n  tree: {at}");
        assert!(at.contains("m"), "{src}\n  tree: {at}");
        assert!(agree(&t, &i), "{src}\n  tree {at}\n  ir   {}", account(&i));
    }
}
