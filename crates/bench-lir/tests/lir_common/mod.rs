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

/// Where `parity_passes` found a program that no longer matches bench-eval: `pass` is the pass
/// that had just run (`"lowering"` for the lowering's own output), `detail` says what differed.
#[derive(Debug)]
pub struct PassParity {
    pub pass: String,
    pub detail: String,
}

/// `src`'s `main` lowered with no passes, then held to bench-eval (value, trap, span and counts, and
/// each of steps, depth and cells cut one short) on the lowering's output and again after each pass
/// of `pipeline`, which must also verify. The first difference stops the run and names the pass.
/// Returns the tree's account.
pub fn parity_passes(src: &str, b: Budget, pipeline: &[bench_lir::pass::Pass]) -> Result<String, PassParity> {
    use crate::run_common::*;
    let c = checked(src);
    let p = lowered(&c, "main").unwrap_or_else(|e| panic!("{src}: {e}"));
    let mut lir = bench_lir::lower::lower_with(&p, &["main"], bench_lir::region::DATA_BASE, &[])
        .unwrap_or_else(|e| panic!("{src}: {e}"));
    let full = tree(&c, "main", Vec::new(), b);
    let n = full.counts;
    let budgets = [
        b,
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
    ];
    let check = |lir: &bench_lir::Program| -> Result<(), String> {
        let found = bench_lir::verify::verify(lir);
        if !found.is_empty() {
            return Err(format!("the LIR does not verify: {found:?}"));
        }
        for budget in budgets {
            let t = tree(&c, "main", Vec::new(), budget);
            let mut e = LirEngine::from_lowered(&p, Rc::new(lir.clone())).with_checked(&c);
            let r = Engine::execute(&mut e, "main", Vec::new(), budget);
            if let Some(live) = e.live_blocks().filter(|n| *n != 0) {
                return Err(format!(
                    "at budget {budget:?}\n  {live} block(s) live after the result was read out"
                ));
            }
            if !agree_n(&t, &r) {
                return Err(format!(
                    "at budget {budget:?}\n  tree {}\n  lir  {}",
                    account_n(&t),
                    account_n(&r)
                ));
            }
        }
        Ok(())
    };
    check(&lir).map_err(|detail| PassParity {
        pass: "lowering".into(),
        detail,
    })?;
    bench_lir::pass::run_checked(&mut lir, pipeline, |_, after| check(after)).map_err(|f| PassParity {
        pass: f.pass.into(),
        detail: f.error,
    })?;
    Ok(account_n(&full))
}
