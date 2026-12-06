//! Probes from review 55c of commit 03c6accf (the primitive bridge): each program runs in
//! bench-eval and in the LIR engine, at the default budget and each count cut one short, with the
//! live-block count asserted zero. A refused program is listed, never counted as agreeing.

mod lir_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_rt::Budget;
use lir_common::*;
use run_common::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

const B: Budget = Budget {
    steps: 50_000,
    depth: 40,
    cells: 50_000,
};

#[derive(Debug)]
enum Verdict {
    Agree,
    Refused(String),
    Differ(String),
}

fn judge(src: &str) -> Verdict {
    let r = catch_unwind(AssertUnwindSafe(|| judge_inner(src)));
    match r {
        Ok(v) => v,
        Err(e) => {
            let m = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            Verdict::Differ(format!("PANIC {}", m.chars().take(600).collect::<String>()))
        }
    }
}

fn judge_inner(src: &str) -> Verdict {
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    if !c.ok() {
        return Verdict::Differ(format!("does not check: {:?}", c.diagnostics));
    }
    let p = lowered(&c, "main").unwrap();
    let t = tree(&c, "main", Vec::new(), B);
    let r = match lir_run(&c, &p, "main", Vec::new(), B) {
        Ok(r) => r,
        Err(e) => return Verdict::Refused(format!("{e}")),
    };
    if !agree_n(&t, &r) {
        return Verdict::Differ(format!("tree {}\n  lir  {}", account_n(&t), account_n(&r)));
    }
    let n = t.counts;
    for cut in [
        Budget {
            steps: n.steps.saturating_sub(1),
            ..B
        },
        Budget {
            depth: n.depth.saturating_sub(1),
            ..B
        },
        Budget {
            cells: n.cells.saturating_sub(1),
            ..B
        },
        Budget {
            cells: n.cells / 2,
            ..B
        },
    ] {
        let t = tree(&c, "main", Vec::new(), cut);
        let r = lir_run(&c, &p, "main", Vec::new(), cut).expect("compiled");
        if !agree_n(&t, &r) {
            return Verdict::Differ(format!(
                "cut {cut:?}\n  tree {}\n  lir  {}",
                account_n(&t),
                account_n(&r)
            ));
        }
    }
    Verdict::Agree
}

fn sweep(name: &str, srcs: &[&str]) {
    let (mut ok, mut refused, mut bad) = (0, Vec::new(), Vec::new());
    for s in srcs {
        match judge(s) {
            Verdict::Agree => ok += 1,
            Verdict::Refused(w) => refused.push(format!("{s}\n  refused: {w}")),
            Verdict::Differ(w) => bad.push(format!("{s}\n  {w}")),
        }
    }
    println!("{name}: agree {ok}, refused {}, differ {}", refused.len(), bad.len());
    for r in &refused {
        println!("REFUSED {r}");
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n---\n"));
}

#[test]
fn bridged_primitives_across_shapes() {
    sweep(
        "bridge",
        &[
            "fn main() -> String { let s = \"a b\"\nreturn s.replace(s, s) }",
            "fn main() -> String { let s = \"  a b  \"\nreturn s.trim().trim().trim() }",
            "fn main() -> [String] { let p = \"a,b\".split(\",\")\nreturn p + p[0].split(\"\") }",
            "fn main() -> int { var k = 0\nfor i in 0 ..< 20 { k = k + \"a b c\".split(\" \").count + \"{i}\".chars.count }\nreturn k }",
            "fn f(n: int, s: String) -> String { if n == 0 { return s.trim() }\nreturn f(n - 1, s.trim() + \"x\").trim() }\nfn main() -> String { return f(6, \" a \") }",
            "fn main() -> String { return \"ab\".repeat(-1) }",
            "fn main() -> String { return \"abc\".slice(5, 9) }",
            "fn main() -> String { return \"abc\".slice(2, 1) }",
            "fn main() -> String { let x = 2.5\nreturn \"{x:.99}\" }",
            "fn main() -> int? { return \"99999999999999999999\".toInt() }",
            "fn main() -> String { let n = 12\nreturn \"{n:.3}{n:,}\" + \"{n}\" }",
            "fn main() -> [String] { return [\"a b\".trim(), \"c d\".trim()] }",
            "fn main() -> [[String]] { return [\"a b\".split(\" \"), \"c d e\".split(\" \")] }",
            "record R { s: String, n: int }\nfn main() -> String { let r = R(s: \" q \", n: 2)\nreturn r.s.trim() + \"{r.n}\" }",
            "fn main() -> String { let xs = [\"a\", \"b\", \"c\"]\nreturn xs.join(\",\") }",
            "fn main() -> String { let xs = [\"a\", \"b\", \"c\"]\nreturn xs.join(\"\") + xs.join(xs[0]) }",
            "fn main() -> int { let s = \"a,b,c,d\"\nlet p = s.split(\",\")\nlet q = s.split(\",\")\nreturn p.count + q.count }",
            "fn main() -> String? { let xs = \"a b\".words()\nreturn xs.last }",
            "fn main() -> String { var out = \"\"\nfor w in \"x y z\".split(\" \") { out = out + w.repeat(2) }\nreturn out }",
            "fn main() -> int { return \"héllo wörld\".chars.count + \"héllo\".utf8.count }",
        ],
    );
}
