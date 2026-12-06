//! The three trial ports on the LIR engine against bench-eval, as bench-ir's `parity_ports` runs
//! them on the IR interpreter: bench-eval's port tests (`ports_common`, written once for any
//! engine) run with an engine that calls bench-eval and the LIR engine on every call and fails on
//! any difference in the value (every float bit), the failure, the trap (kind, file, span,
//! function) or the step, depth and cell counts, and on any block still live after a result was
//! read out. An entry the LIR does not compile is run by bench-eval alone and counted by form.

mod lir_common;
#[path = "../../bench-eval/tests/ports_common/mod.rs"]
mod ports_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_check::Checked;
use bench_lir::lower::{LirEngine, lower};
use bench_rt::{Engine, Execution};
use lir_common::*;
use ports_common::Exec;
use run_common::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type Lowered = Option<(Rc<bench_ir::Program>, Rc<bench_lir::lir::Program>)>;

/// Both engines on every call; the IR and the LIR are made once per entry point. The second value
/// counts the entries the LIR refused, by form, and the calls it ran.
fn both_exec() -> (Exec, Rc<RefCell<(Refused, usize)>>) {
    let cache: RefCell<HashMap<(usize, String), Lowered>> = RefCell::new(HashMap::new());
    let stats = Rc::new(RefCell::new((Refused::default(), 0usize)));
    let seen = stats.clone();
    let exec: Exec = Rc::new(move |ck: &Checked, budget, entry: &str, args| {
        let key = (ck as *const Checked as usize, entry.to_string());
        let mut cache = cache.borrow_mut();
        let lowered = cache
            .entry(key)
            .or_insert_with(|| {
                let p = lowered(ck, entry).unwrap_or_else(|e| panic!("{entry} does not lower: {e}"));
                match lower(&p, &[entry]) {
                    Ok(l) => {
                        let found = bench_lir::verify::verify(&l);
                        assert!(found.is_empty(), "{entry}: the LIR does not verify: {found:?}");
                        Some((Rc::new(p), Rc::new(l)))
                    }
                    Err(n) => {
                        seen.borrow_mut().0.add(&n);
                        None
                    }
                }
            })
            .clone();
        let t: Execution = tree(ck, entry, args.clone(), budget);
        let Some((p, l)) = lowered else { return t };
        let mut e = LirEngine::from_lowered(&p, l).with_checked(ck);
        let r = e.execute(entry, args.clone(), budget);
        seen.borrow_mut().1 += 1;
        if let Some(live) = e.live_blocks() {
            assert_eq!(live, 0, "{entry}: {live} block(s) live after the result was read out");
        }
        if !agree_n(&t, &r) {
            let mut shown = format!("{args:?}");
            shown.truncate(400);
            panic!(
                "{entry}({shown}) differs:\n  tree {}\n  lir  {}",
                account_n(&t),
                account_n(&r)
            );
        }
        t
    });
    (exec, stats)
}

/// Runs a port test and prints how much of it the LIR ran.
fn run(name: &str, test: fn(&Exec)) -> (usize, String) {
    let (exec, stats) = both_exec();
    test(&exec);
    let s = stats.borrow();
    let shown = s.0.show();
    println!("{name}: {} calls on the LIR; refused entries:\n{shown}", s.1);
    (s.1, shown)
}

#[test]
fn optics_small_functions_agree() {
    run("small", ports_common::optics_small_functions_are_exact);
}

#[test]
fn optics_catalog_agrees() {
    run("catalog", ports_common::optics_catalog_matches);
}

#[test]
fn optics_systems_and_problems_agree() {
    run("systems", ports_common::optics_systems_and_problems_match);
}

#[test]
fn optics_first_order_agrees() {
    run("first order", ports_common::optics_first_order_is_exact);
}

#[test]
fn optics_raw_rays_agree_bit_for_bit() {
    let (calls, refused) = run("raw rays", ports_common::optics_raw_rays_match_bit_for_bit);
    assert!(calls > 0 && refused.is_empty(), "{calls} calls; refused:\n{refused}");
}

#[test]
fn optics_aimed_rays_agree_bit_for_bit() {
    let (calls, refused) = run("aimed rays", ports_common::optics_aimed_rays_match_within_tolerance);
    assert!(calls > 0 && refused.is_empty(), "{calls} calls; refused:\n{refused}");
}

#[test]
fn peg_trees_failures_and_counts_agree() {
    run("peg", ports_common::peg_trees_and_failures_match);
}

#[test]
fn calc_results_agree() {
    run("calc", ports_common::calc_results_match);
}

#[test]
fn the_optics_timing_driver_agrees_at_small_sizes() {
    let (calls, refused) = run("driver", ports_common::optics_driver_runs_small);
    assert!(calls > 0 && refused.is_empty(), "{calls} calls; refused:\n{refused}");
}
