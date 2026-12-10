//! The kit's `date` package (`bench/packages/date`): `bench/tests/date/tests.bench` holds its
//! checks, each a function that returns the problems it found. Every one must come back empty on
//! the tree walker, the IR, the LIR and the compiled engine. The criterion's sweep — every day
//! from year 1 to 9999 round-tripping between day number and date — is the release run's (`WB_SWEEP=full`), in
//! thousand-year ranges run side by side; the prerelease run takes the calendar's rule changes and a seeded sample. The
//! whole sweep takes a little over
//! 20 M steps (bisected 2026-12-09, on tree; the count is the same on every engine) and one
//! call's default budget is 10,000,000 steps (bench/LANGUAGE.md `[decide.budgets]`), while one
//! thousand-year range takes about 2.1 M.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use wb_sweep::Sweep;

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

/// Every day of the years `from` to `to` round-trips between day number and date, on every engine, 8 runs at a time.
fn round_trip(ranges: &[(i64, i64)]) {
    let tasks: Vec<(i64, i64, &str)> = ranges.iter().flat_map(|(f, t)| ENGINES.map(|e| (*f, *t, e))).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8.min(tasks.len()))
            .map(|_| {
                scope.spawn(|| {
                    while let Some((from, to, engine)) = tasks.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let o = run("checkRoundtrip", Some(&format!("[{from}, {to}]")), engine);
                        let out = String::from_utf8_lossy(&o.stdout);
                        assert!(
                            o.status.success() && out.trim() == "[]",
                            "checkRoundtrip {from}..{to} on {engine}: {out}{}",
                            String::from_utf8_lossy(&o.stderr)
                        );
                    }
                })
            })
            .collect();
        for w in workers {
            if let Err(e) = w.join() {
                std::panic::resume_unwind(e);
            }
        }
    });
}

/// The fast suite's share of the sweep: the calendar's two ends and the years a Program sees today. The rest is the
/// prerelease test below.
#[test]
fn roundtrip_at_the_ends_and_near_now() {
    round_trip(&[(1, 10), (1900, 2100), (9990, 9999)]);
}

/// Where the calendar's rules change: the first leap year, each century (a leap year only every fourth), the 400-year
/// cycle, the first and last years; each with a year either side.
const EDGE_YEARS: [i64; 21] = [
    1, 4, 8, 100, 200, 300, 400, 500, 1600, 1700, 1800, 1900, 2000, 2100, 2400, 2800, 4000, 4800, 8000, 9996, 9999,
];

/// The years to round-trip: the edges, each with one year either side, and 14 windows of 20 years (the first and last of 1..=9999 and twelve at seeded places); under
/// `WB_SWEEP=full`, every year, in thousand-year ranges (one range takes about 2.1 M steps and a call's budget is
/// 10 M, bench/LANGUAGE.md `[decide.budgets]`).
fn year_ranges(sweep: &Sweep) -> Vec<(i64, i64)> {
    if sweep.full() {
        return (0..10).map(|i| (i * 1000 + 1, ((i + 1) * 1000).min(9999))).collect();
    }
    let mut ranges: Vec<(i64, i64)> = EDGE_YEARS.iter().map(|e| ((e - 1).max(1), (e + 1).min(9999))).collect();
    ranges.extend(sweep.ints(1, 9980, &[], 12).into_iter().map(|from| (from, from + 19)));
    ranges
}

#[test]
#[ignore = "prerelease"]
fn roundtrip_every_year_edges_and_a_sample() {
    let sweep = Sweep::new();
    round_trip(&year_ranges(&sweep));
}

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
