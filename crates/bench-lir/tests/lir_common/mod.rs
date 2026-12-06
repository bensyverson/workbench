#![allow(dead_code)]
//! The LIR engine beside bench-ir's `run_common` (included by path in each test file): the third
//! engine of the `agree` comparison, which takes any two `Execution`s. A program the lowering does
//! not compile is `Err(NotCompiled)`, and a test counts and prints those.

use bench_check::Checked;
use bench_ir::Program;
use bench_lir::lower::{LirEngine, NotCompiled};
use bench_rt::{Budget, Engine, Execution, Outcome, Rec, Val};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The LIR engine's run of `entry`, or why the program is not compiled.
pub fn lir_run(
    c: &Checked,
    p: &Program,
    entry: &str,
    args: Vec<Val>,
    budget: Budget,
) -> Result<Execution, NotCompiled> {
    let mut e = LirEngine::new(p, &[entry])?.with_checked(c);
    let found = bench_lir::verify::verify(e.lir());
    assert!(
        found.is_empty(),
        "the LIR does not verify: {found:?}\n{}",
        bench_lir::print::print_program(e.lir())
    );
    let run = e.execute(entry, args, budget);
    if let Some(live) = e.live_blocks() {
        assert_eq!(live, 0, "{entry}: {live} block(s) live after the result was read out");
    }
    Ok(run)
}

/// A vector's lanes past its size are no part of its value (equality, hashing, `show` and the
/// binary form ignore them), but the debug form the comparison reads prints them, and an
/// operation on a smaller vector fills them with whatever its arithmetic gives (`vec2 / vec2`
/// divides the zero lanes). Zero them, in both runs, before comparing.
pub fn norm(e: &Execution) -> Execution {
    let result = match &e.result {
        Ok(Outcome::Value(v)) => Ok(Outcome::Value(norm_val(v))),
        Ok(Outcome::Failed(v)) => Ok(Outcome::Failed(norm_val(v))),
        Err(x) => Err(x.clone()),
    };
    Execution {
        result,
        counts: e.counts,
    }
}

fn norm_val(v: &Val) -> Val {
    let lanes = |n: &u8, a: &[f64; 4]| {
        let mut out = [0.0; 4];
        out[..*n as usize].copy_from_slice(&a[..*n as usize]);
        Rc::new(out)
    };
    let rec = |r: &Rec| {
        Rc::new(Rec {
            decl: r.decl,
            index: r.index,
            fields: r.fields.iter().map(norm_val).collect(),
        })
    };
    match v {
        Val::Vec(n, a) => Val::Vec(*n, lanes(n, a)),
        Val::VecF(n, a) => Val::VecF(*n, lanes(n, a)),
        Val::Tuple(t) => Val::Tuple(Rc::new(t.iter().map(norm_val).collect())),
        Val::List(t) => Val::List(Rc::new(t.iter().map(norm_val).collect())),
        Val::Record(r) => Val::Record(rec(r)),
        Val::Case(r) => Val::Case(rec(r)),
        other => other.clone(),
    }
}

/// `agree` of bench-ir's harness, on the hidden-lane-normalized runs.
pub fn agree_n(a: &Execution, b: &Execution) -> bool {
    crate::run_common::agree(&norm(a), &norm(b))
}

pub fn account_n(e: &Execution) -> String {
    crate::run_common::account(&norm(e))
}

/// The refused forms of a run of programs, counted.
#[derive(Default)]
pub struct Refused(pub BTreeMap<String, usize>);

impl Refused {
    pub fn add(&mut self, n: &NotCompiled) {
        *self.0.entry(n.form.clone()).or_default() += 1;
    }
    pub fn show(&self) -> String {
        self.0
            .iter()
            .map(|(k, v)| format!("  {v:4} {k}"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Both engines on `src`'s `main` (the LIR must compile it) under `b`, and again one short of each
/// count it used; they must agree on value, trap and counts. Returns the tree's account.
pub fn same_program(src: &str, b: Budget) -> String {
    use crate::run_common::*;
    let full = format!("bench 1\n{src}\n");
    let c = bench_check::check_source(&full);
    assert!(c.ok(), "{src}: {:?}", c.diagnostics);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let t = tree(&c, "main", Vec::new(), b);
    let r = lir_run(&c, &p, "main", Vec::new(), b).unwrap_or_else(|e| panic!("{src}: {e}"));
    assert!(
        agree_n(&t, &r),
        "{src}\n  tree {}\n  lir  {}",
        account_n(&t),
        account_n(&r)
    );
    let n = t.counts;
    for cut in [
        Budget {
            steps: n.steps.saturating_sub(1),
            ..b
        },
        Budget {
            depth: n.depth.saturating_sub(1),
            ..b
        },
        Budget {
            cells: n.cells.saturating_sub(1),
            ..b
        },
    ] {
        let t = tree(&c, "main", Vec::new(), cut);
        let r = lir_run(&c, &p, "main", Vec::new(), cut).expect("compiled");
        assert!(
            agree_n(&t, &r),
            "{src} cut {cut:?}\n  tree {}\n  lir  {}",
            account_n(&t),
            account_n(&r)
        );
    }
    account_n(&t)
}
