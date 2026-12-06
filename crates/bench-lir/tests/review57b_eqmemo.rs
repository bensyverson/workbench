//! rev57b: the rt_eq pair memo's table growth. The memo starts at 64 slots and doubles when half
//! full; these compare thousands of distinct pairs (so the table grows and rehashes several
//! times) equal, unequal at the last pair, and with shared rows mixed in, as bench-eval answers.

mod lir_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_rt::Budget;
use lir_common::*;

const B: Budget = Budget {
    steps: 50_000_000,
    depth: 60,
    cells: 50_000_000,
};

#[test]
fn many_distinct_pairs_grow_the_memo_and_answer_as_bench_eval_does() {
    for n in [10, 32, 33, 64, 65, 130, 1000, 5000] {
        let src = format!(
            "fn mk() -> [[int]] {{ var xs: [[int]] = []\nfor i in 0 ..< {n} {{ xs.push([i]) }}\nreturn xs }}\n\
             fn main() -> (bool, bool) {{ let a = mk()\nvar c = mk()\nlet same = a == c\nc[{n} - 1] = [-1]\nreturn (same, a == c) }}"
        );
        same_program(&src, B);
    }
}

#[test]
fn nested_lists_with_a_shared_row_and_a_difference_at_the_end() {
    for diff in ["0", "1"] {
        let src = format!(
            "fn main() -> (bool, bool) {{ var rows: [[int]] = []\nlet shared = [1, 2, 3]\nfor i in 0 ..< 3000 {{ if i % 3 == 0 {{ rows.push(shared) }} else {{ rows.push([i, i + 1]) }} }}\n\
             var other = rows\nother[2999] = [2999, 3000 + {diff}]\nreturn (rows == other, rows == rows) }}"
        );
        same_program(&src, B);
    }
}
