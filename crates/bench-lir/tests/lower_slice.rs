//! `slice` on a list or `Bytes`, lowered natively (no bridge call): a new list of the range, items
//! dup'd, the range's length charged as cells, clamped as bench-rt clamps (it never traps on a bad
//! range). Each program against bench-eval (value, trap, counts, every cut budget, no block live).

mod lir_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine};
use lir_common::*;
use run_common::*;

const B: Budget = Budget {
    steps: 400_000,
    depth: 60,
    cells: 400_000,
};

fn same(src: &str) -> String {
    same_program(src, B)
}

#[test]
fn slices_of_plain_items_clamp_as_bench_rt_does() {
    for src in [
        "fn main() -> [int] { return [1, 2, 3, 4, 5].slice(1, 4) }",
        "fn main() -> [int] { return [1, 2, 3, 4, 5].slice(2) }",
        "fn main() -> [int] { return [1, 2, 3, 4, 5].slice(0) }",
        "fn main() -> [int] { return [1, 2, 3, 4, 5].slice(-3, 2) }",
        "fn main() -> [int] { return [1, 2, 3, 4, 5].slice(3, 99) }",
        "fn main() -> [int] { return [1, 2, 3, 4, 5].slice(99, 100) }",
        "fn main() -> [int] { return [1, 2, 3, 4, 5].slice(4, 2) }",
        "fn main() -> [int] { return [1, 2, 3, 4, 5].slice(2, 2) }",
        "fn main() -> [int] { return [1, 2, 3, 4, 5].slice(2, 0) }",
        "fn main() -> [int] { return [1, 2, 3, 4, 5].slice(0, -1) }",
        "fn main() -> [int] { let xs: [int] = []\nreturn xs.slice(0, 3) }",
        "fn main() -> [f64] { return [1.5, 2.5, 3.5].slice(1, 3) }",
        "fn main() -> [bool] { return [true, false, true].slice(1) }",
    ] {
        same(src);
    }
}

#[test]
fn slice_bounds_that_are_not_constants() {
    for src in [
        "fn f(xs: [int], a: int, b: int) -> [int] { return xs.slice(a, b) }\nfn main() -> [[int]] { let xs = [1, 2, 3, 4, 5, 6]\nreturn [f(xs, 1, 3), f(xs, -2, 9), f(xs, 5, 1), f(xs, 2, 2), f(xs, 6, 6)] }",
        "fn main() -> int { var n = 0\nlet xs = [1, 2, 3, 4, 5, 6, 7, 8]\nfor i in 0..<10 { n += xs.slice(i, i + 3).count }\nreturn n }",
        "fn main() -> [u8] { let xs: [u8] = [1, 2, 3, 4]\nreturn xs.slice(1, 3) }",
        "fn main() -> [int] { let xs = [1, 2, 3]\nlet a = 2147483647\nreturn xs.slice(a) + xs.slice(-a, a) + xs.slice(0 - a - 1, 1) }",
    ] {
        same(src);
    }
}

#[test]
fn slices_of_counted_items_dup_them_and_leave_no_block_live() {
    for src in [
        "fn main() -> [String] { return [\"a\", \"bb\", \"ccc\", \"dddd\"].slice(1, 3) }",
        "fn main() -> [[int]] { let xs = [[1], [2, 3], [4]]\nreturn xs.slice(1) }",
        "fn main() -> ([[int]], [[int]]) { let xs = [[1], [2, 3], [4]]\nlet ys = xs.slice(0, 2)\nreturn (xs, ys) }",
        "fn main() -> int { var xs = [[1], [2, 3], [4]]\nlet ys = xs.slice(0, 2)\nxs.truncate(1)\nxs.push([9])\nreturn ys.count * 100 + ys[1].count * 10 + xs[0].count }",
        "union L { nil, cons(h: int, t: L) }\nfn main() -> int { let xs: [L] = [.nil, .cons(h: 1, t: .nil), .cons(h: 2, t: .cons(h: 3, t: .nil))]\nlet ys = xs.slice(1)\nreturn ys.count }",
        "fn main() -> int { var total = 0\nlet xs = [\"x\", \"yy\", \"zzz\"]\nfor i in 0..<3 { total += xs.slice(i).count }\nreturn total }",
        "fn main() -> [[String]] { let xs = [[\"a\"], [\"b\", \"c\"]]\nreturn xs.slice(0, 1) + xs.slice(1) }",
        "fn main() -> [String] { var xs = [\"a\", \"b\", \"c\"]\nlet ys = xs.slice(1)\nxs.push(\"d\")\nxs.swapAt(0, 1)\nreturn ys + xs }",
        "fn main() -> int { return [[1], [2, 3], [4]].slice(1).count }",
    ] {
        same(src);
    }
}

#[test]
fn slices_of_bytes() {
    for src in [
        "fn main() -> Bytes { let b = Bytes([1, 2, 3, 4, 5])\nreturn b.slice(1, 4) }",
        "fn main() -> Bytes { let b = Bytes([1, 2, 3, 4, 5])\nreturn b.slice(3) }",
        "fn main() -> Bytes { let b = Bytes([1, 2, 3, 4, 5])\nreturn b.slice(-1, 99) }",
        "fn main() -> Bytes { let b = Bytes([1, 2, 3])\nreturn b.slice(3, 1) }",
    ] {
        same(src);
    }
}

#[test]
fn a_slice_charges_the_range_as_cells_and_traps_cells_at_the_call() {
    let src = "fn main() -> int { let xs = [1, 2, 3, 4, 5, 6, 7, 8]\nreturn xs.slice(1, 7).count }";
    let ok = same(src);
    assert!(ok.contains("cells"), "{ok}");
    let tight = Budget { cells: 3, ..B };
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    let p = lowered(&c, "main").expect("lowers");
    let t = tree(&c, "main", Vec::new(), tight);
    let r = lir_run(&c, &p, "main", Vec::new(), tight).expect("compiled");
    assert!(agree_n(&t, &r), "{} vs {}", account_n(&t), account_n(&r));
}

#[test]
fn no_slice_call_is_bridged() {
    let src = "fn main() -> int { let xs = [1, 2, 3, 4]\nlet s = [\"a\", \"b\"]\nlet b = Bytes([1, 2, 3])\nreturn xs.slice(1).count + s.slice(0, 1).count + b.slice(1).count }";
    let c = checked(src);
    let p = lowered(&c, "main").expect("lowers to the IR");
    let mut e = LirEngine::new(&p, &["main"]).expect("compiles").with_checked(&c);
    let run = e.execute("main", Vec::new(), B);
    assert!(run.result.is_ok(), "{:?}", run.result);
    let calls = e.bridge_calls();
    assert!(calls.iter().all(|(n, _)| n != "slice"), "{calls:?}");
    assert!(e.lir().prims.iter().all(|p| p.name != "slice"));
}
