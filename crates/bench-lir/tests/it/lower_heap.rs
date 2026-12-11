//! The heap forms on small programs, each against bench-eval (value, trap kind and span, counts,
//! and with each budget cut one short), with the live-block count zero after every result is read
//! out: list literals, push, index read and store, count, for-in, `+`, strings, records and
//! unions that hold them, `inout` lists, copy-on-write and the capacity trap.

use crate::lir_common;
use crate::run_common;

use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine, Outcome, Val};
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
fn list_literals_index_count_and_store() {
    for src in [
        "fn main() -> int { let xs = [1, 2, 3]\nreturn xs[0] + xs[2] + xs.count }",
        "fn main() -> [int] { var xs = [1, 2, 3]\nxs[1] = 20\nreturn xs }",
        "fn main() -> int { let xs: [int] = []\nreturn xs.count }",
        "fn main() -> int { let xs = [1, 2, 3]\nlet i = 3\nreturn xs[i] }",
        "fn main() -> int { var xs = [1, 2, 3]\nlet i = 7\nxs[i] = 1\nreturn 0 }",
        "fn main() -> [f64] { return [1.5, 2.5] }",
        "fn main() -> [(int, bool)] { return [(1, true), (2, false)] }",
        "fn main() -> [[int]] { var m = [[1, 2], [3]]\nm[0][1] = 9\nm[1].push(4)\nreturn m }",
        "fn main() -> int { var m = [[1, 2], [3]]\nlet r = m[1]\nm[1].push(4)\nreturn r.count * 10 + m[1].count }",
    ] {
        same(src);
    }
}

#[test]
fn push_for_in_and_plus() {
    for src in [
        "fn main() -> int { var xs: [int] = []\nfor i in 0 ..< 10 { xs.push(i * i) }\nvar s = 0\nfor x in xs { s += x }\nreturn s }",
        "fn main() -> [int] { var xs = [1]\nxs.push(2, 3, 4)\nreturn xs + [5, 6] + xs }",
        "fn main() -> int { var s = 0\nfor x in [1, 2, 3, 4, 5, 6] { if x == 2 { continue }\nif x == 5 { break }\ns += x }\nreturn s }",
        "fn find(xs: [int], k: int) -> int { for x in xs { if x == k { return x * 2 } }\nreturn -1 }\nfn main() -> int { return find([4, 5, 6], 5) + find([1], 9) }",
        "fn main() -> int { var n = 0\nfor a in [[1, 2], [3], []] { for b in a { n += b } }\nreturn n }",
        "fn main() -> [int] { var xs = [1, 2, 3]\nfor x in xs { xs.push(x * 10) }\nreturn xs }",
        "fn main() -> int { let xs = [1, 2]\nlet ys = xs + xs\nreturn ys.count }",
    ] {
        same(src);
    }
}

#[test]
fn strings_are_values_in_records_lists_and_unions() {
    for src in [
        "fn main() -> bool { return \"abc\" == \"abc\" }",
        "fn main() -> bool { return \"abc\" != \"abd\" }",
        "fn main() -> String { let a = \"he\"\nlet b = \"llo\"\nreturn a + b }",
        "record P { name: String, n: int }\nfn main() -> (P, bool) { let p = P(name: \"x\", n: 1)\nlet q = P(name: \"x\", n: 1)\nreturn (p, p == q) }",
        "fn main() -> [String] { var xs = [\"a\", \"b\"]\nxs.push(\"c\")\nxs[0] = \"z\"\nreturn xs }",
        "union U { num(n: int), text(t: String), pair(s: String, xs: [int]) }\nfn show(u: U) -> int { match u {\n.num(n) => { return n }\n.text(s) => { if s == \"hi\" { return 1 }\nreturn 2 }\n.pair(s, xs) => { return xs.count }\n} }\nfn main() -> int { return show(.num(n: 5)) + show(.text(t: \"hi\")) + show(.pair(s: \"a\", xs: [1, 2, 3])) }",
        "union U { num(n: int), text(t: String) }\nfn main() -> [U] { var xs: [U] = []\nxs.push(.num(n: 1))\nxs.push(.text(t: \"t\"))\nxs[0] = .text(t: \"u\")\nxs[1] = .num(n: 2)\nreturn xs }",
        "fn main() -> String? { var o: String? = \"x\"\no = none\nreturn o }",
        "fn main() -> (String?, bool) { let a: String? = \"x\"\nlet b: String? = \"x\"\nreturn (a, a == b) }",
    ] {
        same(src);
    }
}

#[test]
fn inout_lists_move_in_and_come_back() {
    for src in [
        "fn add(xs: inout [int], k: int) { xs.push(k) }\nfn main() -> [int] { var a = [1]\nadd(&a, 2)\nadd(&a, 3)\nreturn a }",
        "fn put(xs: inout [[int]], k: int) { xs[0].push(k) }\nfn main() -> [[int]] { var a = [[1], [2]]\nput(&a, 7)\nreturn a }",
        "fn grow(xs: inout [int]) { xs.push(1) }\nfn main() -> [[int]] { var m = [[0], [1]]\ngrow(&m[1])\ngrow(&m[1])\nreturn m }",
        "record R { xs: [int], name: String }\nfn bump(r: inout R) { r.xs.push(r.xs.count) }\nfn main() -> R { var r = R(xs: [], name: \"n\")\nbump(&r)\nbump(&r)\nreturn r }",
        "fn f(xs: inout [int]) -> int fails { xs.push(1)\nif xs.count > 1 { fail(\"big\") }\nreturn 0 }\nfn main() -> ([int], int) { var a = [0]\nlet r = match f(&a) {\n.ok(v) => 0\n.failed(e) => 5\n}\nreturn (a, r) }",
    ] {
        same(src);
    }
}

#[test]
fn a_shared_list_is_copied_before_it_changes_and_a_held_once_one_is_not() {
    for src in [
        "fn main() -> (int, int) { var a = [1, 2, 3]\nlet b = a\na.push(4)\nreturn (b.count, a.count) }",
        "fn main() -> (int, int) { var a = [1, 2, 3]\nlet b = a\na[0] = 9\nreturn (b[0], a[0]) }",
        "record H { xs: [int] }\nfn main() -> (int, int) { var h = H(xs: [1])\nlet g = h\nh.xs.push(2)\nreturn (g.xs.count, h.xs.count) }",
        "fn main() -> int { let k = [[1, 2], [3]]\nvar m = k\nm[0][0] = 5\nreturn k[0][0] * 10 + m[0][0] }",
    ] {
        same(src);
    }
}

#[test]
fn the_capacity_trap_and_the_cells_a_push_costs() {
    for src in [
        "fn main() -> [int max 3] { var xs: [int max 3] = []\nfor i in 0 ..< 5 { xs.push(i) }\nreturn xs }",
        "fn main() -> [int max 4] { var xs: [int max 4] = [1, 2]\nxs.push(3, 4, 5)\nreturn xs }",
        "fn main() -> [int max 4] { let a: [int max 4] = [1, 2, 3]\nreturn a + [4, 5] }",
        "fn main() -> int { var xs: [int] = []\nfor i in 0 ..< 100 { xs.push(i) }\nreturn xs.count }",
    ] {
        same(src);
    }
}

fn run_main(src: &str, b: Budget) -> (LirEngine<'static>, bench_rt::Execution) {
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = Box::leak(Box::new(lowered(&c, "main").unwrap()));
    let c = Box::leak(Box::new(c));
    let mut e = LirEngine::new(p, &["main"]).expect("compiled").with_checked(c);
    let r = e.execute("main", Vec::new(), b);
    (e, r)
}

#[test]
fn a_linear_push_loop_makes_no_copy_and_leaves_no_block() {
    let src = "fn main() -> int { var xs: [int] = []\nfor i in 0 ..< 100000 { xs.push(i) }\nreturn xs.count }";
    let (e, r) = run_main(src, B);
    assert!(
        matches!(&r.result, Ok(Outcome::Value(Val::Int(100_000)))),
        "{:?}",
        r.result
    );
    assert_eq!(e.copies(), 0, "a list held once is changed where it is");
    assert_eq!(e.live_blocks(), Some(0));
}

#[test]
fn a_changed_shared_list_is_copied_exactly_once() {
    let src = "fn main() -> (int, int) { var a = [1, 2, 3]\nlet b = a\nfor i in 0 ..< 1000 { a.push(i) }\nreturn (b.count, a.count) }";
    let (e, r) = run_main(src, B);
    assert!(r.result.is_ok(), "{:?}", r.result);
    assert_eq!(e.copies(), 1, "the first push copies, the 999 after it change the copy");
    assert_eq!(e.live_blocks(), Some(0));
}

#[test]
fn a_list_argument_and_result_cross_the_codec_and_leave_nothing_live() {
    let src = "fn rev(xs: [String]) -> [String] { var out: [String] = []\nfor i in 0 ..< xs.count { out.push(xs[xs.count - 1 - i]) }\nreturn out }\nfn main() -> int { return 0 }";
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = lowered(&c, "rev").unwrap();
    let args = vec![Val::list(vec![Val::str("a"), Val::str("bc"), Val::str("")])];
    let t = tree(&c, "rev", args.clone(), B);
    let r = lir_run(&c, &p, "rev", args, B).unwrap();
    assert!(agree_n(&t, &r), "tree {}\n lir {}", account_n(&t), account_n(&r));
}

#[test]
fn the_fm_voice_agrees_at_a_short_duration() {
    let path = format!("{}/../../scripts/interp-speed/fm.bench", env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(&path).unwrap();
    let c = bench_check::check_source(&src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = lowered(&c, "voice").unwrap();
    let b = Budget {
        steps: 5_000_000,
        depth: 60,
        cells: 5_000_000,
    };
    for (hz, secs) in [(220.0, 0.01), (440.0, 0.03)] {
        let args = vec![Val::F64(hz), Val::F64(secs), Val::F64(8000.0)];
        let t = tree(&c, "voice", args.clone(), b);
        let r = lir_run(&c, &p, "voice", args.clone(), b).unwrap_or_else(|e| panic!("{e}"));
        assert!(agree_n(&t, &r), "tree {}\n lir {}", account_n(&t), account_n(&r));
        let n = t.counts;
        for cut in [
            Budget {
                steps: n.steps - 1,
                ..b
            },
            Budget {
                cells: n.cells - 1,
                ..b
            },
        ] {
            let t = tree(&c, "voice", args.clone(), cut);
            let r = lir_run(&c, &p, "voice", args.clone(), cut).unwrap();
            assert!(agree_n(&t, &r), "cut: tree {}\n lir {}", account_n(&t), account_n(&r));
        }
    }
}

/// A drop may allocate (the drop loop's pending stack), so the drops that end a function have a
/// site of their own: without one, a `memory` trap there names the last site set at run time,
/// which may be in a callee.
#[test]
fn the_drops_that_end_a_function_name_a_site_of_that_function() {
    use bench_lir::{Callee, Stmt};
    for (body, written) in [
        ("let xs = make()\nreturn 7", "return 7"),
        ("let xs = make()", "let xs = make()"),
    ] {
        let ty = if written == "return 7" { " -> int" } else { "" };
        let full = format!(
            "bench 1\nfn make() -> [[int]] {{ var a: [[int]] = []\na.push([1])\nreturn a }}\nfn main(){ty} {{ {body} }}\n"
        );
        let c = bench_check::check_source(&full);
        assert!(c.ok(), "{full}: {:?}", c.diagnostics);
        let p = lowered(&c, "main").expect("lowers");
        let lir = bench_lir::lower::lower(&p, &["main"]).expect("compiled");
        let main = lir.funcs.iter().find(|f| f.name.starts_with("main#")).expect("main");
        let top = &main.blocks[main.body.0 as usize];
        let called = top
            .iter()
            .position(|s| matches!(s, Stmt::Call { callee: Callee::Func(f), .. } if lir.funcs[f.0 as usize].name.starts_with("make#")))
            .expect("main calls make");
        let site = top[called + 1..].iter().find_map(|s| match s {
            Stmt::Site(k) => Some(&lir.sites[k.0 as usize]),
            _ => None,
        });
        let site = site.unwrap_or_else(|| panic!("no site after the call, so a drop names make's: {top:#?}"));
        assert_eq!(&full[site.at.range.start..site.at.range.end], written);
        assert_eq!(site.function, "main");
    }
}
