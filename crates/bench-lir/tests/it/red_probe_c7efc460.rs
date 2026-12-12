//! Red probes filed by the independent review of c7efc460 (qwen-rev3, 2026-12-11): each asserts
//! the parity or the verification the kit's rulings require and failed while the divergence
//! stood. The two range-conversion probes (settled: the LIR was right per spec) are fixed as of
//! 2026-12-11 (leaf F1nJi2) and run as ordinary parity tests; the three fail-binary-position
//! probes are fixed as of 2026-12-12 (leaf qwen-failop): the positions now refuse the form by
//! name, `fail(...)` inside a larger expression, instead of lowering to IR that does not verify
//! or dying internal, and each holds the refusal and the tree run that still fails with the
//! message. Kept named `red_probe_` as the record of the findings.

use crate::lir_common::*;
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

/// [range.type] holds an `f32` range to `f32` values "the same in every way", and bench-eval
/// rounds `f32` everywhere else (a literal typed `f32`, an `f32(<x>)` conversion, `num::f32r`),
/// but its RangeConvert returned the operand unrounded and the IR interpreter mirrored it, while
/// the LIR demotes (rounds). Per the spec the LIR was the right side; fixed 2026-12-11 (leaf
/// F1nJi2): the tree and the IR interpreter round an `f32` range's result, and this test holds the
/// parity. The sweeps now cover an `f32` range (lower_range_convert.rs's `Pt`, wb-run's `WIDE`).
/// Kept named `red_probe_` as the record of the finding.
#[test]
fn red_probe_f32_range_rounding() {
    let src = "type P = f32 in -1.0...1.0\nfn main() -> f32 { return P(0.1) }";
    // same_program panics with both accounts when the tree and the LIR differ.
    let _ = same_program(src, B);
}

/// A `u64` operand past i64::MAX: `Val::Int` holds the wrapped bits and bench-rt's `as_f64`
/// read them signed, so the tree and the IR interpreter compared -1.0 (or -9.2e18) against the
/// bounds and trapped `conversion` on a value that is in range, while the LIR widened with the
/// operand's signedness and gave the value. The operands of a range conversion are any number
/// (the checker), and `u64` literals past i64::MAX are legal ([num.wide]). Per
/// [decide.range-conversion] only an out-of-range value traps, so the tree's trap was wrong here;
/// fixed 2026-12-11 (leaf F1nJi2): both engines read the operand by its own type's signedness,
/// and this test holds the parity. Kept named `red_probe_` as the record of the finding.
#[test]
fn red_probe_u64_operand_widening() {
    let src = "type Big = f64 in 0...2e19\nfn main() -> f64 { let x: u64 = 18446744073709551615\nreturn Big(x) }";
    let _ = same_program(src, B);
}

/// The lowering refuses the program with a named form — the bare `fail(...)` refusal's own
/// message — not a verifier code or an internal error, and the tree engine still runs it: the
/// refusal sends the run to the tree, not to a stop.
fn refused_by_name(c: &bench_check::Checked, src: &str) {
    let e = match bench_ir::lower(c, &["main"]) {
        Ok(_) => panic!("{src}: the position is refused by name, but the program lowered"),
        Err(e) => e,
    };
    assert!(!e.internal, "{src}: lowering died internal: {e}");
    assert!(
        e.message.contains("`fail(...)` inside a larger expression"),
        "{src}: {e}"
    );
    let at = crate::run_common::account(&crate::run_common::tree(c, "main", Vec::new(), B));
    assert!(at.starts_with("failed"), "{src}\n  tree: {at}");
    assert!(at.contains("m"), "{src}\n  tree: {at}");
}

/// A `fail` binary in a condition position is not refused by the eager-binary lowering: the
/// placeholder takes the first typed operand's type, so the condition is an `f64` where the
/// verifier wants a `bool` (V301), and the run survived on a verifier message instead of a
/// named form. Fixed 2026-12-12 (leaf qwen-failop): the condition position refuses the form by
/// name; the assertion changed from "the lowered program verifies" to the named refusal, since
/// the ruling is that the position refuses, not that the placeholder carries the condition's
/// type.
#[test]
fn red_probe_fail_binary_condition() {
    let src = "fn main() -> f64 fails { let x: f64 = 1.0\nif (x + fail(\"m\")) { return 1.0 }\nreturn 2.0 }";
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    refused_by_name(&c, src);
}

/// The author's second reported corner: a `let` without an annotation whose fail binary's
/// operand type differs from the final expected type. The local is declared with the
/// placeholder's type, and a read of it in a comparison whose use wants another type lowered to
/// IR that did not verify (V301, V302: the comparison's operand was the placeholder of another
/// type). Fixed 2026-12-12 (leaf qwen-failop): the comparison refuses the clashing read by
/// name; the assertion changed from "the lowered program verifies" to the named refusal, for
/// the same reason as the condition probe. The read at the local's own type still lowers
/// (`bench-ir` tests/it/fail_operands.rs holds it).
#[test]
fn red_probe_error_local_read_type() {
    let src = "fn main() -> bool fails { let x: f64 = 1.0\nlet y = x + fail(\"m\")\nreturn y > 0.0 }";
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    refused_by_name(&c, src);
}

/// Fail binaries in a list item and a unary operand died "internal: an expression with no
/// lowerable type" — the audit's own error class, in operand positions the commit's "Not done"
/// list does not name. Fixed 2026-12-12 (leaf qwen-failop): the position refuses the form by
/// name; the assertion changed from "not internal" to the named refusal, since the checker
/// accepted the program and the tree runs it, the run must not stop on an internal error.
#[test]
fn red_probe_fail_operand_internal_positions() {
    for src in [
        "fn main() -> f64 fails { let xs = [1.0 + fail(\"m\")]\nreturn xs[0] }",
        "fn main() -> f64 fails { let x: f64 = 1.0\nreturn -(x + fail(\"m\")) }",
    ] {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        assert!(c.ok(), "{src}: {:?}", c.diagnostics);
        refused_by_name(&c, src);
    }
}
