//! The node test's fixture: every case's module bytes and the interpreter's answers, written to
//! `tests/golden/cases.json`. This test fails when the file is stale (the encoder, the cases or
//! the interpreter changed); `BLESS_GOLDEN=1 cargo test -p bench-wasm --test it fixture` rewrites it,
//! then run `node --test crates/bench-wasm/tests/wasm`.

use crate::common;

use common::cases;
use common::encode_ok;

#[test]
fn the_node_fixture_is_current() {
    let text = cases::fixture_json(encode_ok);
    let path = format!("{}/tests/golden/cases.json", env!("CARGO_MANIFEST_DIR"));
    if std::env::var("BLESS_GOLDEN").is_ok() {
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        text == want,
        "tests/golden/cases.json is stale or missing; run BLESS_GOLDEN=1 cargo test -p bench-wasm --test it fixture"
    );
}

#[test]
fn every_case_verifies_and_every_call_runs_in_the_interpreter() {
    for case in cases::all() {
        assert!(bench_lir::verify::verify(&case.prog).is_empty(), "{}", case.name);
        assert!(!case.calls.is_empty(), "{}", case.name);
    }
}
