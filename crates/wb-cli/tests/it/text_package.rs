//! The kit's `text` package (`bench/packages/text`): `bench/tests/text/tests.bench` holds its checks,
//! each a function that returns the problems it found. Every one must come back empty on the tree
//! walker, the IR, the LIR, the wasm and the C engine, which also pins that the five agree. `sweep`
//! folds every code point but the surrogates into one number and must give the same number on all
//! five, over the whole space and not only the sample.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

const CHECKS: [&str; 6] = [
    "checkLower",
    "checkUpper",
    "checkFold",
    "checkSearch",
    "checkFindAll",
    "checkSample",
];

const ENGINES: [&str; 5] = ["tree", "ir", "lir", "wasm", "c"];

fn tests_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/tests/text/tests.bench")
}

/// `wb`, its C binaries cached under the build folder and not the user's.
fn wb(args: &[&str]) -> Output {
    Command::new(WB)
        .args(args)
        .env("WB_C_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"))
        .output()
        .expect("run wb")
}

#[test]
fn every_check_comes_back_empty_on_every_engine() {
    // One process each, all at once: one after another they take seconds, and the C engine builds.
    std::thread::scope(|s| {
        for function in CHECKS {
            for engine in ENGINES {
                s.spawn(move || {
                    let o = wb(&[
                        "bench",
                        "run",
                        tests_file().to_str().expect("utf-8"),
                        function,
                        "--engine",
                        engine,
                    ]);
                    let out = String::from_utf8_lossy(&o.stdout);
                    assert!(
                        o.status.success() && out.trim() == "[]",
                        "{function} on {engine}: {out}{}",
                        String::from_utf8_lossy(&o.stderr)
                    );
                });
            }
        }
    });
}

// Every code point on every engine: tens of CPU seconds, so prerelease. The gate holds the engines to one
// another on the sample (`checkSample`) and on the case, fold and search checks above.
#[test]
#[ignore = "prerelease"]
fn the_sweep_gives_one_number_on_every_engine() {
    // The fold over every code point: more steps than a default run's budget allows.
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for engine in ENGINES {
            handles.push(s.spawn(move || {
                let o = wb(&[
                    "bench",
                    "run",
                    tests_file().to_str().expect("utf-8"),
                    "sweep",
                    "--engine",
                    engine,
                    "--steps",
                    "50000000",
                    "--cells",
                    "20000000",
                ]);
                let out = String::from_utf8_lossy(&o.stdout).trim().to_owned();
                assert!(
                    o.status.success() && !out.is_empty(),
                    "sweep on {engine}: {out}{}",
                    String::from_utf8_lossy(&o.stderr)
                );
                out
            }));
        }
        let numbers: Vec<String> = handles.into_iter().map(|h| h.join().expect("the thread")).collect();
        for (engine, number) in ENGINES.iter().zip(&numbers) {
            assert!(
                numbers.iter().all(|n| n == number),
                "sweep disagrees on {engine}: {numbers:?}"
            );
        }
    });
}

#[test]
fn the_test_file_checks_clean_with_warnings_denied() {
    let o = wb(&[
        "bench",
        "check",
        "--deny-warnings",
        tests_file().to_str().expect("utf-8"),
    ]);
    assert!(
        o.status.success(),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}

/// A check that finds a problem says so: the suite is not vacuous. Writing a wrong expected text
/// must fail `checkLower`, so a one-character change to it turns that check red.
#[test]
fn a_wrong_expected_text_is_reported() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-text-package-tests");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let tests = tests_file();
    let text = std::fs::read_to_string(&tests).expect("read");
    // The plain ASCII case wants "abcz 019"; break it to "ABCZ 019" and the check must say so.
    let broken = text.replacen("\"abcz 019\"", "\"ABCZ 019\"", 1);
    assert_ne!(broken, text, "the expected text was not found to break");
    let copy = dir.join("tests.bench");
    std::fs::write(&copy, broken).expect("write");
    let o = wb(&[
        "bench",
        "run",
        copy.to_str().expect("utf-8"),
        "checkLower",
        "--engine",
        "tree",
    ]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("ascii: got"),
        "{out}{}",
        String::from_utf8_lossy(&o.stderr)
    );
}

/// `find` and `contains` on a text of 1,000,000 ASCII code points stay within half the default
/// step budget (the figure the caseless search is held to, `scripts/text-dogfood/measure.sh`).
#[test]
fn caseless_search_over_one_million_ascii_code_points_fits_half_the_step_budget() {
    let measure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/text-dogfood/measure.bench");
    for function in ["caselessFind", "caselessContains"] {
        let o = wb(&[
            "bench",
            "run",
            measure.to_str().expect("utf-8"),
            function,
            "[1000000, \"abcdefghij\", \"Needle\", \"Needle\"]",
            "--stats",
        ]);
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        let steps: u64 = text
            .split("steps ")
            .nth(1)
            .and_then(|rest| rest.split(" of").next())
            .and_then(|n| n.replace(',', "").parse().ok())
            .unwrap_or_else(|| panic!("{function}: no step count in {text}"));
        assert!(steps <= 5_000_000, "{function}: {steps} steps of 10,000,000");
    }
}
