//! Maps, sets and `Bytes` on the LIR engine against bench-eval (value, trap kind and span, counts,
//! and with each budget cut one short), with zero blocks live after every result is read out: the
//! forms, copy-on-write, insertion order, SameValueZero keys, maps past the index threshold, and
//! the copies counter.

use crate::lir_common;
use crate::run_common;

use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine, Outcome, Val};
use lir_common::*;
use run_common::lowered;

const B: Budget = Budget {
    steps: 4_000_000,
    depth: 60,
    cells: 400_000,
};

fn same(src: &str) -> String {
    same_program(src, B)
}

#[test]
fn literals_reads_counts_and_membership() {
    for src in [
        "fn main() -> (int?, int?, int, bool, bool) { let m: [String: int] = [\"a\": 1, \"b\": 2]\nreturn (m[\"a\"], m[\"z\"], m.count, m.contains(\"b\"), m.contains(\"q\")) }",
        "fn main() -> [String: int] { let m: [String: int] = []\nreturn m }",
        "fn main() -> (int, [int: [int]]) { let m: [int: [int]] = [1: [1], 2: [], 3: [3, 3]]\nreturn (m.count, m) }",
        "fn main() -> (int, bool) { let s = Set([1, 2, 2, 3, 1])\nreturn (s.count, s.contains(2)) }",
        "fn main() -> Set<String> { return Set([\"x\", \"y\", \"x\"]) }",
    ] {
        same(src);
    }
}

#[test]
fn stores_defaults_removals_and_insertion_order() {
    for src in [
        "fn main() -> [String: int] { var m: [String: int] = []\nm[\"a\"] = 1\nm[\"b\"] = 2\nm[\"a\"] = 3\nm[\"c\", default: 10] += 5\nreturn m }",
        "fn main() -> ([String], [int]) { var m: [String: int] = [\"a\": 1, \"b\": 2, \"c\": 3, \"d\": 4]\nm.remove(\"b\")\nm[\"e\"] = 5\nm.remove(\"zz\")\nreturn (m.keys, m.values) }",
        "fn main() -> int { var m: [String: int] = [\"a\": 1, \"b\": 2]\nvar total = 0\nfor (k, n) in m { total += n * k.chars.count }\nreturn total }",
        "fn main() -> (int, bool, [int]) { var s = Set<int>()\ns.insert(3)\ns.insert(1)\ns.insert(3)\ns.remove(7)\nreturn (s.count, s.contains(1), s.items) }",
        "fn main() -> int { var s = Set<String>()\nfor w in [\"a\", \"b\", \"a\", \"c\"] { s.insert(w) }\nvar n = 0\nfor w in s.items { n += w.chars.count }\nreturn n + s.count }",
        "fn main() -> [String: [String: int]] { var m: [String: [String: int]] = []\nm[\"a\", default: []][\"b\", default: 7] += 1\nm[\"a\", default: []][\"c\", default: 1] += 1\nreturn m }",
        "fn main() -> [String: [int]] { var m: [String: [int]] = []\nm[\"k\", default: []].push(1)\nm[\"k\", default: []].push(2)\nm[\"j\", default: []].push(3)\nreturn m }",
        "record R { m: [String: int], n: int }\nfn main() -> R { var r = R(m: [], n: 0)\nr.m[\"x\"] = 4\nr.m[\"y\", default: 2] *= 3\nreturn r }",
    ] {
        same(src);
    }
}

#[test]
fn copy_on_write_and_inout() {
    for src in [
        "fn main() -> ([String: int], [String: int]) { var m: [String: int] = [\"a\": 1]\nlet c = m\nm[\"x\"] = 2\nm[\"a\"] = 9\nreturn (c, m) }",
        "fn put(m: inout [String: int], k: String) { m[k] = m.count }\nfn main() -> [String: int] { var m: [String: int] = []\nput(&m, \"a\")\nput(&m, \"b\")\nput(&m, \"a\")\nreturn m }",
        "fn main() -> int { var m: [int: int] = []\nfor i in 0 ..< 5 { m[i] = i }\nvar n = 0\nfor (k, v) in m { m[k + 100] = v\nn += 1 }\nreturn n * 1000 + m.count }",
        "fn main() -> ([int], [int]) { var s = Set([1, 2, 3])\nlet before = s.items\ns.insert(4)\ns.remove(1)\nreturn (before, s.items) }",
    ] {
        same(src);
    }
}

#[test]
fn keys_past_the_index_threshold_and_removals_among_them() {
    for src in [
        // 200 keys: lookups use the index, removals drop it, later lookups rebuild it
        "fn main() -> int { var m: [int: int] = []\nfor i in 0 ..< 200 { m[i * 7] = i }\nvar s = 0\nfor i in 0 ..< 200 { s += m[i * 7] ?? 0 }\nreturn s + m.count }",
        "fn main() -> int { var m: [int: int] = []\nfor i in 0 ..< 60 { m[i] = i }\nfor i in 0 ..< 60 { if i % 3 == 0 { m.remove(i) } }\nvar s = 0\nfor (k, v) in m { s += k * v }\nreturn s * 1000 + m.count }",
        "fn main() -> int { var m: [String: int] = []\nfor i in 0 ..< 50 { m[\"key{i}\"] = i }\nvar s = 0\nfor i in 0 ..< 60 { s += m[\"key{i}\"] ?? 100 }\nreturn s }",
        "fn main() -> int { var s = Set<int>()\nfor i in 0 ..< 100 { s.insert(i % 37) }\nvar n = 0\nfor i in 0 ..< 40 { if s.contains(i) { n += 1 } }\nreturn n * 100 + s.count }",
    ] {
        same(src);
    }
}

#[test]
fn keys_compare_as_same_value_zero_and_may_be_records_lists_and_tuples() {
    for src in [
        "fn main() -> (int, int?) { var m: [f64: int] = []\nm[nan] = 1\nm[nan] = 2\nm[0.0] = 3\nm[-0.0] = 4\nreturn (m.count, m[nan]) }",
        "record K { name: String, n: int }\nfn main() -> (int, int?, int?) { var m: [K: int] = []\nm[K(name: \"a\", n: 1)] = 1\nm[K(name: \"b\", n: 1)] = 2\nm[K(name: \"a\", n: 1)] = 3\nreturn (m.count, m[K(name: \"a\", n: 1)], m[K(name: \"c\", n: 1)]) }",
        "fn main() -> (int, int?) { var m: [[int]: int] = []\nm[[1, 2]] = 1\nm[[1, 2]] = 2\nm[[2, 1]] = 3\nm[[]] = 4\nreturn (m.count, m[[1, 2]]) }",
        "fn main() -> (int, int?) { var m: [(String, f64): int] = []\nm[(\"a\", nan)] = 1\nm[(\"a\", nan)] = 2\nm[(\"a\", -0.0)] = 3\nm[(\"a\", 0.0)] = 4\nreturn (m.count, m[(\"a\", nan)]) }",
        "fn main() -> int { var m: [int: int] = []\nfor i in 0 ..< 30 { m[i] = i }\nvar s = Set<[f64]>()\nfor i in 0 ..< 20 { s.insert([f64(i), nan]) }\nfor i in 0 ..< 20 { s.insert([f64(i), nan]) }\nreturn m.count + s.count }",
    ] {
        same(src);
    }
}

#[test]
fn maps_and_sets_compare_without_regard_to_order() {
    for src in [
        "fn main() -> (bool, bool, bool) { let a: [String: int] = [\"a\": 1, \"b\": 2]\nlet b: [String: int] = [\"b\": 2, \"a\": 1]\nlet c: [String: int] = [\"a\": 1, \"b\": 3]\nreturn (a == b, a == c, a != b) }",
        "fn main() -> (bool, bool, bool) { let a = Set([1, 2, 3])\nlet b = Set([3, 2, 1])\nlet c = Set([1, 2])\nreturn (a == b, a == c, c != a) }",
        "fn main() -> (bool, bool) { let a: [String: [f64]] = [\"a\": [nan], \"b\": [1.0]]\nlet b: [String: [f64]] = [\"b\": [1.0], \"a\": [nan]]\nreturn (a == b, a == a) }",
        "fn main() -> bool { var a: [int: int] = []\nvar b: [int: int] = []\nfor i in 0 ..< 40 { a[i] = i }\nfor i in 0 ..< 40 { b[39 - i] = 39 - i }\nreturn a == b }",
        "record P { m: [String: int], s: Set<int> }\nfn main() -> (bool, bool) { let a = P(m: [\"a\": 1], s: Set([1, 2]))\nlet b = P(m: [\"a\": 1], s: Set([2, 1]))\nreturn (a == b, [a] == [b]) }",
    ] {
        same(src);
    }
}

#[test]
fn constants_and_maps_of_boxes() {
    for src in [
        "let M: [String: int] = [\"k\": 1, \"j\": 2]\nlet T: [int: bool] = [1: true, 2: false]\nfn main() -> (int?, int, bool?) { return (M[\"k\"], M.count, T[2]) }",
        "let M: [String: [int]] = [\"k\": [1, 2], \"j\": []]\nfn main() -> [String: [int]] { var m = M\nm[\"k\"] = [9]\nm[\"z\", default: []].push(1)\nreturn m }",
        "union L { nil, cons(h: int, t: L) }\nfn main() -> (int, int) { var m: [String: L] = []\nm[\"a\"] = .cons(h: 1, t: .nil)\nm[\"b\"] = .cons(h: 2, t: .cons(h: 3, t: .nil))\nvar n = 0\nfor (k, v) in m { match v {\n.nil => { n += 100 }\n.cons(h, t) => { n += h }\n} }\nreturn (n, m.count) }",
    ] {
        same(src);
    }
}

#[test]
fn bytes_literal_constructor_count_index_for_plus_and_equality() {
    for src in [
        "fn main() -> (int, u8, bool) { let b = Bytes([1, 2, 3])\nreturn (b.count, b[1], b == Bytes([1, 2, 3])) }",
        "fn main() -> int { let b = Bytes([10, 20, 30])\nvar s = 0\nfor x in b { s += int(x) }\nreturn s }",
        "fn main() -> Bytes { return Bytes([1, 2]) + Bytes([3]) }",
        "fn main() -> (bool, bool) { return (Bytes([1]) == Bytes([2]), Bytes([]) == Bytes([])) }",
        "fn main() -> int { let b = Bytes([1])\nlet i = 3\nreturn int(b[i]) }",
        "fn main() -> Bytes { var b = Bytes([1, 2, 3])\nb[1] = 9\nreturn b }",
    ] {
        same(src);
    }
}

// ---- the counters ----

fn run_main(src: &str) -> (Val, u32, Option<u32>) {
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = lowered(&c, "main").expect("lowers");
    let mut e = LirEngine::new(&p, &["main"]).expect("compiled").with_checked(&c);
    let run = e.execute("main", Vec::new(), B);
    let Ok(Outcome::Value(v)) = run.result else {
        panic!("{src}: {:?}", run.result)
    };
    (v, e.copies(), e.live_blocks())
}

#[test]
fn an_insert_loop_copies_nothing_and_a_change_to_a_shared_map_copies_it_once() {
    let (_, copies, live) =
        run_main("fn main() -> int { var m: [int: int] = []\nfor i in 0 ..< 100000 { m[i] = i }\nreturn m.count }");
    assert_eq!((copies, live), (0, Some(0)), "a map held once is changed where it lies");
    let (_, copies, live) = run_main(
        "fn main() -> ([int: int], [int: int]) { var m: [int: int] = []\nfor i in 0 ..< 50 { m[i] = i }\nlet c = m\nm[7] = 70\nm[8] = 80\nreturn (c, m) }",
    );
    assert_eq!(
        (copies, live),
        (1, Some(0)),
        "one copy for the first change, none for the next"
    );
    let (_, copies, _) = run_main(
        "fn main() -> int { var m: [int: [int]] = []\nfor i in 0 ..< 10 { m[i] = [i] }\nlet c = m\nm[3, default: []].push(1)\nreturn c.count + m.count }",
    );
    assert_eq!(copies, 2, "the shared map, then the list inside it");
}

#[test]
fn float_keys_past_the_threshold_still_meet_as_same_value_zero() {
    for src in [
        "fn main() -> (int, int?, int?, int?) { var m: [f64: int] = []\nfor i in 0 ..< 30 { m[f64(i)] = i }\nm[nan] = 100\nm[-0.0] = 200\nm[nan] = 300\nm[0.0] = 400\nreturn (m.count, m[nan], m[0.0], m[-0.0]) }",
        "fn main() -> (int, bool) { var s = Set<(String, f64)>()\nfor i in 0 ..< 40 { s.insert((\"k{i % 7}\", f64(i % 5))) }\ns.insert((\"k0\", nan))\ns.insert((\"k0\", nan))\nreturn (s.count, s.contains((\"k1\", 1.0))) }",
    ] {
        same(src);
    }
}

fn entries(pairs: &[(&str, i64)]) -> Val {
    let mut m: wb_base::OrderedMap<bench_rt::Key, Val> = wb_base::OrderedMap::new();
    for (k, v) in pairs {
        m.insert(bench_rt::Key(Val::str(k)), Val::Int(*v));
    }
    Val::Map(std::rc::Rc::new(m))
}

fn order_of(v: &Val) -> Vec<(String, i64)> {
    let Val::Map(m) = v else { panic!("{v:?}") };
    m.iter()
        .map(|(k, x)| match (&k.0, x) {
            (Val::Str(s), Val::Int(i)) => (s.to_string(), *i),
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_map_crosses_the_codec_both_ways_in_insertion_order_and_after_removals() {
    let src = "bench 1\nfn same(m: [String: int]) -> [String: int] { return m }\nfn drop(m: inout [String: int], k: String) { m.remove(k) }\nfn add(m: inout [String: int], k: String) { m[k] = m.count }\n";
    let c = bench_check::check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = bench_ir::lower(&c, &["same", "drop", "add"]).expect("lowers");
    let mut e = LirEngine::new(&p, &["same", "drop", "add"])
        .expect("compiled")
        .with_checked(&c);
    // 40 keys, in no sorted or hashed order, past the index threshold
    let names: Vec<String> = (0..40).map(|i| format!("k{}", (i * 17) % 40)).collect();
    let pairs: Vec<(&str, i64)> = names.iter().enumerate().map(|(i, n)| (n.as_str(), i as i64)).collect();
    let want = order_of(&entries(&pairs));
    let run = e.execute("same", vec![entries(&pairs)], B);
    let Ok(Outcome::Value(v)) = run.result else {
        panic!("{:?}", run.result)
    };
    assert_eq!(order_of(&v), want, "written, read in the order given");
    assert_eq!(e.live_blocks(), Some(0));
    // removals keep the order of the rest
    let run = e.execute("drop", vec![entries(&pairs), Val::str("k17")], B);
    assert!(matches!(run.result, Ok(Outcome::Value(_))), "{:?}", run.result);
    let after = order_of(&e.inouts()[0].1);
    let mut expect = want.clone();
    expect.retain(|(k, _)| k != "k17");
    assert_eq!(after, expect);
    assert_eq!(e.live_blocks(), Some(0));
    // an added key goes last
    let run = e.execute("add", vec![entries(&pairs), Val::str("zz")], B);
    assert!(matches!(run.result, Ok(Outcome::Value(_))), "{:?}", run.result);
    let after = order_of(&e.inouts()[0].1);
    assert_eq!(after.last(), Some(&("zz".to_string(), 40)));
    assert_eq!(after.len(), 41);
}

/// The bytes of the chunks a run of `main` asked the host for, and the blocks it left live.
fn region_after(src: &str) -> (u32, u32) {
    use bench_lir::{Const, Machine, NoImports};
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = lowered(&c, "main").expect("lowers");
    let lir = bench_lir::lower::lower(&p, &["main"]).expect("compiled");
    let mut m = Machine::new(&lir);
    m.begin(Budget {
        steps: 100_000_000,
        depth: 60,
        cells: 100_000_000,
    });
    let base = m.region_mut().chunk(256).unwrap();
    m.region_mut().write_u32(base, 0);
    let wrapper = lir.find_func("entry$main").unwrap();
    let r = m.call(
        wrapper,
        &[Const::I32(base as i32), Const::I32(base as i32 + 64)],
        &mut NoImports,
    );
    assert!(r.is_ok(), "{r:?}");
    let total = m.region().chunks().iter().map(|(_, len)| *len).sum();
    (total, m.region().live_blocks())
}

#[test]
fn dropped_maps_free_their_index_blocks() {
    let prog = |n: u32| {
        format!(
            "fn main() -> int {{ var n = 0\nfor i in 0 ..< {n} {{ var m: [int: int] = []\nfor j in 0 ..< 40 {{ m[j] = j }}\nlet c = m\nm[1000] = 1\nn += (m[5] ?? 0) + (c[39] ?? 0) }}\nreturn n }}"
        )
    };
    let (few, live_few) = region_after(&prog(20));
    let (many, live_many) = region_after(&prog(800));
    // The 800 passes ask for no more memory than the 20: each pass's blocks, indexes included,
    // are back on the free lists for the next.
    assert_eq!(few, many, "an index block leaked");
    assert_eq!((live_few, live_many), (0, 0), "every value block is freed");
}

// ---- how many times a key is hashed ----

/// Counts entries of the LIR functions whose names start with one of the given prefixes.
struct Entries(Vec<u64>);

impl bench_lir::interp::Imports for Entries {
    fn call(&mut self, import: &bench_lir::Import, args: &[bench_lir::Const]) -> Result<Vec<bench_lir::Const>, String> {
        match (import.name.as_str(), args) {
            ("entered", [bench_lir::Const::I32(i)]) => {
                self.0[*i as usize] += 1;
                Ok(vec![])
            }
            _ => Err(format!("no import {}", import.name)),
        }
    }
}

/// Runs `main` and returns, per name prefix, how many times a function so named was entered.
fn entries_of(src: &str, names: &[&str]) -> Vec<u64> {
    use bench_lir::{Callee, Const, Import, Machine, Operand, ScalarTy, Stmt};
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = lowered(&c, "main").expect("lowers");
    let mut lir = bench_lir::lower::lower(&p, &["main"]).expect("compiled");
    let counter = lir.add_import(Import {
        module: "env".into(),
        name: "entered".into(),
        params: vec![ScalarTy::I32],
        results: vec![],
    });
    for f in lir.funcs.iter_mut() {
        if let Some(i) = names.iter().position(|n| f.name.starts_with(n)) {
            let body = f.body.0 as usize;
            f.blocks[body].insert(
                0,
                Stmt::Call {
                    dsts: vec![],
                    callee: Callee::Import(counter),
                    args: vec![Operand::Const(Const::I32(i as i32))],
                },
            );
        }
    }
    let mut m = Machine::new(&lir);
    m.begin(B);
    let base = m.region_mut().chunk(256).unwrap();
    m.region_mut().write_u32(base, 0);
    let wrapper = lir.find_func("entry$main").unwrap();
    let mut host = Entries(vec![0; names.len()]);
    let r = m.call(
        wrapper,
        &[Const::I32(base as i32), Const::I32(base as i32 + 64)],
        &mut host,
    );
    assert!(r.is_ok(), "{r:?}");
    host.0
}

#[test]
fn a_missing_key_is_hashed_once_and_a_growing_index_hashes_no_key_again() {
    // 9 inserts scan; the 10th builds the index (9 keys hashed) and hashes its own key; each
    // later insert hashes its key once, however many times the index doubles.
    let n = 300;
    let src = format!(
        "fn main() -> int {{ var m: [String: int] = []\nfor i in 0 ..< {n} {{ m[\"k{{i}}\"] = i }}\nreturn m.count }}"
    );
    let got = entries_of(&src, &["str_hash", "map_find", "map_index"]);
    assert_eq!(got, vec![n, 0, 1], "str_hash, map_find, map_index entries");
    // A store to a key the map holds hashes it once, as an insert does (the build hashes the 9
    // keys the first 9 stores scanned).
    let src = format!(
        "fn main() -> int {{ var m: [String: int] = []\nfor i in 0 ..< {n} {{ m[\"k{{i % 20}}\"] = i }}\nreturn m.count }}"
    );
    let got = entries_of(&src, &["str_hash", "map_find", "map_index"]);
    assert_eq!(got, vec![n, 0, 1], "str_hash, map_find, map_index entries");
}

#[test]
fn an_index_grown_through_doublings_removals_and_copies_agrees_with_bench_eval() {
    for src in [
        // growth from 16 slots to 1024, with lookups between the inserts
        "fn main() -> int { var m: [String: int] = []\nvar s = 0\nfor i in 0 ..< 400 { m[\"k{i}\"] = i\ns += m[\"k{i / 2}\"] ?? 1000 }\nreturn s + m.count }",
        // a removal drops the index; the next insert rebuilds it, and growth continues from there
        "fn main() -> ([String], int) { var m: [String: int] = []\nfor i in 0 ..< 40 { m[\"k{i}\"] = i }\nm.remove(\"k3\")\nfor i in 40 ..< 90 { m[\"k{i}\"] = i }\nm[\"k3\"] = 3\nvar s = 0\nfor i in 0 ..< 90 { s += m[\"k{i}\"] ?? 0 }\nreturn (m.keys, s) }",
        // a copy has no index: its first store builds one, the original keeps its own
        "fn main() -> (int, int, int?, int?) { var m: [String: int] = []\nfor i in 0 ..< 30 { m[\"k{i}\"] = i }\nvar c = m\nfor i in 30 ..< 70 { c[\"k{i}\"] = i }\nm[\"k5\"] = 50\nreturn (m.count, c.count, m[\"k60\"], c[\"k5\"]) }",
        // sets, and a default: place, through the same slot
        "fn main() -> (int, int) { var s = Set<String>()\nvar m: [int: int] = []\nfor i in 0 ..< 200 { s.insert(\"w{i % 70}\")\nm[i % 50, default: 0] += i }\nreturn (s.count, m[7] ?? 0) }",
    ] {
        same(src);
    }
}

// ---- a change through a `default:` place ----

#[test]
fn a_change_through_a_default_place_looks_the_key_up_once() {
    // 300 changes to 20 keys: one find each, and a slot only for the 20 keys added.
    let n = 300;
    for (what, src) in [
        (
            "a field of the entry",
            format!(
                "record S {{ n: int, m: int }}\nfn main() -> int {{ var st: [String: S] = []\nfor i in 0 ..< {n} {{ st[\"k{{i % 20}}\", default: S(n: 0, m: 0)].n += 1 }}\nreturn st.count }}"
            ),
        ),
        (
            "the entry itself",
            format!(
                "fn main() -> int {{ var st: [String: int] = []\nfor i in 0 ..< {n} {{ st[\"k{{i % 20}}\", default: 0] += i }}\nreturn st.count }}"
            ),
        ),
        (
            "a push into the entry",
            format!(
                "fn main() -> int {{ var st: [String: [int]] = []\nfor i in 0 ..< {n} {{ st[\"k{{i % 20}}\", default: []].push(i) }}\nreturn st.count }}"
            ),
        ),
        (
            "a field of a map in a record inout",
            format!(
                "record S {{ n: int }}\nrecord St {{ stats: [String: S], other: int }}\nfn bump(st: inout St, k: String) {{ st.stats[k, default: S(n: 0)].n += 1 }}\nfn main() -> int {{ var st = St(stats: [], other: 0)\nfor i in 0 ..< {n} {{ bump(&st, \"k{{i % 20}}\") }}\nreturn st.stats.count }}"
            ),
        ),
    ] {
        let got = entries_of(&src, &["map_find", "map_slot"]);
        assert_eq!(got, vec![n, 20], "{what}: map_find, map_slot entries");
        same(&src);
    }
}

/// Both engines at every steps and cells budget from 0 to the full run's: a cut lands on each
/// lookup, store and charge in turn.
fn every_cut(src: &str) {
    use crate::run_common::*;
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = lowered(&c, "main").expect("lowers");
    let n = tree(&c, "main", Vec::new(), B).counts;
    let cuts = (0..=n.steps)
        .map(|steps| Budget { steps, ..B })
        .chain((0..=n.cells).map(|cells| Budget { cells, ..B }))
        .chain((0..=n.depth).map(|depth| Budget { depth, ..B }));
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

#[test]
fn a_default_place_traps_and_runs_out_where_bench_eval_does() {
    for src in [
        // the arithmetic traps on a missing key: through a field, the default is stored first
        "record S { n: int }\nfn main() -> [String: S] { var m: [String: S] = [\"a\": S(n: 1)]\nm[\"b\", default: S(n: 2147483647)].n += 1\nreturn m }",
        // ... and on a key that is there
        "record S { n: int }\nfn main() -> [String: S] { var m: [String: S] = [\"a\": S(n: 2147483647)]\nm[\"a\", default: S(n: 0)].n += 1\nreturn m }",
        // the entry itself: an arithmetic trap adds no key
        "fn main() -> [String: int] { var m: [String: int] = [\"a\": 1]\nm[\"b\", default: 2147483647] += 1\nreturn m }",
        "fn main() -> [String: int] { var m: [String: int] = [\"a\": 2147483647]\nm[\"a\", default: 0] += 1\nreturn m }",
        // a division by zero, after the default ran
        "fn main() -> [String: int] { var m: [String: int] = []\nlet z = m.count\nm[\"b\", default: 7] /= z\nreturn m }",
        // no trap: added, then present, with counts cut at every point
        "record S { n: int, s: [int] }\nfn main() -> [String: S] { var m: [String: S] = []\nfor i in 0 ..< 3 { m[\"k{i % 2}\", default: S(n: 0, s: [])].n += i\nm[\"k{i % 2}\", default: S(n: 0, s: [])].s.push(i) }\nreturn m }",
        // the value calls a function (no inout): the map cannot change between lookup and store
        "fn three(x: int) -> int { return x * 3 }\nfn main() -> [String: int] { var m: [String: int] = [\"a\": 1]\nm[\"a\", default: 0] += three(2)\nm[\"b\", default: 5] += three(1)\nreturn m }",
        // a default past the index threshold, the map shared (copied by the store)
        "fn main() -> ([int: int], [int: int]) { var m: [int: int] = []\nfor i in 0 ..< 12 { m[i] = i }\nlet c = m\nm[3, default: 0] += 100\nm[40, default: 1] *= 2\nreturn (c, m) }",
    ] {
        every_cut(src);
    }
}

#[test]
fn an_inout_call_or_a_removal_near_a_default_place_keeps_its_order() {
    // The checker refuses a value that may change the place's map (A051); a value may still
    // change another local through `inout`, and the next statement may remove an entry.
    for src in [
        "fn bump(m: inout [String: int]) -> int { m.remove(\"a\")\nm[\"z\"] = 9\nreturn 1 }\nfn main() -> ([String: int], [String: int]) { var m: [String: int] = [\"a\": 1, \"b\": 2, \"c\": 3]\nvar o = m\nm[\"c\", default: 0] += bump(&o)\nm[\"y\", default: 4] += bump(&o)\nreturn (m, o) }",
        "record S { n: int }\nfn main() -> [String: S] { var m: [String: S] = [\"a\": S(n: 1), \"b\": S(n: 2)]\nlet k = \"b\"\nm[k, default: S(n: 0)].n += 1\nm.remove(\"a\")\nm[k, default: S(n: 0)].n += 10\nreturn m }",
        // a default that changes the map runs only when the key is missing, before it is added
        "fn bump(m: inout [String: int]) -> int { m.remove(\"a\")\nreturn 1 }\nfn main() -> [String: int] { var m: [String: int] = [\"a\": 1, \"b\": 2, \"c\": 3]\nm[\"d\", default: bump(&m)] += 1\nm[\"c\", default: bump(&m)] += 1\nreturn m }",
    ] {
        every_cut(src);
    }
}

#[test]
fn a_removal_between_the_lookup_and_the_store_ends_the_known_position() {
    // No source program puts one there (the checker refuses a value that may change the map), so
    // the IR is changed by hand: the removal of an earlier key moves to just after the key test,
    // where it moves the entry the test found. bench-ir's own interpreter is the reference.
    use crate::run_common::*;
    use bench_ir::{ChangeOp, ExprKind, StmtKind};
    let src = "record S { n: int }\nfn main() -> [String: S] { var m: [String: S] = [\"a\": S(n: 1), \"b\": S(n: 2)]\nm[\"b\", default: S(n: 0)].n += 10\nm.remove(\"a\")\nreturn m }";
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = lowered(&c, "main").expect("lowers");
    let fi = p.funcs.iter().position(|f| f.name == "main").expect("main");
    let f = &mut p.funcs[fi];
    let body = f.body.index();
    let stmts = f.blocks[body].clone();
    let test = stmts
        .iter()
        .position(|s| {
            matches!(&f.stmts[s.index()].kind, StmtKind::Let(_, e) if matches!(f.exprs[e.index()].kind, ExprKind::KeyMissing { .. }))
        })
        .expect("a key test");
    let removal = stmts
        .iter()
        .position(|s| {
            matches!(
                &f.stmts[s.index()].kind,
                StmtKind::Change {
                    op: ChangeOp::Remove,
                    ..
                }
            )
        })
        .expect("a removal");
    let moved = f.blocks[body].remove(removal);
    f.blocks[body].insert(test + 1, moved);
    let want = ir(&c, &p, "main", Vec::new(), B);
    let got = lir_run(&c, &p, "main", Vec::new(), B).expect("compiled");
    assert!(
        agree_n(&want, &got),
        "\n  ir  {}\n  lir {}",
        account_n(&want),
        account_n(&got)
    );
}

/// A builder's name-keyed list read by a key the Program declares (`p.op[name]`) gives the value
/// itself, not an optional (`[name.read]`): the FM synth's `step` read a found flag as its
/// record's first field, which gave `5e-324` for an `f64` and an address outside memory for a
/// string (`N004 … Internal`, fm67). The value may be a record, a string or an optional.
#[test]
fn a_declared_keys_read_is_the_value_not_an_optional() {
    let builder = "pub name Op\npub name Env\npub name Knob\nrecord Spec { level: f64, env: Env, tag: String, bend: f64? }\nrecord Adsr { attack: f64, decay: f64 }\npub builder Fm { env: [Env: Adsr max 8], op: [Op: Spec max 8], hint: [Knob: f64? max 8] }\npub language Fm {}\npub let patch = Fm()\n  .env(slow, attack: 0.5, decay: 0.25)\n  .env(fast, attack: 0.125, decay: 2.0)\n  .op(a, level: 2.0, env: fast, tag: \"carrier\", bend: none)\n  .op(m, level: 3.0, env: slow, tag: \"mod\", bend: 1.5)\n  .hint(lo, none)\n  .hint(hi, 4.0)\n";
    for body in [
        "fn main() -> f64 { let p = patch\nreturn p.op[p.op.keys[0]].level }",
        "fn main() -> (f64, f64) { let p = patch\nvar n = 0.0\nvar d = 0.0\nfor k in p.op.keys { let s = p.op[k]\nn += s.level\nd += p.env[s.env].decay }\nreturn (n, d) }",
        "fn main() -> [String] { let p = patch\nreturn p.op.keys.map((k) => p.op[k].tag) }",
        "fn main() -> int { let p = patch\nvar n = 0\nfor k in p.op.keys { if p.op[k].tag == \"mod\" { n += 1 } }\nreturn n }",
        "fn main() -> [f64?] { let p = patch\nreturn p.op.keys.map((k) => p.op[k].bend) }",
        "fn main() -> [f64?] { let p = patch\nreturn p.hint.keys.map((k) => p.hint[k]) }",
    ] {
        same(&format!("{builder}{body}"));
    }
}

/// bench-eval, the IR interpreter and the LIR on `src`: they agree, and the account starts with
/// `want` (`trap capacity`, or `value`).
fn map_max(src: &str, want: &str) {
    let account = same(src);
    assert!(account.starts_with(want), "{src}\n  {account}");
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let t = run_common::tree(&c, "main", Vec::new(), B);
    let i = run_common::ir(&c, &p, "main", Vec::new(), B);
    assert_eq!(run_common::account(&t), run_common::account(&i), "{src}");
}

#[test]
fn a_new_key_past_a_maps_max_traps_capacity() {
    for src in [
        // a plain store, and one through a constant `max`
        "fn main() -> int { var m: [String: int max 2] = []\nm[\"a\"] = 1\nm[\"b\"] = 2\nm[\"c\"] = 3\nreturn m.count }",
        "let CAP: int = 1\nfn main() -> int { var m: [int: int max CAP] = [0: 0]\nm[1] = 1\nreturn m.count }",
        "fn main() -> int { var m: [int: int max 0] = []\nm[1] = 1\nreturn m.count }",
        // an entry added by `default:`, through `+=`, `push` and `inout`
        "fn main() -> int { var m: [String: int max 1] = [\"a\": 1]\nm[\"b\", default: 0] += 1\nreturn m.count }",
        "fn main() -> int { var m: [String: [int] max 1] = [\"a\": [1]]\nm[\"b\", default: []].push(2)\nreturn m.count }",
        "fn up(n: inout int) { n += 1 }\nfn main() -> int { var m: [String: int max 1] = [\"a\": 1]\nup(&m[\"b\", default: 0])\nreturn m.count }",
        // inside another map, a record and a list, and through an `inout` parameter
        "fn main() -> int { var m: [String: [String: int max 1] max 4] = []\nm[\"a\", default: []][\"b\"] = 1\nm[\"a\", default: []][\"c\"] = 1\nreturn m.count }",
        "fn main() -> int { var m: [String: [String: int] max 1] = []\nm[\"a\", default: []][\"b\"] = 1\nm[\"z\", default: []][\"c\"] = 1\nreturn m.count }",
        "record R { m: [int: int max 2] }\nfn main() -> int { var r = R(m: [])\nfor i in 0 ..< 5 { r.m[i] = i }\nreturn r.m.count }",
        "fn main() -> int { var xs: [[int: int max 1]] = [[1: 1]]\nxs[0][2] = 2\nreturn xs.count }",
        "fn put(m: inout [int: int max 2], k: int) { m[k] = k }\nfn main() -> int { var m: [int: int max 2] = []\nfor i in 0 ..< 3 { put(&m, i) }\nreturn m.count }",
        // past the size where lookups go through the index
        "fn main() -> int { var m: [int: int max 40] = []\nfor i in 0 ..< 50 { m[i] = i }\nreturn m.count }",
        // the same key walked twice in one loop body
        "fn main() -> int { var m: [int: int max 3] = []\nfor i in 0 ..< 9 { m[i, default: 0] += 1\nm[i, default: 0] += 1 }\nreturn m.count }",
    ] {
        map_max(src, "trap capacity");
    }
}

#[test]
fn a_full_map_still_changes_its_entries_and_takes_a_key_after_a_removal() {
    for src in [
        "fn main() -> int { var m: [String: int max 2] = [\"a\": 1, \"b\": 2]\nm[\"a\"] = 7\nm[\"b\", default: 0] += 1\nreturn m[\"a\", default: 0] * 10 + m[\"b\", default: 0] }",
        "fn main() -> [int] { var m: [int: int max 2] = [1: 1, 2: 2]\nm.remove(1)\nm[3] = 3\nreturn m.keys }",
        "fn main() -> int { var m: [int: int max 50] = []\nfor i in 0 ..< 50 { m[i] = i }\nfor i in 0 ..< 50 { m[i, default: 0] += 1 }\nreturn m.count }",
        // a smaller `max` widens, and the widened copy takes more
        "fn main() -> (int, int) { let a: [int: int max 1] = [1: 1]\nvar b: [int: int max 3] = a\nb[2] = 2\nvar c: [int: int] = a\nfor i in 0 ..< 9 { c[i] = i }\nreturn (b.count, c.count) }",
        "fn main() -> (bool, bool) { let a: [int: int max 1] = [1: 1]\nlet b: [int: int] = [1: 1]\nreturn (a == b, b != a) }",
        // lists that differ only in `max` compare, and join with `+`
        "fn main() -> (bool, bool, [int max 4], [int]) { let a: [int max 4] = [1]\nlet b: [int] = [1]\nlet c: [int max 2] = [1]\nreturn (a == b, c != a, a + b, b + c) }",
        // a `max` past 32 bits does not wrap round to a small one
        "fn main() -> int { var m: [int: int max 4294967296] = []\nm[1] = 1\nvar xs: [int max 4294967296] = []\nxs.push(1)\nreturn m.count + xs.count }",
    ] {
        map_max(src, "value");
    }
}

#[test]
fn equality_ignores_a_max_at_every_depth() {
    for (a, ta, b, tb) in [
        ("[1: 1]", "[int: int max 1]", "[1: 1]", "[int: int]?"),
        ("[1: 1]", "[int: int max 1]?", "[1: 1]", "[int: int max 2]?"),
        (
            "([1: 1], 1)",
            "([int: int max 1], int)",
            "([1: 1], 1)",
            "([int: int], int)",
        ),
        ("([1], 1)", "([int max 1], int)", "([1], 1)", "([int], int)?"),
        ("[[1]]", "[[int max 1]]", "[[1]]", "[[int]]"),
        (
            "[1: [2: 3]]",
            "[int: [int: int max 1] max 2]",
            "[1: [2: 3]]",
            "[int: [int: int]]",
        ),
        (
            "[1: [(1, [1])]]",
            "[int: [(int, [int max 4])] max 2]",
            "[1: [(1, [1])]]",
            "[int: [(int, [int])]]",
        ),
        ("Set([[1]])", "Set<[int max 1]>", "Set([[1]])", "Set<[int]>"),
    ] {
        let src = format!(
            "fn main() -> (bool, bool, bool) {{ let a: {ta} = {a}\nlet b: {tb} = {b}\nreturn (a == b, b == a, a != b) }}"
        );
        map_max(&src, "value (true, true, false)");
    }
}
