//! wb-run's parity bar on wasmi (`run_parity.test.mjs` of the check cdylib): a scripted run's record
//! on the compiled engine, the LIR interpreter and the IR interpreter is the tree walker's at the
//! default budget and with each of steps, depth and cells cut one short, and the seeded scenario's
//! text is the golden's.

use crate::common::{leg, root, with};
use wb_base::{Value, parse};

fn parity(req: &str) -> String {
    crate::run_parity::parity_case(&parse(req).expect("JSON"))
}

fn stopped(answer: &str) -> Option<u32> {
    answer
        .strip_prefix("ok stopped=")?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

#[test]
fn the_seeded_scenario_gives_the_golden_text_on_the_compiled_engine() {
    let golden = std::fs::read_to_string(root().join("crates/wb-run/tests/golden/seeded.txt")).unwrap();
    for engine in ["wasm", "ir", "lir"] {
        assert_eq!(
            parity(&format!("{{\"scenario\": \"seeded-text\", \"engine\": \"{engine}\"}}")),
            golden,
            "{engine}"
        );
    }
}

#[test]
fn the_seeded_scenarios_record_is_the_trees_on_every_engine_at_every_cut_budget() {
    let got = parity("{\"scenario\": \"seeded\"}");
    assert!(stopped(&got).is_some_and(|n| n >= 1), "{got}");
}

#[test]
fn the_fm_shaped_fixtures_give_the_trees_record_on_every_engine_at_every_cut_budget() {
    for scenario in ["fm-voices", "fm-synth"] {
        let got = parity(&format!("{{\"scenario\": \"{scenario}\"}}"));
        assert!(stopped(&got).is_some(), "{scenario}: {got}");
    }
}

/// About 32 s unoptimized (wasmi is not built with the other kit crates' `opt-level = 3`), 2.4 s with it; see the
/// crate's README, Traps.
#[test]
#[ignore = "prerelease"]
fn the_stage_2_legs_give_the_trees_record_on_every_engine_at_every_cut_budget() {
    let mut cut = 0;
    for (name, entry, scenario, program) in [
        ("langplay-sonnet", "playground.bench", "playground", "lisp"),
        ("langplay-haiku", "playground.bench", "playground", "playground"),
        ("data-sonnet", "sales.bench", "data", "sales"),
        ("data-haiku", "sales.bench", "data", "sales"),
    ] {
        let req = with(
            leg(name, entry),
            &format!("\"scenario\": \"{scenario}\", \"program\": \"{program}\""),
        );
        let got = crate::run_parity::parity_case(&req);
        let n = stopped(&got).unwrap_or_else(|| panic!("{name}: {got}"));
        cut += n;
    }
    assert!(cut >= 4, "the cuts stopped {cut} runs in a step");
}

#[test]
fn a_rebuild_of_an_unchanged_program_stays_on_the_compiled_engine() {
    assert_eq!(parity("{\"scenario\": \"rebuild-same\"}"), "ok revision=2");
}

#[test]
fn a_run_dropped_while_its_compiler_is_borrowed_lets_go_of_its_session_at_the_next_use() {
    assert_eq!(parity("{\"scenario\": \"drop-under-borrow\"}"), "ok left=0");
}

#[test]
fn a_build_the_compiler_refuses_falls_back_and_the_parity_check_says_so() {
    let got = parity("{\"scenario\": \"refused\"}");
    assert!(got.starts_with("DIFF ") && got.contains("ran on Ir, not Wasm"), "{got}");
}

#[test]
fn the_compiled_rng_draws_are_the_trees_at_the_sign_bit_zero_and_the_wrap() {
    assert_eq!(parity("{\"scenario\": \"rng-seeds\"}"), "ok");
}

#[test]
fn a_single_programs_live_run_plays_on_the_compiled_engine_and_shows_sounds_and_commits_what_the_tree_walker_does() {
    assert_eq!(parity("{\"scenario\": \"live-program\"}"), "ok");
}
