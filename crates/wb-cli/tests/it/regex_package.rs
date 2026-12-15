//! The kit's `regex` package (`bench/packages/regex`): `bench/tests/regex/tests.bench` holds the
//! hand corpus, V8's answers (`scripts/regex-diff/corpus.mjs`). Every check must come back empty on
//! the tree walker, the IR, the LIR, the wasm and the C engine.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

const ENGINES: [&str; 5] = ["tree", "ir", "lir", "wasm", "c"];

fn tests_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/tests/regex/tests.bench")
}

/// `function` of the corpus on one engine, with `extra` arguments.
fn run(function: &str, engine: &str, extra: &[&str]) -> Output {
    Command::new(WB)
        .args(["bench", "run"])
        .arg(tests_file())
        .args([function, "--engine", engine])
        .args(extra)
        .env("WB_C_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"))
        .output()
        .expect("run wb")
}

/// Runs `function` on every engine at once and wants `want` printed.
fn every_engine(function: &str, want: &str, extra: &[&str]) {
    std::thread::scope(|s| {
        for engine in ENGINES {
            s.spawn(move || {
                let o = run(function, engine, extra);
                let out = String::from_utf8_lossy(&o.stdout);
                assert!(
                    o.status.success() && out.trim() == want,
                    "{function} on {engine}: {out}{}",
                    String::from_utf8_lossy(&o.stderr)
                );
            });
        }
    });
}

#[test]
fn the_corpus_gives_v8s_answers_on_every_engine() {
    every_engine("check", "[]", &["--steps", "200000000", "--cells", "100000000"]);
}

#[test]
fn caseless_classes_run_within_the_default_budgets_on_every_engine() {
    every_engine("checkCaseless", "[]", &[]);
}

#[test]
fn a_nested_star_on_ten_thousand_characters_runs_within_the_default_budgets() {
    every_engine("adversarial", "[\"N\",\"0:10001 0:10000\"]", &[]);
}
