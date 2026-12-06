//! The three trial ports (`tests/ports/*.bench`: Lens Bench's optics, the playground's PEG runner and calculator
//! evaluator) run by the interpreter and compared with their JavaScript originals' answers
//! (`tests/golden/ports-*.json`, written by `node scripts/parity/parity.js bench-ports`).
//!
//! Discrete results are compared exactly. Floats are compared exactly where the original calls no `Math` function that
//! V8 and Bench compute differently (`sqrt` and `sign` are exact in both), and within `TOL` where it does (`sin`, `cos`,
//! `hypot` and `pow`): V8's platform math is not one set of bits, Bench's is canonical fdlibm.

use crate::ports_common;

use ports_common::tree_exec;

#[test]
fn optics_small_functions_are_exact() {
    ports_common::optics_small_functions_are_exact(&tree_exec());
}

#[test]
fn optics_catalog_matches() {
    ports_common::optics_catalog_matches(&tree_exec());
}

#[test]
fn optics_systems_and_problems_match() {
    ports_common::optics_systems_and_problems_match(&tree_exec());
}

#[test]
fn optics_first_order_is_exact() {
    ports_common::optics_first_order_is_exact(&tree_exec());
}

#[test]
fn optics_raw_rays_match_bit_for_bit() {
    ports_common::optics_raw_rays_match_bit_for_bit(&tree_exec());
}

#[test]
fn optics_aimed_rays_match_within_tolerance() {
    ports_common::optics_aimed_rays_match_within_tolerance(&tree_exec());
}

#[test]
fn peg_trees_and_failures_match() {
    ports_common::peg_trees_and_failures_match(&tree_exec());
}

#[test]
fn calc_results_match() {
    ports_common::calc_results_match(&tree_exec());
}

#[test]
#[ignore = "prerelease"]
fn peg_default_budget_gives_up_like_the_original() {
    ports_common::peg_default_budget_gives_up_like_the_original(&tree_exec());
}
