//! rev56e's probes of maps, sets and list changes: random operation scripts against bench-eval
//! (values, traps, counts, every cut budget), plus targeted cases.

mod lir_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_rt::Budget;
use lir_common::*;

const B: Budget = Budget {
    steps: 40_000_000,
    depth: 60,
    cells: 4_000_000,
};

struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// A script of map operations over a key space of `space` keys, with copies taken and changed.
fn script(seed: u64, ops: usize, space: u64, string_keys: bool) -> String {
    let mut r = Lcg(seed);
    let key = |r: &mut Lcg| {
        let k = r.next(space);
        if string_keys {
            format!("\"k{}\"", k * 7919)
        } else {
            format!("{}", k * 1024)
        }
    };
    let kt = if string_keys { "String" } else { "int" };
    let mut s = format!(
        "fn main() -> (int, [{kt}], [int], [{kt}: int], [{kt}: int]) {{\nvar m: [{kt}: int] = []\nvar c: [{kt}: int] = []\nvar acc = 0\n"
    );
    for i in 0..ops {
        let k = key(&mut r);
        match r.next(9) {
            0..=2 => s += &format!("m[{k}] = {i}\n"),
            3 => s += &format!("m.remove({k})\n"),
            4 => s += &format!("acc += m[{k}] ?? -1\n"),
            5 => s += &format!("m[{k}, default: 5] += {i}\n"),
            6 => s += &format!("if m.contains({k}) {{ acc += 1 }}\n"),
            7 => s += "c = m\n",
            _ => s += &format!("c[{k}] = {i}\nc.remove({})\n", key(&mut r)),
        }
    }
    s += "return (acc, m.keys, m.values, m, c)\n}";
    s
}

#[test]
fn random_map_scripts_int_keys() {
    for seed in 0..120 {
        let ops = 30 + (seed as usize % 7) * 40;
        same_program(&script(seed, ops, 5 + seed % 40, false), B);
    }
}

#[test]
fn random_map_scripts_string_keys() {
    for seed in 0..60 {
        let ops = 30 + (seed as usize % 7) * 40;
        same_program(&script(1000 + seed, ops, 5 + seed % 40, true), B);
    }
}

/// A set script with copies and removals across the threshold.
#[test]
fn random_set_scripts() {
    for seed in 0..60u64 {
        let mut r = Lcg(seed + 77);
        let mut s =
            String::from("fn main() -> (int, [int], [int]) {\nvar s = Set<int>()\nvar c = Set<int>()\nvar acc = 0\n");
        for _ in 0..(40 + seed as usize * 3) {
            let k = r.next(30);
            match r.next(6) {
                0..=2 => s += &format!("s.insert({k})\n"),
                3 => s += &format!("s.remove({k})\n"),
                4 => s += &format!("if s.contains({k}) {{ acc += 1 }}\n"),
                _ => s += "c = s\n",
            }
        }
        s += "return (acc, s.items, c.items)\n}";
        same_program(&s, B);
    }
}

/// Insert exactly across each index boundary with a lookup after every step, then remove down.
#[test]
fn lookups_after_every_step_across_index_growth_and_shrink() {
    let src = "fn main() -> int { var m: [int: int] = []\nvar acc = 0\nfor i in 0 ..< 130 { m[i * 3] = i\nfor j in 0 ..< i + 1 { acc += m[j * 3] ?? 1000000 }\nacc += m[i * 3 + 1] ?? 7 }\nfor i in 0 ..< 130 { m.remove(i * 3)\nfor j in 0 ..< 130 { acc += m[j * 3] ?? 3 } }\nreturn acc + m.count }";
    same_program(src, B);
}

/// A removal then an insert of the same key, a removed first and last entry, and an emptied map
/// refilled.
#[test]
fn remove_first_last_all_then_refill() {
    for src in [
        "fn main() -> ([int], [int]) { var m: [int: int] = []\nfor i in 0 ..< 20 { m[i] = i }\nm.remove(0)\nm.remove(19)\nm[0] = 100\nm[19] = 190\nreturn (m.keys, m.values) }",
        "fn main() -> ([int], int) { var m: [int: int] = []\nfor i in 0 ..< 20 { m[i] = i }\nfor i in 0 ..< 20 { m.remove(i) }\nfor i in 0 ..< 20 { m[19 - i] = i }\nreturn (m.keys, m[3] ?? -1) }",
        "fn main() -> ([String], int) { var m: [String: [int]] = []\nfor i in 0 ..< 20 { m[\"a{i}\"] = [i, i] }\nlet c = m\nfor i in 0 ..< 20 { m.remove(\"a{i}\") }\nreturn (c.keys, m.count) }",
    ] {
        same_program(src, B);
    }
}

/// A shared map changed through a record field and a list item.
#[test]
fn nested_shared_maps() {
    for src in [
        "record R { m: [int: int] }\nfn main() -> (R, R) { var a = R(m: [])\nfor i in 0 ..< 12 { a.m[i] = i }\nlet b = a\na.m[3] = 33\na.m.remove(4)\nreturn (a, b) }",
        "fn main() -> ([[int: int]], int) { var xs: [[int: int]] = [[], []]\nfor i in 0 ..< 12 { xs[0][i] = i }\nlet ys = xs\nxs[0][1] = 11\nxs[0].remove(2)\nxs[1][5, default: 4] += 1\nreturn (ys + xs, ys[0].count) }",
        "fn main() -> int { var m: [int: [int: int]] = []\nfor i in 0 ..< 12 { m[i, default: []][i * 2, default: 0] += i }\nlet c = m\nm[3, default: []][6, default: 0] += 100\nm.remove(5)\nreturn (c[3] ?? []).count + m.count * 100 + ((m[3] ?? [])[6] ?? 0) }",
    ] {
        same_program(src, B);
    }
}

/// The constants image is the module's and shared by every call of a cached wasm module, while
/// the region is freed between calls: a run must never write into it (a constant map's lookup
/// once stored its index, a pointer into the freed region, in the constant's header, and the next
/// call probed through it: a throw, then a hang).
#[test]
fn a_run_never_writes_the_constants_image() {
    use bench_lir::{Const, Machine, NoImports};
    let entries: Vec<String> = (0..20).map(|i| format!("{}: {}", i * 3, i * 100)).collect();
    let src = format!(
        "let M: [int: int] = [{}]\nlet S: Set<String> = Set([\"a\", \"b\", \"c\", \"d\", \"e\", \"f\", \"g\", \"h\", \"i\", \"j\"])\nfn main() -> int {{ var t = 0\nfor i in 0 ..< 60 {{ t += M[i] ?? 1\nif S.contains(\"e\") {{ t += i }} }}\nreturn t + (M[9] ?? 0) }}",
        entries.join(", ")
    );
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = run_common::lowered(&c, "main").expect("lowers");
    let lir = bench_lir::lower::lower(&p, &["main"]).expect("compiled");
    let mut m = Machine::new(&lir);
    m.begin(B);
    let base = m.region_mut().chunk(256).unwrap();
    m.region_mut().write_u32(base, 0);
    let wrapper = lir.find_func("entry$main").unwrap();
    let r = m.call(
        wrapper,
        &[Const::I32(base as i32), Const::I32(base as i32 + 64)],
        &mut NoImports,
    );
    assert!(r.is_ok(), "{r:?}");
    let now = m
        .region()
        .bytes(bench_lir::region::DATA_BASE, lir.data.len() as u32)
        .expect("the image");
    assert!(now == &lir.data[..], "a run wrote into the constants image");
}

/// Odd key and value types: small ints, bools, chars, optionals, enums, tuples, vectors.
#[test]
fn odd_key_and_value_types() {
    for src in [
        "fn main() -> (int, [bool: bool]) { var m: [bool: bool] = []\nm[true] = false\nm[false] = true\nm[true] = true\nreturn (m.count, m) }",
        "fn main() -> (int, u8?) { var m: [u8: u8] = []\nfor i in 0 ..< 30 { m[u8(i * 7)] = u8(i) }\nm.remove(7)\nreturn (m.count, m[14]) }",
        "fn main() -> int { var s = Set<Char>()\nfor c in \"hello world, hello sets\".chars { s.insert(c) }\nreturn s.count }",
        "fn main() -> (int, int?) { var m: [int?: int] = []\nm[none] = 1\nfor i in 0 ..< 20 { let k: int? = i\nm[k] = i }\nm[none] = 5\nreturn (m.count, m[none]) }",
        "enum C { r, g, b }\nfn main() -> (int, int?) { var m: [C: int] = []\nm[.g] = 1\nm[.r] = 2\nm[.g] = 3\nreturn (m.count, m[.g]) }",
        "fn main() -> (int, int?) { var m: [(int, bool): int] = []\nfor i in 0 ..< 30 { m[(i % 11, i % 2 == 0)] = i }\nreturn (m.count, m[(3, false)]) }",
        "fn main() -> (int, int?) { var m: [vec2: int] = []\nfor i in 0 ..< 30 { m[vec2(f64(i % 7), f64(i % 3))] = i }\nreturn (m.count, m[vec2(1.0, 1.0)]) }",
        "fn main() -> [int: [String: [int]]] { var m: [int: [String: [int]]] = []\nfor i in 0 ..< 12 { m[i % 4, default: []][\"k{i}\", default: []].push(i) }\nreturn m }",
        "fn main() -> (int, [int: int]) { var m: [int: int] = []\nfor i in 0 ..< 20 { m[i] = i }\nlet k = m.keys\nfor x in k { m.remove(x) }\nfor x in k { m[x + 100] = x }\nreturn (m.count, m) }",
        "fn main() -> int { var m: [String: int] = []\nvar t = 0\nfor i in 0 ..< 300 { m[\"{i % 50}\"] = i\nif i % 3 == 0 { m.remove(\"{(i * 7) % 50}\") }\nt += m.count }\nreturn t }",
        "fn main() -> int { var s = Set([\"a\", \"b\"])\nvar t = 0\nfor w in s.items { s.insert(w + \"x\")\nt += 1 }\nreturn t + s.count }",
        "fn main() -> int { var m: [int: int] = [1: 1]\nfor (k, v) in m { m.remove(k)\nm[k * 2] = v }\nreturn m.count }",
    ] {
        same_program(src, B);
    }
}

/// bench-ir's lowering of a store through a map with an optional key, given a plain int (the
/// checker wraps it): the IR does not verify (V204, `Entry` does not fit `[int?: int]`). Not in
/// this commit's code; a refusal at worst, but it is a hole in the IR.
#[test]
fn optional_key_given_a_plain_int_lowers_to_good_ir() {
    for src in [
        "fn main() -> int { var m: [int?: int] = []\nfor i in 0 ..< 3 { m[i] = i }\nreturn m.count }",
        "fn main() -> int { var m: [int?: int] = []\nfor i in 0 ..< 3 { m[i, default: 5] += i }\nreturn m.count + (m[2] ?? 0) }",
        "fn main() -> bool { var m: [int?: int] = []\nlet i = 4\nm[i] = 1\nlet a = m.contains(i)\nm.remove(i)\nreturn a && !m.contains(i) }",
        "fn main() -> int { var m: [String?: [int]] = []\nm[\"k\", default: []].push(3)\nm[\"k\", default: []].push(4)\nreturn (m[\"k\"] ?? []).count }",
    ] {
        same_program(src, B);
    }
}

/// List changes: bad indexes, empty lists, counted items, truncate to every length.
#[test]
fn list_changes_edge_cases() {
    for src in [
        "fn main() -> [int] { var xs = [1, 2, 3]\nxs.swapAt(3, 0)\nreturn xs }",
        "fn main() -> [int] { var xs = [1, 2, 3]\nxs.swapAt(0, -1)\nreturn xs }",
        "fn main() -> [int] { var xs: [int] = []\nxs.swapAt(0, 0)\nreturn xs }",
        "fn main() -> [int] { var xs: [int] = []\nxs.truncate(0)\nxs.truncate(-5)\nreturn xs }",
        "fn main() -> [int] { var xs = [1, 2, 3]\nxs.truncate(3)\nxs.truncate(4)\nreturn xs }",
        "fn main() -> [String] { var xs = [\"a\", \"b\", \"c\"]\nlet ys = xs\nxs.truncate(1)\nxs.swapAt(0, 0)\nreturn ys + xs }",
        "fn main() -> int { var xs = [[1], [2]]\nlet a = xs.removeLast()\nlet b = xs.removeLast()\nlet c = xs.removeLast()\nreturn a.count + b.count + c.count }",
        "fn main() -> int { var xs = [1]\nlet a = xs.removeFirst()\nlet b = xs.removeFirst()\nreturn a + b }",
        "fn main() -> [int] { var m: [String: [int]] = []\nm[\"k\", default: []].swapAt(0, 1)\nreturn m[\"k\"] ?? [] }",
        "fn main() -> int { var b = Bytes([1, 2, 3])\nb.truncate(1)\nlet x = b.removeLast()\nreturn int(x) + b.count }",
        "fn main() -> int { var b = Bytes([1, 2, 3])\nb.swapAt(0, 2)\nlet x = b.removeFirst()\nreturn int(x) }",
        "fn main() -> int { var xs = [1, 2, 3, 4]\nlet i = 1\nxs.swapAt(i, i + 5)\nreturn xs[0] }",
    ] {
        same_program(src, B);
    }
}
