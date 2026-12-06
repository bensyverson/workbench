//! rev56d's probes of the recursive-type and equality half of 94a4a49d.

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

/// An optional with pointers inside a loop (list element): the result flag must not leak between
/// iterations.
#[test]
fn list_of_optional_pointers_compares_by_presence_each_element() {
    for src in [
        "fn main() -> bool { let a: [String?] = [\"a\", none]\nlet b: [String?] = [\"a\", \"b\"]\nreturn a == b }",
        "fn main() -> bool { let a: [[int]?] = [[1], none]\nlet b: [[int]?] = [[1], [2]]\nreturn a == b }",
        "fn main() -> bool { let a: [[int]?] = [[1], [2]]\nlet b: [[int]?] = [[1], none]\nreturn a == b }",
    ] {
        same(src);
    }
}

#[test]
fn aliasing_through_lists_constants_inout_and_closures() {
    let chain = "record N { v: int, next: N? }\n";
    for body in [
        // a shared box in two list slots: a write through one is not seen through the other
        "fn main() -> [N] { let a = N(v: 1, next: N(v: 2, next: none))\nvar xs = [a, a]\nxs[0].v = 5\nxs[1].v = 8\nreturn xs }",
        // box then list then box
        "union T { leaf(n: int), node(kids: [T]) }\nfn main() -> (T, T) { let a: T = .node(kids: [.leaf(n: 1), .leaf(n: 2)])\nvar b = a\nmatch b {\n.leaf(n) => { }\n.node(kids) => { var k = kids\nk[0] = .leaf(n: 9)\nb = .node(kids: k) }\n}\nreturn (a, b) }",
        // a constant box written through twice
        "let k: N = N(v: 1, next: N(v: 2, next: none))\nfn bump() -> N { var b = k\nb.v += 1\nif b.next != none { b.next.v += 1 }\nreturn b }\nfn main() -> (N, N, N) { return (bump(), bump(), k) }",
        // inout an item of a list of boxes
        "fn bump(n: inout N) { n.v += 1\nif n.next != none { n.next.v += 10 } }\nfn main() -> ([N], [N]) { let a = N(v: 1, next: N(v: 2, next: none))\nlet xs = [a, a]\nvar ys = xs\nbump(&ys[1])\nbump(&ys[1])\nreturn (xs, ys) }",
        // a record field that is a box, copied and changed
        "record W { n: N, k: int }\nfn main() -> (W, W) { let a = W(n: N(v: 1, next: none), k: 0)\nvar b = a\nb.n.v = 7\nreturn (a, b) }",
        // a box held twice in a tuple
        "fn main() -> (N, (N, N)) { let a = N(v: 1, next: none)\nvar t = (a, a)\nt.0.v = 3\nreturn (a, t) }",
    ] {
        same(&format!("{chain}{body}"));
    }
}

#[test]
fn equality_of_optional_and_union_pointers_inside_lists_records_and_boxes() {
    for src in [
        "record P { a: String?, b: [int]? }\nfn main() -> (bool, bool, bool) { let x = [P(a: \"a\", b: none), P(a: none, b: [1])]\nlet y = [P(a: \"a\", b: none), P(a: \"q\", b: [1])]\nlet z = [P(a: \"a\", b: none), P(a: none, b: none)]\nreturn (x == y, x == z, x == x) }",
        "union U { a(s: String?), b }\nfn main() -> (bool, bool) { let x: [U] = [.a(s: \"x\"), .a(s: none)]\nlet y: [U] = [.a(s: \"x\"), .a(s: \"y\")]\nreturn (x == y, x != y) }",
        "record N { v: String?, next: N? }\nfn main() -> (bool, bool) { let x = N(v: \"a\", next: N(v: none, next: none))\nlet y = N(v: \"a\", next: N(v: \"b\", next: none))\nreturn (x == y, y == y) }",
        "fn main() -> (bool, bool) { let x: [[String]?] = [[\"a\"], none, [\"c\"]]\nlet y: [[String]?] = [[\"a\"], [\"b\"], [\"c\"]]\nreturn (x == y, x.contains(y[0])) }",
        "fn main() -> (int?, bool) { let x: [String?] = [\"a\", none]\nreturn (x.indexOf(\"b\"), x.contains(none)) }",
    ] {
        same(src);
    }
}

#[test]
fn keys_and_finds_over_boxes_optionals_and_overlapping_union_slots() {
    for src in [
        "union L { nil, cons(h: f64, t: L) }\nfn main() -> (int, bool, bool) { var m: [L: int] = []\nm[.cons(h: nan, t: .nil)] = 1\nm[.cons(h: nan, t: .nil), default: 0] += 1\nm[.cons(h: 0.0, t: .nil)] = 5\nm[.cons(h: -0.0, t: .nil), default: 0] += 1\nreturn (m.count, m.contains(.nil), m.contains(.cons(h: nan, t: .nil))) }",
        "fn main() -> (int, bool, bool) { var s = Set<[String?]>()\ns.insert([\"a\", none])\ns.insert([\"a\", none])\ns.insert([\"a\", \"b\"])\nreturn (s.count, s.contains([\"a\", \"b\"]), s.contains([none, none])) }",
        "union U { a(s: String), b(xs: [int]), c(n: int), d(x: f64) }\nfn main() -> (bool, int?, bool) { let xs: [U] = [.a(s: \"x\"), .b(xs: [1]), .c(n: 1), .d(x: nan), .d(x: 1.0)]\nreturn (xs.contains(.d(x: nan)), xs.indexOf(.b(xs: [1])), xs == xs) }",
        "union U { a(s: String), b(xs: [int]), c(n: int) }\nfn main() -> (int, bool) { var s = Set<U>()\ns.insert(.a(s: \"\"))\ns.insert(.b(xs: []))\ns.insert(.c(n: 0))\ns.insert(.a(s: \"\"))\nreturn (s.count, s.contains(.b(xs: []))) }",
        "record N { v: f64, next: N? }\nfn main() -> (int, bool) { var s = Set<N>()\ns.insert(N(v: nan, next: N(v: -0.0, next: none)))\ns.insert(N(v: nan, next: N(v: 0.0, next: none)))\nreturn (s.count, s.contains(N(v: nan, next: N(v: 0.0, next: none)))) }",
    ] {
        same(src);
    }
}

#[test]
fn boxes_through_inout_optionals_and_closures() {
    for src in [
        "record N { v: int, next: N? }\nfn bump(n: inout N?) { if n != none { n.v += 1 } }\nfn main() -> (N?, N?) { let a: N? = N(v: 1, next: none)\nvar b = a\nbump(&b)\nbump(&b)\nreturn (a, b) }",
        "union T { leaf(n: int), node(l: T, r: T) }\nfn inc(t: T) -> T { match t {\n.leaf(n) => { return .leaf(n: n + 1) }\n.node(l, r) => { return .node(l: inc(l), r: inc(r)) }\n} }\nfn main() -> (T, T) { let a: T = .node(l: .leaf(n: 1), r: .leaf(n: 2))\nlet b = inc(a)\nreturn (a, b) }",
    ] {
        same(src);
    }
}

/// Runs `main` of `src` on the LIR engine on its own thread; true when it finishes in 20 s.
fn finishes(src: &str) -> bool {
    let c = bench_check::check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let p = run_common::lowered(&c, "main").expect("lowers");
        let big = Budget {
            steps: 100_000_000,
            depth: 100,
            cells: 100_000_000,
        };
        let r = lir_run(&c, &p, "main", Vec::new(), big).expect("compiled");
        let _ = tx.send(account_n(&r));
    });
    rx.recv_timeout(std::time::Duration::from_secs(20)).is_ok()
}

const DAG: &str = "bench 1\nunion T { leaf(n: int), node(l: T, r: T) }\nfn main() -> bool { var t: T = .leaf(n: 1)\nfor i in 0 ..< 40 { t = .node(l: t, r: t) }\nvar u: T = .leaf(n: 1)\nfor i in 0 ..< 40 { u = .node(l: u, r: u) }\nreturn ";

/// A doubling DAG (a value sharing a child twice at every level) compared with itself: a type
/// with no float is equal to itself under `==` too, so the walk skips identical pointers and does
/// not visit all 2^40 paths. bench-rt skips pairs it has seen.
#[test]
fn a_doubling_dag_compares_to_itself_without_visiting_every_path() {
    assert!(finishes(&format!("{DAG}t == t }}\n")), "t == t did not finish in 20 s");
}

/// Two separate doubling DAGs: no pointer is shared across them, so only a memo of the pairs seen
/// (bench-rt's) avoids the 2^40 paths.
#[test]
fn two_distinct_doubling_dags_compare_without_visiting_every_path() {
    assert!(finishes(&format!("{DAG}t == u }}\n")), "t == u did not finish in 20 s");
}

/// The memo skips a pair it has seen and nothing else: IEEE (a `nan` leaf makes a DAG unequal to
/// itself and to a copy), a difference at the bottom of one path, equal copies of every size, and
/// the same walk in SameValueZero, all as bench-eval answers.
#[test]
fn the_pair_memo_changes_no_answer() {
    let dag = |leaf: &str, n: u32, name: &str| {
        format!("var {name}: T = .leaf(n: {leaf})\nfor i in 0 ..< {n} {{ {name} = .node(l: {name}, r: {name}) }}\n")
    };
    for (a, b, n) in [
        ("1.0", "1.0", 40),
        ("1.0", "2.0", 40),
        ("nan", "nan", 40),
        ("-0.0", "0.0", 40),
        ("1.0", "1.0", 3),
        ("1.0", "2.0", 7),
        ("nan", "nan", 6),
        ("1.0", "1.0", 0),
    ] {
        same(&format!(
            "union T {{ leaf(n: f64), node(l: T, r: T) }}\nfn main() -> (bool, bool, bool, bool) {{ {}{}\
             return (t == u, t != u, t == t, [t].contains(u)) }}",
            dag(a, n, "t"),
            dag(b, n, "u")
        ));
    }
}

#[test]
fn mutually_recursive_and_tuple_nested_boxes() {
    for src in [
        "union E { num(v: f64), add(p: P) }\nrecord P { l: E, r: E?, tag: String }\nfn main() -> (bool, bool, E, E) { let a: E = .add(p: P(l: .num(v: 1.0), r: .num(v: 2.0), tag: \"x\"))\nlet b: E = .add(p: P(l: .num(v: 1.0), r: .num(v: 2.0), tag: \"x\"))\nlet c: E = .add(p: P(l: .num(v: 1.0), r: none, tag: \"x\"))\nreturn (a == b, a == c, a, c) }",
        "union E { num(v: int), pair(t: (E, E?)) }\nfn main() -> (bool, bool) { let a: E = .pair(t: (.num(v: 1), .num(v: 2)))\nlet b: E = .pair(t: (.num(v: 1), none))\nreturn (a == a, a == b) }",
        "record P { k: String, kids: [P], m: P? }\nfn main() -> (bool, bool, P) { var a = P(k: \"a\", kids: [P(k: \"b\", kids: [], m: none)], m: P(k: \"c\", kids: [], m: none))\nlet b = a\na.kids[0].k = \"z\"\nif a.m != none { a.m.k = \"y\" }\nreturn (a == b, b == b, a) }",
        "record P { k: int, m: P? }\nfn grow(p: inout P, n: int) { if n == 0 { return }\nif p.m == none { p.m = P(k: n, m: none) }\nif p.m != none { grow(&p.m, n - 1) } }\nfn main() -> (P, P) { var a = P(k: 0, m: none)\nlet b = a\ngrow(&a, 4)\nreturn (a, b) }",
    ] {
        same(src);
    }
}

#[test]
fn a_box_changed_while_its_list_is_iterated_and_while_borrowed_by_a_match() {
    for src in [
        "record N { v: int, next: N? }\nfn main() -> ([N], int) { var xs = [N(v: 1, next: none), N(v: 2, next: N(v: 3, next: none))]\nvar s = 0\nfor x in xs { xs[0].v += x.v\nxs[1].v += 1\ns += x.v }\nreturn (xs, s) }",
        "union L { nil, cons(h: int, t: L) }\nfn main() -> (L, int) { var l: L = .cons(h: 1, t: .cons(h: 2, t: .nil))\nvar s = 0\nmatch l {\n.nil => { }\n.cons(h, t) => { l = .cons(h: 10, t: t)\ns += h }\n}\nreturn (l, s) }",
        "record N { v: int, next: N? }\nfn main() -> (N, N?) { var a = N(v: 1, next: N(v: 2, next: none))\nlet keep = a.next\nif a.next != none { a.next.v = 99 }\nreturn (a, keep) }",
    ] {
        same(src);
    }
}

#[test]
fn bytes_inside_keys_and_records() {
    same(
        "record R { b: Bytes, s: String }\nfn main() -> (int, bool, bool) { var s = Set<R>()\ns.insert(R(b: Bytes([1, 2]), s: \"a\"))\ns.insert(R(b: Bytes([1, 2]), s: \"a\"))\ns.insert(R(b: Bytes([1]), s: \"a\"))\nreturn (s.count, s.contains(R(b: Bytes([1]), s: \"a\")), R(b: Bytes([]), s: \"\") == R(b: Bytes([]), s: \"\")) }",
    );
}

#[test]
fn a_wide_pending_stack_grows_and_nested_compares_agree() {
    let items: Vec<String> = (0..300).map(|i| format!("[{i}, {}]", i + 1)).collect();
    let a = items.join(", ");
    let b = items[..299].join(", ") + ", [299, 0]";
    for src in [
        format!("fn main() -> (bool, bool) {{ let a = [{a}]\nlet b = [{b}]\nreturn (a == a, a == b) }}"),
        format!(
            "fn main() -> (bool, bool) {{ let a = [{a}]\nlet b = [{b}]\nreturn ([a].contains(b), [b, a].indexOf(a) == 1) }}"
        ),
    ] {
        same_program(
            &src,
            Budget {
                steps: 4_000_000,
                depth: 60,
                cells: 4_000_000,
            },
        );
    }
}
