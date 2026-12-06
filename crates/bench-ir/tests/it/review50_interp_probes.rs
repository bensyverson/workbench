//! Red probes from the independent review of commit 0db6f186 (rev50-interp). One test per finding,
//! named for it; each fails today for the reason in its doc comment.

use crate::run_common;

use bench_rt::Budget;
use run_common::*;

/// `m[k, default: []].push(x)` on a list inside a map inside a list used to copy the whole list on
/// every push, so n pushes cost O(n^2): the lowering bound the entry's default to a local that
/// held a second `Rc` of the existing list, so `Rc::make_mut` in `place_take`/`place_put`
/// (crates/bench-ir/src/interp/place.rs `step`, stmt.rs `change`) always saw a shared list. The
/// interpreter counts the copies, so the test counts them instead of timing the runs: a copy per
/// push would count n.
#[test]
fn a_push_through_a_map_default_is_not_a_copy_of_the_list() {
    let mk = |n: usize| {
        format!(
            "fn main() -> int {{ var xs: [[String: [int]]] = [[\"k\": []]]\nfor i in 0 ..< {n} {{ xs[0][\"k\", default: []].push(i) }}\nreturn xs[0][\"k\"]?.count ?? 0 }}"
        )
    };
    for n in [8_000usize, 32_000] {
        let c = checked(&mk(n));
        let p = lowered(&c, "main").expect("lowers");
        let budget = Budget {
            steps: 2_000_000_000,
            depth: 372,
            cells: 2_000_000_000,
        };
        let (ex, copies) = ir_copies(&c, &p, "main", budget);
        let got = account(&ex);
        assert!(got.starts_with(&format!("value {n};")), "{got}");
        assert_eq!(copies, 0, "{n} pushes copied a shared value {copies} times");
    }
}

/// A top-level constant is computed once, at lowering, outside the run's budget: with the cell
/// budget at 0 bench-eval traps `cells` in the constant's own function and the IR interpreter
/// answers with the value. (`interp_corpus` skips every program with a top-level `let`, so no
/// test sees it.)
#[test]
fn a_constant_is_charged_to_the_budget_as_bench_eval_charges_it() {
    let src = "let K: int = 3 * 4\nlet NAMES: Set<String> = Set([\"a\", \"b\"])\nlet TWICE: int = double(K)\nfn double(x: int) -> int { return x * 2 }\nfn main() -> (int, int, bool) { return (K, TWICE, NAMES.contains(\"a\")) }";
    let budget = Budget {
        cells: 0,
        ..Budget::default()
    };
    let (t, i) = both(src, "main", budget).expect("lowers");
    assert_eq!(account(&t), account(&i));
}

/// `m["a", default: []]["x", default: 5] += 1` with a cell budget of 0: bench-eval adds the outer
/// key (one cell) and traps before the inner one; the IR interpreter resolves the whole place and
/// charges both new keys at once, so it reports 2 cells at the trap where bench-eval reports 1,
/// and the trap's span covers more. The corpus's cut-by-one never lands on a place with two new
/// keys. Cause: `place_with` (interp/place.rs) counts `added` across the path and charges after.
#[test]
fn two_new_map_keys_in_one_place_are_charged_one_at_a_time() {
    let src = "fn main() -> int { var m: [String: [String: int]] = []\nm[\"a\", default: []][\"x\", default: 5] += 1\nreturn m[\"a\", default: []][\"x\", default: 0] }";
    let budget = Budget {
        cells: 0,
        ..Budget::default()
    };
    let (t, i) = both(src, "main", budget).expect("lowers");
    assert_eq!(t.counts, i.counts, "{}\n{}", account(&t), account(&i));
}

/// A default is stored where the operation runs, not where the place is evaluated: when the value
/// of `m[k, default: 0] += try risky()` fails, the key was never added (and no cell charged), as
/// in bench-eval.
#[test]
fn a_default_is_not_stored_when_the_value_fails() {
    let src = "fn risky(x: int) -> int fails { if x > 0 { fail(\"no\") }\nreturn x }\nfn add(m: inout [String: int]) -> int fails { m[\"k\", default: 0] += try risky(1)\nreturn 0 }\nfn main() -> int { var m: [String: int] = []\nmatch add(&m) {\n .ok(v) => { m[\"z\"] = v }\n .failed(e) => { m[\"y\"] = 1 }\n}\nreturn m.count }";
    let (t, i) = both(src, "main", Budget::default()).expect("lowers");
    assert!(account(&t).starts_with("value 1;"), "{}", account(&t));
    assert_eq!(account(&t), account(&i));
}
