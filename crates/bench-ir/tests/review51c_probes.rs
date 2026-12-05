//! Probes from the independent review of 632f6563 (rev51c): derived fields, inout map defaults,
//! `prepay`. Each program runs under the default budget and every small cut of each budget; the
//! engines must agree exactly.

mod run_common;

use bench_rt::Budget;
use run_common::*;

const DECLS: &str = "record Osc { level: f64 }
record St { osc: Osc, n: int, out gain = osc.level }
pub builder B { t: [int] }
pub language B {
  fn init(p: B) -> St { return St(osc: Osc(level: 0.5), n: 0) }
}
";

fn probe(src: &str) -> Result<String, String> {
    probe_in(DECLS, src)
}

fn probe_in(decls: &str, src: &str) -> Result<String, String> {
    let full_src = format!("bench 1\n{decls}{src}\n");
    let c = bench_check::check_source(&full_src);
    if !c.ok() {
        return Err(format!("does not check: {:?}\n{src}", c.diagnostics));
    }
    let p = lowered(&c, "main").map_err(|e| format!("does not lower: {e}\n{src}"))?;
    let full = Budget::default();
    let mut budgets = vec![full];
    for n in 0..30 {
        budgets.push(Budget { steps: n, ..full });
        budgets.push(Budget {
            depth: n as u32 / 4,
            ..full
        });
        budgets.push(Budget { cells: n, ..full });
    }
    for b in budgets {
        let (t, i) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
        if !agree(&t, &i) {
            return Err(format!(
                "under {b:?}\n  tree {}\n  ir   {}\n{src}",
                account(&t),
                account(&i)
            ));
        }
    }
    Ok(account(&ir(&c, &p, "main", Vec::new(), full)))
}

fn all(srcs: &[&str]) {
    let bad: Vec<String> = srcs.iter().filter_map(|s| probe(s).err()).collect();
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n\n"));
}

/// The value differs: bench-eval walks the place after the outer default is stored, so the inner
/// key is no longer missing and its own default is not stored; the IR decided `missing` before.
#[test]
#[ignore = "red probe: 9fVUHl"]
fn red_probe_inner_default_overwrites_a_key_the_outer_default_holds() {
    all(&[
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: [2: 5]][2, default: 0] += 1\nreturn m[1, default: []][2, default: 0] }",
    ]);
}

/// `prepay` charges a key the walk then does not add (the stored outer default already holds it):
/// cells differ (the IR charges 2, bench-eval 1), and the unused prepaid cell stays in `prepaid`
/// until a later store's key takes it, so that store is charged nothing and a cells budget traps
/// at a different statement. The first program is the clean witness of the over-charge.
#[test]
#[ignore = "red probe: 9fVUHl"]
fn red_probe_prepay_overcharges_and_leaks_into_a_later_store() {
    all(&[
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: [2: 5]][2, default: 0] = 1\nreturn m.count }",
        "fn main() -> int { var m: [int: [int: int]] = []\nvar k: [int: int] = []\nm[1, default: [2: 5]][2, default: 0] = 1\nk[1, default: 0] = 3\nreturn m.count + k.count }",
        "fn bump(x: inout int, y: int) { x += y }\nfn main() -> int { var m: [int: [int: int]] = []\nbump(&m[1, default: [2: 5]][2, default: 0], 1)\nm[3, default: []][4, default: 0] = 1\nreturn m.count }",
    ]);
}

#[test]
fn prepay_agrees_on_the_ordinary_shapes() {
    all(&[
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: []][2, default: 0] = 1\nm[3, default: []][4, default: 0] = 1\nreturn m.count }",
        "fn main() -> int { var m: [int: [int: int]] = [1: []]\nm[1, default: []][2, default: 0] = 1\nm[2, default: []][3, default: 0] = 1\nreturn m.count }",
        "fn bump(x: inout int, y: int) -> int fails { x += y\nif y > 1 { fail(\"b\") }\nreturn 1 }\nfn main() -> int { var m: [int: [int: int]] = []\nlet r = match bump(&m[1, default: []][2, default: 0], 5) {\n.ok(v) => v\n.failed(e) => 9 }\nm[3, default: []][4, default: 0] = 1\nreturn m.count + r }",
        "fn main() -> int { var m: [int: [int: int]] = []\nfor i in 0..<5 {\nm[i, default: []][i, default: 0] += 1\nif i == 3 { break }\n}\nreturn m.count }",
        "fn main() -> int { var m: [int: [int: [int: int]]] = []\nm[1, default: []][2, default: []][3, default: 0] += 1\nm[7, default: []][8, default: []][9, default: 0] += 1\nreturn m.count }",
    ]);
}

#[test]
fn derived_fields_agree_on_more_shapes() {
    all(&[
        "fn f(s: inout St) { s.osc.level = 2.0 }\nfn main() -> St { var o = St(osc: Osc(level: 1.0), n: 0)\nf(&o)\nreturn o }",
        "fn main() -> [St] { var o = [St(osc: Osc(level: 1.0), n: 0)]\nfor i in 0..<2 { o[0].osc.level += 1.0 }\nreturn o }",
        "fn main() -> St { var a = St(osc: Osc(level: 1.0), n: 0)\na.osc.level = 3.0 / 0.0\nreturn a }",
        "fn main() -> int { var a = [St(osc: Osc(level: 1.0), n: 0)]\nlet i = 5\na[i].osc.level = 3.0\nreturn 1 }",
        "fn ch(a: St) -> St { return a.with(n: 5, osc: Osc(level: 3.0)) }\nfn main() -> St { return ch(St(osc: Osc(level: 1.0), n: 0)) }",
        "fn main() -> [int: St] { var m: [int: St] = []\nm[1, default: St(osc: Osc(level: 2.0), n: 0)].osc.level += 1.0\nm[1, default: St(osc: Osc(level: 2.0), n: 0)].osc = Osc(level: 8.0)\nreturn m }",
        "fn main() -> St? { var a: St? = St(osc: Osc(level: 1.0), n: 0)\na = a?.with(n: 4)\nreturn a }",
    ]);
}

const QDECLS: &str = "record Q { items: [int], n: int, out all = items }
pub builder B { t: [int] }
pub language B {
  fn init(p: B) -> Q { return Q(items: [1], n: 0) }
}
";

#[test]
fn derived_list_path_agrees() {
    let srcs = [
        "fn main() -> Q { var q = Q(items: [1, 2], n: 0)\nq.items[0] = 5\nq.items.push(7)\nq.items.removeLast()\nreturn q }",
        "fn main() -> Q { var q = Q(items: [1, 2], n: 0)\nq.items.removeFirst()\nq.items.removeFirst()\nq.items.removeFirst()\nreturn q }",
        "fn main() -> Q { var q = Q(items: [1, 2], n: 0)\nq.items.push(1 / 0)\nreturn q }",
        "fn main() -> [Q] { var q = Q(items: [1, 2], n: 0)\nvar l = [q, q]\nfor i in 0..<2 { l[i].items.push(i) }\nreturn l }",
    ];
    let bad: Vec<String> = srcs.iter().filter_map(|s| probe_in(QDECLS, s).err()).collect();
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n\n"));
}
