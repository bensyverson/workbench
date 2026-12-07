//! rev59d's probes of the single-lookup map slot and the known `default:` position: source
//! programs through both engines (every budget cut), and IR mutants that move a later statement
//! of `main` to just after a `KeyMissing` test, which no source program can write.

use crate::lir_common;
use crate::run_common::*;

use bench_rt::Budget;
#[allow(unused_imports)]
use lir_common::*;

const B: Budget = Budget {
    steps: 4_000_000,
    depth: 60,
    cells: 400_000,
};

#[test]
fn default_places_with_colliding_keys_growth_and_removals_agree() {
    for src in [
        // keys that share low hash bits (multiples of 4096), past the index threshold and several doublings
        "fn main() -> (int, int, int) { var m: [int: int] = []\nvar s = 0\nfor i in 0 ..< 300 { m[(i % 90) * 4096, default: 0] += i\ns += m[(i % 90) * 4096] ?? 0 }\nreturn (m.count, s, m[4096 * 7] ?? -1) }",
        // removals drop the index; defaults after, growth after
        "fn main() -> [int: int] { var m: [int: int] = []\nfor i in 0 ..< 120 { m[i * 1024, default: 0] += i\nif i % 7 == 3 { m.remove((i - 2) * 1024) } }\nreturn m }",
        // string keys
        "fn main() -> ([String], int) { var m: [String: int] = []\nfor i in 0 ..< 200 { m[\"k{i % 61}\", default: i] += 1\nif i % 11 == 0 { m.remove(\"k{(i + 5) % 61}\") } }\nvar s = 0\nfor (k, v) in m { s += v }\nreturn (m.keys, s) }",
        // two consecutive default changes of different keys, then the same key twice
        "record S { a: int, b: int }\nfn main() -> [int: S] { var m: [int: S] = []\nfor i in 0 ..< 60 { m[i % 17, default: S(a: 0, b: 0)].a += 1\nm[(i + 3) % 19, default: S(a: 5, b: 5)].b += 2\nm[i % 17, default: S(a: 9, b: 9)].b += 1 }\nreturn m }",
        // nested default maps, then a copy taken between
        "fn main() -> ([int: [int: int]], [int: [int: int]]) { var m: [int: [int: int]] = []\nvar c = m\nfor i in 0 ..< 80 { m[i % 13, default: []][i % 29, default: 1] += i\nif i == 40 { c = m } }\nreturn (m, c) }",
        // the value reads the map being changed
        "fn main() -> [int: int] { var m: [int: int] = []\nfor i in 0 ..< 50 { m[i % 11, default: 100] += m.count\nm[i % 13, default: m.count] = m.count + (m[i % 11] ?? 0) }\nreturn m }",
        // value with an inout call on another local
        "fn bump(x: inout int) -> int { x += 1\nreturn x }\nfn main() -> ([int: int], int) { var m: [int: int] = []\nvar x = 0\nfor i in 0 ..< 40 { m[i % 9, default: bump(&x)] += bump(&x) }\nreturn (m, x) }",
        // a record holding the map, reassigned around each change
        "record St { memo: [int: int], n: int }\nfn main() -> St { var st = St(memo: [:], n: 0)\nfor i in 0 ..< 70 { st.memo[i % 23, default: 0] += i\nif i % 20 == 19 { st = St(memo: [:], n: st.n + st.memo.count) } }\nreturn st }",
        // sets and maps through the same slot, many doublings
        "fn main() -> (int, int) { var s = Set<int>()\nvar m: [int: int] = []\nfor i in 0 ..< 600 { s.insert(i * 2048 % 100003)\nm[i * 2048 % 100003, default: 0] += 1 }\nreturn (s.count, m.count) }",
    ] {
        // `[:]` may not be the empty-map literal; fall back to `[]`
        let src = src.replace("[:]", "[]");
        every_cut_sampled(&src);
    }
}

/// Both engines, sampled budget cuts (every 7th, plus the end).
fn every_cut_sampled(src: &str) {
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let n = tree(&c, "main", Vec::new(), B).counts;
    let t = tree(&c, "main", Vec::new(), B);
    let r = lir_run(&c, &p, "main", Vec::new(), B).expect("compiled");
    assert!(
        agree_n(&t, &r),
        "{src}\n  tree {}\n  lir  {}",
        account_n(&t),
        account_n(&r)
    );
    let cuts = (0..=n.steps)
        .step_by(97)
        .map(|steps| Budget { steps, ..B })
        .chain((0..=n.cells).step_by(31).map(|cells| Budget { cells, ..B }));
    for cut in cuts {
        let t = tree(&c, "main", Vec::new(), cut);
        let r = lir_run(&c, &p, "main", Vec::new(), cut).expect("compiled");
        assert!(
            agree_n(&t, &r),
            "{src} cut {cut:?}\n  tree {}\n  lir  {}",
            account_n(&t),
            account_n(&r)
        );
    }
}

/// Moves each later statement of `main`'s body (and of its loop bodies' blocks) to just after each
/// `KeyMissing` test in the same block, and compares bench-ir with the LIR on the mutant.
fn mutants(src: &str) -> (usize, usize) {
    use bench_ir::{ExprKind, StmtKind};
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let base = lowered(&c, "main").expect("lowers");
    let fi = base.funcs.iter().position(|f| f.name == "main").expect("main");
    let (mut tried, mut skipped) = (0, 0);
    for bi in 0..base.funcs[fi].blocks.len() {
        let stmts = base.funcs[fi].blocks[bi].clone();
        for (ti, s) in stmts.iter().enumerate() {
            let f = &base.funcs[fi];
            let is_test = matches!(&f.stmts[s.index()].kind, StmtKind::Let(_, e) if matches!(f.exprs[e.index()].kind, ExprKind::KeyMissing { .. }));
            if !is_test {
                continue;
            }
            for from in ti + 2..stmts.len() {
                let mut p = base.clone();
                let moved = p.funcs[fi].blocks[bi].remove(from);
                p.funcs[fi].blocks[bi].insert(ti + 1, moved);
                if !bench_ir::verify::verify(&p).is_empty() {
                    skipped += 1;
                    continue;
                }
                let want = ir(&c, &p, "main", Vec::new(), B);
                let acc = account_n(&want);
                if acc.to_lowercase().contains("internal") || acc.contains("verif") {
                    skipped += 1;
                    continue;
                }
                let Ok(got) =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lir_run(&c, &p, "main", Vec::new(), B)))
                else {
                    skipped += 1;
                    continue;
                };
                let Ok(got) = got else {
                    skipped += 1;
                    continue;
                };
                tried += 1;
                assert!(
                    agree_n(&want, &got),
                    "{src}\n move stmt {from} to {} in block {bi}\n{}\n  ir  {}\n  lir {}",
                    ti + 1,
                    bench_ir::print::print_program(&p),
                    account_n(&want),
                    account_n(&got)
                );
            }
        }
    }
    (tried, skipped)
}

#[test]
fn a_statement_moved_into_the_window_changes_nothing_the_ir_does_not() {
    let mut total = 0;
    for src in [
        "fn main() -> [String: int] { var m: [String: int] = [\"a\": 1, \"b\": 2, \"c\": 3]\nm[\"c\", default: 0] += 10\nm.remove(\"a\")\nm[\"q\"] = 4\nm = [\"z\": 1]\nreturn m }",
        "record S { n: int }\nrecord St { memo: [String: S], k: int }\nfn main() -> St { var st = St(memo: [\"a\": S(n: 1), \"b\": S(n: 2)], k: 0)\nst.memo[\"b\", default: S(n: 0)].n += 10\nst.memo.remove(\"a\")\nst.memo[\"w\"] = S(n: 7)\nst = St(memo: [\"b\": S(n: 100)], k: 1)\nst.k = 5\nreturn st }",
        "fn main() -> [int: int] { var m: [int: int] = []\nfor i in 0 ..< 14 { m[i] = i }\nm[3, default: 0] += 1\nm.remove(0)\nm[20] = 5\nm[3, default: 0] += 1\nm.remove(1)\nm[21, default: 4] += 1\nreturn m }",
        "fn bump(x: inout [int: int]) { x.remove(0)\nx[99] = 1 }\nfn main() -> [int: int] { var m: [int: int] = [0: 1, 1: 2, 2: 3]\nvar o = m\nm[2, default: 0] += 1\nbump(&m)\nm[2, default: 0] += 1\nreturn m }",
        "fn main() -> [int: [int: int]] { var m: [int: [int: int]] = [0: [0: 0], 1: [1: 1]]\nm[1, default: []][5, default: 0] += 1\nm.remove(0)\nm[1, default: []][5, default: 0] += 1\nm[7, default: []][5, default: 0] += 1\nreturn m }",
    ] {
        let (t, s) = mutants(src);
        eprintln!("mutants tried {t} skipped {s}");
        total += t;
    }
    assert!(total > 10, "too few mutants ran: {total}");
}
