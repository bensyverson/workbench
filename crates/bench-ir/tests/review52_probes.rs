//! Probes from the independent review of b1ad6d1d and 2a3c98fd (rev52): place-walk budget charges
//! and file constants under both engines. The walk shapes run under the default budget and every
//! small cut of each budget; the engines must agree exactly.

mod run_common;

use bench_check::{MemorySources, check};
use bench_rt::Budget;
use run_common::*;

fn cuts(full: Budget) -> Vec<Budget> {
    let mut budgets = vec![full];
    for n in 0..40 {
        budgets.push(Budget { steps: n, ..full });
        budgets.push(Budget {
            depth: n as u32 / 4,
            ..full
        });
        budgets.push(Budget { cells: n, ..full });
    }
    budgets
}

fn probe(src: &str) -> Result<(), String> {
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    if !c.ok() {
        return Err(format!("does not check: {:?}\n{src}", c.diagnostics));
    }
    let p = lowered(&c, "main").map_err(|e| format!("does not lower: {e}\n{src}"))?;
    for b in cuts(Budget::default()) {
        let (t, i) = (tree(&c, "main", Vec::new(), b), ir(&c, &p, "main", Vec::new(), b));
        if !agree(&t, &i) {
            return Err(format!(
                "under {b:?}\n  tree {}\n  ir   {}\n{src}",
                account(&t),
                account(&i)
            ));
        }
    }
    Ok(())
}

/// [decide.budgets]: a place walk charges the keys it adds, whatever its shape. These pass today
/// (kept as the review's coverage, and as guards for the fix of anything above).
#[test]
fn budget_walks_agree_across_shapes() {
    let srcs = [
        "record R { m: [int: int] }\nfn main() -> int { var a: [int: R] = []\na[1, default: R(m: [])].m[2, default: 0] += 1\na[1, default: R(m: [])].m[3, default: 0] += 1\nreturn a.count }",
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: [2: 5]][2, default: 9] += 1\nm[1, default: []][2, default: 9] += 1\nreturn m[1, default: []][2, default: 0] }",
        "fn main() -> int { var m: [int: [int: [int: int]]] = []\nm[1, default: [2: [3: 7]]][2, default: []][3, default: 0] += 1\nreturn m.count }",
        "fn main() -> int { var l: [[int: int]] = [[]]\nl[0][4, default: 0] += 2\nl[0][4, default: 0] += 2\nl[0][5, default: 1] = 1\nreturn l[0].count }",
        "fn main() -> int { var m: [int: [int: int]] = []\nm[1, default: [1: 1]][1, default: 5] = 2\nm[1, default: [1: 1]][1, default: 5] = 3\nreturn m.count }",
        "fn main() -> int { var m: [int: [int]] = []\nlet i = 3\nm[1, default: [1]][i] = 2\nreturn m.count }",
        "fn main() -> int { var m: [int: [int: int]] = []\nlet z = 0\nm[1, default: []][2, default: 10 / z] = 2\nreturn m.count }",
        "fn bump(x: inout int, y: int) fails { x += y\nif y > 1 { fail(\"b\") } }\nfn main() -> int { var m: [int: [int: int]] = []\nlet r = match bump(&m[1, default: [2: 1]][3, default: 0], 5) {\n.ok => 1\n.failed(e) => 9 }\nm[7, default: []][8, default: 0] = 1\nreturn m.count + r }",
        "fn main() -> int { var m: [int: [int: int]] = [0: []]\nfor i in 0..<6 { m[0, default: []][i, default: 0] += i }\nreturn m[0, default: []].count }",
        "fn main() -> int { var m: [String: [String: int]] = []\nm[\"a\", default: []][\"b\", default: 0] += 1\nm[\"a\", default: [\"b\": 4]][\"b\", default: 0] += 1\nm[\"c\", default: [\"b\": 4]][\"b\", default: 0] += 1\nreturn m.count }",
        "record Rec { n: int, k: [int: int] }\nfn main() -> int { var m: [int: Rec] = []\nm[1, default: Rec(n: 0, k: [5: 5])].k[5, default: 0] += 1\nm[1, default: Rec(n: 0, k: [5: 5])].n += 1\nreturn m.count }",
    ];
    let bad: Vec<String> = srcs.iter().filter_map(|s| probe(s).err()).collect();
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n\n"));
}

/// A program whose file constant holds a record with a ranged field cannot be lowered yet
/// ("a name kind or a number range (Bench stage 2)"); the lowerer must say so as an unsupported
/// form (`LowerError::internal == false`, what the other range uses say), not as an internal error
/// ("a constant's value (another kind of value) does not fit its type"), which callers treat as a
/// bug in the lowerer. `to_value` in `lower/constval.rs` has no arm for a ranged type's `Ty`.
/// Fix: refuse a ranged type there as unsupported, or lower ranges.
#[test]
#[ignore = "H29hTh"]
fn a_file_constant_with_a_ranged_field_is_unsupported_not_internal() {
    let src =
        "bench 1\nrecord I { l: int in 1...5 = 2 }\nfile c: [I] = \"c.json\"\nfn main() -> int { return c.count }\n";
    let m = MemorySources::new().with_data_file("c.json", br#"[{"l":2}]"#);
    let c = check("main.bench", src, &m);
    assert!(c.ok(), "{:?}", c.diagnostics);
    match bench_ir::lower(&c, &["main"]) {
        Ok(_) => {}
        Err(e) => assert!(!e.internal, "an internal error, not an unsupported form: {e}"),
    }
}

/// A glob's file constant lowers to the same keys, in the same order, as the tree walker builds;
/// passes today (both engines take the one value from bench-eval).
#[test]
fn a_glob_constant_agrees_across_engines() {
    let src = "bench 1\nrecord G { ml: int }\nfile gs: [String: G] = \"g/*.json\"\nfn main() -> String { return gs.keys.join(\",\") }\n";
    let m = MemorySources::new()
        .with_data_file("g/tall.json", br#"{"ml":3}"#)
        .with_data_file("g/a-b.json", br#"{"ml":5}"#)
        .with_data_file("g/a.json", br#"{"ml":4}"#);
    let c = check("main.bench", src, &m);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = lowered(&c, "main").expect("lowers");
    let (t, i) = (
        tree(&c, "main", Vec::new(), Budget::default()),
        ir(&c, &p, "main", Vec::new(), Budget::default()),
    );
    assert!(agree(&t, &i), "tree {} ir {}", account(&t), account(&i));
}
