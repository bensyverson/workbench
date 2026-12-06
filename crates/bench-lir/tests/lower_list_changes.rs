//! The list changes `push` does not cover (`removeFirst`, `removeLast`, `truncate`, `swapAt`) and
//! a `match` on a string, against bench-eval (value, trap, counts, every cut budget, no block live).

mod lir_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_rt::Budget;
use lir_common::*;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

fn same(src: &str) -> String {
    same_program(src, B)
}

#[test]
fn removals_truncation_and_swaps_of_plain_items() {
    for src in [
        "fn main() -> ([int], int, int) { var xs = [1, 2, 3, 4]\nlet a = xs.removeFirst()\nlet b = xs.removeLast()\nreturn (xs, a, b) }",
        "fn main() -> [int] { var xs = [1, 2, 3, 4, 5]\nxs.swapAt(0, 4)\nxs.swapAt(1, 1)\nxs.truncate(3)\nreturn xs }",
        "fn main() -> ([int], [int], [int]) { var a = [1, 2, 3]\nvar b = [1, 2, 3]\nvar c = [1, 2, 3]\na.truncate(10)\nb.truncate(-4)\nc.truncate(0)\nreturn (a, b, c) }",
        "fn main() -> int { var q = [3]\nvar total = 0\nwhile q.count > 0 {\nlet x = q.removeFirst()\ntotal += x\nif x > 1 { q.push(x - 1) }\n}\nreturn total }",
        "fn main() -> [f64] { var xs = [1.5, 2.5, 3.5]\nxs.swapAt(0, 2)\nlet f = xs.removeFirst()\nxs.push(f)\nreturn xs }",
    ] {
        same(src);
    }
}

#[test]
fn removals_truncation_and_swaps_of_counted_items_leave_no_block_live() {
    for src in [
        "fn main() -> ([String], String) { var xs = [\"a\", \"bb\", \"ccc\"]\nlet s = xs.removeFirst()\nxs.push(s + \"!\")\nxs.swapAt(0, 1)\nreturn (xs, s) }",
        "fn main() -> [[int]] { var xs = [[1], [2, 3], [4]]\nxs.truncate(1)\nxs.push([9])\nlet last = xs.removeLast()\nreturn xs + [last, last] }",
        "fn main() -> int { var xs = [[1], [2, 3], [4]]\nlet ys = xs\nxs.truncate(1)\nlet f = xs.removeFirst()\nreturn ys.count * 100 + f.count }",
        "union L { nil, cons(h: int, t: L) }\nfn main() -> int { var xs: [L] = [.nil, .cons(h: 1, t: .nil), .cons(h: 2, t: .cons(h: 3, t: .nil))]\nxs.truncate(2)\nlet a = xs.removeLast()\nreturn xs.count }",
        "fn main() -> [String: [int]] { var m: [String: [int]] = []\nm[\"k\", default: [5, 6, 7]].swapAt(0, 2)\nm[\"k\", default: []].truncate(2)\nreturn m }",
    ] {
        same(src);
    }
}

#[test]
fn bad_indexes_and_empty_lists_trap_as_bench_eval_traps() {
    for src in [
        "fn main() -> int { var xs: [int] = []\nreturn xs.removeFirst() }",
        "fn main() -> int { var xs: [int] = []\nreturn xs.removeLast() }",
        "fn main() -> [int] { var xs = [1, 2]\nxs.swapAt(0, 2)\nreturn xs }",
        "fn main() -> [int] { var xs = [1, 2]\nlet i = -1\nxs.swapAt(i, 0)\nreturn xs }",
    ] {
        same(src);
    }
}

#[test]
fn a_match_on_a_string() {
    for src in [
        "fn f(s: String) -> int { return match s {\n\"a\" => 1\n\"b\", \"c\" => 2\n_ => 3\n} }\nfn main() -> (int, int, int, int) { return (f(\"a\"), f(\"c\"), f(\"zz\"), f(\"\")) }",
        "fn f(s: String) -> int { var n = 0\nmatch s {\n\"é\" => { n = 1 }\n\"ab\", \"c\" => { n = 2 }\n_ => { n = 3 }\n}\nreturn n }\nfn main() -> int { return f(\"é\") * 100 + f(\"c\") * 10 + f(\"abc\") }",
    ] {
        same(src);
    }
}
