//! Regression tests for the differences the parity work found between bench-eval and the IR
//! interpreter (`project/2026-12-05-bench-ir-parity-findings.md`): each program runs through both
//! engines, under the default budget and with each budget cut, and they must agree exactly.

use crate::run_common;

use bench_rt::Budget;
use run_common::*;

/// Both engines agree on `src` under the default budget and each budget cut to `0..=3`; gives the
/// IR's account under the default budget.
fn same(src: &str) -> String {
    let c = checked(src);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("does not lower: {e}\n{src}"));
    let mut budgets = vec![Budget::default()];
    for n in 0..=3 {
        budgets.push(Budget {
            steps: n,
            ..Budget::default()
        });
        budgets.push(Budget {
            depth: n as u32,
            ..Budget::default()
        });
        budgets.push(Budget {
            cells: n,
            ..Budget::default()
        });
    }
    for b in budgets {
        let (t, i) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
        assert!(
            agree(&t, &i),
            "under {b:?}\n  tree {}\n  ir   {}\n{src}",
            account(&t),
            account(&i)
        );
    }
    account(&ir(&c, &p, "main", Vec::new(), Budget::default()))
}

/// Finding 1: a trap of a place's walk (an index out of range, a map key's cell) is reported at
/// the place's span, not the whole assignment's.
#[test]
fn a_store_through_a_place_traps_at_the_places_span() {
    same("fn main() -> int { var xs = [1, 2]\nxs[5] = 3\nreturn 0 }");
    same("fn main() -> int { var m: [int: [int]] = []\nm[1, default: []].push(2)\nreturn 0 }");
    same("fn bump(x: inout int) { x += 1 }\nfn main() -> int { var xs = [1]\nbump(&xs[3])\nreturn 0 }");
}

/// Finding 2: a compound assignment to a missing map entry reads the default and adds the key at
/// the store, after the arithmetic, so an arithmetic trap adds (and charges) no key.
#[test]
fn a_compound_store_to_a_missing_entry_adds_the_key_after_the_arithmetic() {
    let ok = same("fn main() -> int { var m: [int: int] = [1: 10]\nm[2, default: 5] += 1\nreturn m[2] ?? 0 }");
    assert!(ok.starts_with("value 6;") && ok.ends_with("cells 1"), "{ok}");
    let trap = same("fn main() -> int { var m: [int: int] = [1: 10]\nm[2, default: 2147483647] += 1\nreturn 0 }");
    assert!(trap.starts_with("trap overflow") && trap.ends_with("cells 0"), "{trap}");
    // A present key is read and stored as before.
    same("fn main() -> int { var m: [int: int] = [2: 2147483647]\nm[2, default: 0] += 1\nreturn 0 }");
    // The parent entry is added when the old value is read; the last one at the store.
    let nested = same(
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: []][2, default: 2147483647] += 1\nreturn 0 }",
    );
    assert!(nested.ends_with("cells 1"), "{nested}");
}

/// Finding 3 (found by the generator's `f32` forms): the cells guard of a `:.<n>` format is
/// reported at the interpolated expression, not at the whole `{...}` piece.
#[test]
fn a_format_guard_traps_at_the_expression() {
    same("fn main() -> String { let g: f64 = 0.5\nreturn \"<{g * g:.2}>\" }");
    same("fn main() -> String { let g: f32 = f32(0.5)\nreturn \"<{f64(g * g):.2}>\" }");
}
