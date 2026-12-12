//! Red probes filed by the independent review of c7efc460 (qwen-rev3, 2026-12-11): each asserts
//! the parity or the verification the kit's rulings require and fails while the divergence
//! stands. Each fix needs a design decision (which engine is right, or how far the lowering must
//! reach), so each is a red probe, not a test of today's behavior. Run one with
//! `cargo test -p bench-lir --test it <name> -- --ignored --nocapture`.

use crate::lir_common::*;
use bench_rt::Budget;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

/// [range.type] holds an `f32` range to `f32` values "the same in every way", and bench-eval
/// rounds `f32` everywhere else (a literal typed `f32`, an `f32(<x>)` conversion, `num::f32r`),
/// but its RangeConvert returns the operand unrounded and the IR interpreter mirrors it, while the
/// LIR demotes (rounds). Per the spec the LIR is the right side; the engines must agree, whichever
/// way the ruling goes. The commit's sweeps do not cover an `f32` range (the aliases in
/// lower_range_convert.rs and the wb-run inputs are `f64` and `int`).
#[test]
#[ignore = "red probe for the f32 range conversion rounding divergence (tree/IR do not round, the LIR does)"]
fn red_probe_f32_range_rounding() {
    let src = "type P = f32 in -1.0...1.0\nfn main() -> f32 { return P(0.1) }";
    // same_program panics with both accounts when the tree and the LIR differ.
    let _ = same_program(src, B);
}

/// A `u64` operand past i64::MAX: `Val::Int` holds the wrapped bits and bench-rt's `as_f64`
/// reads them signed, so the tree and the IR interpreter compare -1.0 (or -9.2e18) against the
/// bounds and trap `conversion` on a value that is in range, while the LIR widens with the
/// operand's signedness and gives the value. The operands of a range conversion are any number
/// (the checker), and `u64` literals past i64::MAX are legal ([num.wide]). Per
/// [decide.range-conversion] only an out-of-range value traps, so the tree's trap is wrong here.
#[test]
#[ignore = "red probe for the u64 operand widening signedness divergence (tree/IR trap, the LIR gives the value)"]
fn red_probe_u64_operand_widening() {
    let src = "type Big = f64 in 0...2e19\nfn main() -> f64 { let x: u64 = 18446744073709551615\nreturn Big(x) }";
    let _ = same_program(src, B);
}

/// A fail binary in a condition position is not refused (the commit lists the position as "Not
/// done", and a bare `fail(...)` there is refused with "`fail(...)` inside a larger
/// expression"), yet it lowers: the placeholder takes the first typed operand's type, so the
/// condition is an `f64` where the verifier wants a `bool` (V301), and the LIR's verifier says
/// the same ("a condition is f64, wants i32"). wb-run's engines refuse a program that does not
/// verify and fall back to the tree, so the run survives on a verifier message instead of a named
/// form; the lowering itself produced invalid IR. Either the position must be refused cleanly or
/// the placeholder must carry the condition's type.
#[test]
#[ignore = "red probe for the fail binary in a condition position lowering to IR that does not verify"]
fn red_probe_fail_binary_condition() {
    let src = "fn main() -> f64 fails { let x: f64 = 1.0\nif (x + fail(\"m\")) { return 1.0 }\nreturn 2.0 }";
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    match bench_ir::lower(&c, &["main"]) {
        Err(e) => assert!(!e.internal, "lowering died internal: {e}"),
        Ok(p) => {
            let found = bench_ir::verify(&p);
            assert!(found.is_empty(), "the lowered program does not verify: {found:?}");
        }
    }
}

/// The author's second reported corner: a `let` without an annotation whose fail binary's operand
/// type differs from the final expected type. The local is declared with the placeholder's type
/// (the first operand's), and a read of it where the use wants another type lowers to IR that does
/// not verify (V301, V302 here: the comparison's operand is the local's `f64` placeholder where
/// a `bool` is wanted). The same choice as the condition probe: refuse the shape cleanly, or make
/// the placeholder carry the use's type.
#[test]
#[ignore = "red probe for an error-typed local read at a use's type lowering to IR that does not verify"]
fn red_probe_error_local_read_type() {
    let src = "fn main() -> bool fails { let x: f64 = 1.0\nlet y = x + fail(\"m\")\nreturn y > 0.0 }";
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    match bench_ir::lower(&c, &["main"]) {
        Err(e) => assert!(!e.internal, "lowering died internal: {e}"),
        Ok(p) => {
            let found = bench_ir::verify(&p);
            assert!(found.is_empty(), "the lowered program does not verify: {found:?}");
        }
    }
}

/// Fail binaries in a list item and a unary operand still die "internal: an expression with no
/// lowerable type" — the audit's own error class, in operand positions the commit's "Not done"
/// list does not name (it names the call argument, the `&&`/`||` left operand and the condition
/// position). Pre-existing (the `need()` on the error-typed node predates the commit; the tree
/// runs both), but the commit fixed the eager-binary positions of the same finding and left these.
#[test]
#[ignore = "red probe for fail binaries in list items and unary operands dying internal after c7efc460"]
fn red_probe_fail_operand_internal_positions() {
    for src in [
        "fn main() -> f64 fails { let xs = [1.0 + fail(\"m\")]\nreturn xs[0] }",
        "fn main() -> f64 fails { let x: f64 = 1.0\nreturn -(x + fail(\"m\")) }",
    ] {
        let full = format!("bench 1\n{src}\n");
        let c = bench_check::check_source(&full);
        assert!(c.ok(), "{src}: {:?}", c.diagnostics);
        // The checker accepted it and the tree runs it, so lowering must not die internal:
        // a clean refusal, or a lowering that runs, as the eager binaries now do.
        let e = match bench_ir::lower(&c, &["main"]) {
            Ok(_) => continue,
            Err(e) => e,
        };
        assert!(!e.internal, "{src}: internal: {e}");
    }
}
