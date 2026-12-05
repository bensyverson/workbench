//! A changing call (`push`, `removeLast`, ...) inside a `?.` chain (leaf pYYPvy). The checker lets
//! `o?.push(1)` through when `o` is an optional `var` of a list, map or set; bench-eval runs the
//! change on the opened value, a copy, so `o` keeps what it held and the call gives what the
//! change gives (`o?.removeLast()` is the last item, or `none` when `o` is). The IR does the
//! same, and the two agree on values and on every count at every cut budget.

mod run_common;

use bench_rt::Budget;
use run_common::*;

/// Both engines agree on `body` under the default budget and each budget cut to `0..=6`; gives
/// the IR's account.
fn same(body: &str) -> String {
    let c = checked(body);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("does not lower: {e}\n{body}"));
    let full = Budget::default();
    let mut budgets = vec![full];
    for n in 0..=6 {
        budgets.push(Budget { steps: n, ..full });
        budgets.push(Budget {
            depth: n as u32,
            ..full
        });
        budgets.push(Budget { cells: n, ..full });
    }
    for b in budgets {
        let (t, i) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
        assert!(
            agree(&t, &i),
            "under {b:?}\n  tree {}\n  ir   {}\n{body}",
            account(&t),
            account(&i)
        );
    }
    account(&ir(&c, &p, "main", Vec::new(), full))
}

#[test]
fn a_change_through_a_present_optional_is_made_to_a_copy() {
    let a = same(
        "fn main() -> (int?, int?, [int]?) {\n  var o: [int]? = [5, 6, 7]\n  o?.push(1)\n  let a = o?.removeLast()\n  o?.removeFirst()\n  return (a, o?.count, o)\n}\n",
    );
    assert!(a.contains("value (7, 3, [5, 6, 7])"), "{a}");
}

#[test]
fn a_change_through_an_absent_optional_does_nothing_and_gives_none() {
    let a = same(
        "fn main() -> (int?, int?) {\n  var n: [int]? = none\n  n?.push(2)\n  n?.truncate(0)\n  return (n?.removeLast(), n?.count)\n}\n",
    );
    assert!(a.contains("value (none, none)"), "{a}");
}

#[test]
fn every_changing_function_in_a_chain_agrees() {
    for body in [
        "var o: [int]? = [1, 2, 3]\n  o?.swapAt(0, 1)\n  o?.truncate(1)\n  return o?.count ?? -1",
        "var o: [int]? = [1, 2, 3]\n  return o?.removeFirst() ?? -1",
        "var o: [int]? = []\n  return o?.removeLast() ?? -1",
        "var o: [int]? = [1]\n  o?.swapAt(0, 4)\n  return 0",
        "var o: [int: int]? = [1: 2]\n  o?.remove(1)\n  return o?.count ?? -1",
        "var o: Set<int>? = Set([1, 2])\n  o?.insert(5)\n  o?.remove(1)\n  return o?.count ?? -1",
        "var o: Bytes? = Bytes([1, 2])\n  o?.push(3)\n  return o?.count ?? -1",
        "var o: [int]? = [1]\n  o?.push(o?.count ?? 0)\n  return o?.count ?? -1",
        "var o: [int]? = [1]\n  return (o?.removeLast() ?? 0) + (o?.removeLast() ?? 0)",
    ] {
        same(&format!("fn main() -> int {{\n  {body}\n}}\n"));
    }
}
