//! The three trial ports through both engines: bench-eval's port tests (`ports_common`, written
//! once for any engine) run with an engine that calls bench-eval and the IR interpreter on every
//! call and fails on any difference in the value (every float bit), the failure, the trap (kind,
//! file, span, function) or the step, depth and cell counts. So the optics port agrees bit for bit
//! on its 1,000 raw and 1,000 aimed rays, the PEG runner on its trees, failures and counts, and
//! the calculator on its 57 cases; and each answer is still compared with the JavaScript
//! original's, as bench-eval's own run is.

#[path = "../../bench-eval/tests/ports_common/mod.rs"]
mod ports_common;
mod run_common;

use bench_check::Checked;
use bench_rt::Execution;
use ports_common::Exec;
use run_common::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Both engines on every call; the IR is lowered once per entry point.
fn both_exec() -> Exec {
    let cache: RefCell<HashMap<(usize, String), bench_ir::Program>> = RefCell::new(HashMap::new());
    Rc::new(move |ck: &Checked, budget, entry: &str, args| {
        let key = (ck as *const Checked as usize, entry.to_string());
        let mut cache = cache.borrow_mut();
        let p = cache
            .entry(key)
            .or_insert_with(|| lowered(ck, entry).unwrap_or_else(|e| panic!("{entry} does not lower: {e}")));
        let t: Execution = tree(ck, entry, args.clone(), budget);
        let i = ir(ck, p, entry, args.clone(), budget);
        if !agree(&t, &i) {
            let mut shown = format!("{args:?}");
            shown.truncate(400);
            panic!(
                "{entry}({shown}) differs:\n  tree {}\n  ir   {}",
                account(&t),
                account(&i)
            );
        }
        t
    })
}

#[test]
fn optics_small_functions_agree() {
    ports_common::optics_small_functions_are_exact(&both_exec());
}

#[test]
fn optics_catalog_agrees() {
    ports_common::optics_catalog_matches(&both_exec());
}

#[test]
fn optics_systems_and_problems_agree() {
    ports_common::optics_systems_and_problems_match(&both_exec());
}

#[test]
fn optics_first_order_agrees() {
    ports_common::optics_first_order_is_exact(&both_exec());
}

#[test]
fn optics_raw_rays_agree_bit_for_bit() {
    ports_common::optics_raw_rays_match_bit_for_bit(&both_exec());
}

#[test]
fn optics_aimed_rays_agree_bit_for_bit() {
    ports_common::optics_aimed_rays_match_within_tolerance(&both_exec());
}

#[test]
fn peg_trees_failures_and_counts_agree() {
    ports_common::peg_trees_and_failures_match(&both_exec());
}

#[test]
fn calc_results_agree() {
    ports_common::calc_results_match(&both_exec());
}

#[test]
#[ignore = "prerelease"]
fn peg_default_budget_gives_up_alike() {
    ports_common::peg_default_budget_gives_up_like_the_original(&both_exec());
}
