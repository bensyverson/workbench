//! The kit's `date` package (`bench/packages/date`): `bench/tests/date/tests.bench` holds its
//! checks, each a function that returns the problems it found. Every one must come back empty on
//! the tree walker, the IR, the LIR and the compiled engine. The criterion's sweep — every day
//! from year 1 to 9999 round-tripping between day number and date — is run in thousand-year
//! ranges, one test each so cargo runs them side by side: the whole sweep takes a little over
//! 20 M steps (bisected 2026-12-09, on tree; the count is the same on every engine) and one
//! call's default budget is 10,000,000 steps (bench/LANGUAGE.md `[decide.budgets]`), while one
//! thousand-year range takes about 2.1 M.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

const CHECKS: [&str; 7] = [
    "checkKnown",
    "checkMonths",
    "checkWeekday",
    "checkAddMonths",
    "checkIso",
    "checkNames",
    "checkRefusals",
];

const ENGINES: [&str; 4] = ["tree", "ir", "lir", "wasm"];

/// Every day from `from` to `to` round-trips between day number and date, on every engine.
fn round_trip(from: i64, to: i64) {
    for engine in ENGINES {
        let o = run("checkRoundtrip", Some(&format!("[{from}, {to}]")), engine);
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(
            o.status.success() && out.trim() == "[]",
            "checkRoundtrip {from}..{to} on {engine}: {out}{}",
            String::from_utf8_lossy(&o.stderr)
        );
    }
}

macro_rules! round_trip_test {
    ($name:ident, $from:literal, $to:literal) => {
        #[test]
        #[ignore = "prerelease"]
        fn $name() {
            round_trip($from, $to);
        }
    };
}

/// The fast suite's share of the sweep: the calendar's two ends and the years a Program sees today. The whole sweep,
/// about 100 s of CPU across the four engines, is the prerelease tests below.
#[test]
fn roundtrip_at_the_ends_and_near_now() {
    round_trip(1, 10);
    round_trip(1900, 2100);
    round_trip(9990, 9999);
}

round_trip_test!(roundtrip_years_1_to_1000, 1, 1000);
round_trip_test!(roundtrip_years_1001_to_2000, 1001, 2000);
round_trip_test!(roundtrip_years_2001_to_3000, 2001, 3000);
round_trip_test!(roundtrip_years_3001_to_4000, 3001, 4000);
round_trip_test!(roundtrip_years_4001_to_5000, 4001, 5000);
round_trip_test!(roundtrip_years_5001_to_6000, 5001, 6000);
round_trip_test!(roundtrip_years_6001_to_7000, 6001, 7000);
round_trip_test!(roundtrip_years_7001_to_8000, 7001, 8000);
round_trip_test!(roundtrip_years_8001_to_9000, 8001, 9000);
round_trip_test!(roundtrip_years_9001_to_9999, 9001, 9999);

fn tests_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/tests/date/tests.bench")
}

fn run(function: &str, args: Option<&str>, engine: &str) -> Output {
    let mut cmd = Command::new(WB);
    cmd.args(["bench", "run"]).arg(tests_file());
    if let Some(args) = args {
        cmd.arg(function).arg(args);
    } else {
        cmd.arg(function);
    }
    cmd.args(["--engine", engine]).output().expect("run wb")
}

#[test]
fn every_check_comes_back_empty_on_every_engine() {
    for function in CHECKS {
        for engine in ENGINES {
            let o = run(function, None, engine);
            let out = String::from_utf8_lossy(&o.stdout);
            assert!(
                o.status.success() && out.trim() == "[]",
                "{function} on {engine}: {out}{}",
                String::from_utf8_lossy(&o.stderr)
            );
        }
    }
}

#[test]
fn the_test_file_checks_clean_with_warnings_denied() {
    let o = Command::new(WB)
        .args(["bench", "check", "--deny-warnings"])
        .arg(tests_file())
        .output()
        .expect("run wb");
    assert!(
        o.status.success(),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}

/// A check that finds a problem says so: the suite is not vacuous. Wronging one expected date in
/// the checks' copy turns `checkKnown` red. (The package is copied with its manifest, so the
/// copy's hashes still match; only the test's expectation is wronged.)
#[test]
fn a_wrong_expected_date_is_reported() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-date-package-tests");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("packages")).expect("mkdir");
    let tests = tests_file();
    let source = tests.parent().expect("folder");
    std::fs::copy(&tests, dir.join("tests.bench")).expect("copy");
    let date = source.join("../../packages/date");
    copy_dir(&date, &dir.join("packages/date"));
    let file = dir.join("tests.bench");
    let text = std::fs::read_to_string(&file).expect("read");
    let wronged = text.replace(
        "Date(year: 2000, month: 2, day: 29)",
        "Date(year: 2000, month: 3, day: 1)",
    );
    assert!(wronged != text, "the expected date is not in tests.bench");
    std::fs::write(&file, wronged).expect("write");
    let o = Command::new(WB)
        .args(["bench", "run"])
        .arg(file)
        .arg("checkKnown")
        .args(["--engine", "tree"])
        .output()
        .expect("run wb");
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out != "[]\n" && out.trim() != "[]", "vacuous: {out}");
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for entry in std::fs::read_dir(from).expect("read_dir") {
        let entry = entry.expect("entry");
        let dest = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &dest);
        } else {
            std::fs::copy(entry.path(), &dest).expect("copy");
        }
    }
}
