//! The kit's `wav` package (`bench/packages/wav`): `bench/tests/wav/tests.bench` holds its checks,
//! each a function that returns the problems it found. Every one must come back empty on the
//! tree walker, the IR, the LIR and the compiled engine, which also pins that the four agree.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

const CHECKS: [&str; 5] = [
    "checkEncodeHeader",
    "checkEncodeRefusals",
    "checkRoundTrip",
    "checkDecodeHandBuilt",
    "checkDecodeRefusals",
];

const ENGINES: [&str; 4] = ["tree", "ir", "lir", "wasm"];

fn tests_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/tests/wav/tests.bench")
}

fn run(function: &str, engine: &str) -> Output {
    Command::new(WB)
        .args(["bench", "run"])
        .arg(tests_file())
        .args([function, "--engine", engine])
        .output()
        .expect("run wb")
}

#[test]
fn every_check_comes_back_empty_on_every_engine() {
    // One process each, all at once: one after another they take seconds.
    std::thread::scope(|s| {
        for function in CHECKS {
            for engine in ENGINES {
                s.spawn(move || {
                    let o = run(function, engine);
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

/// A check that finds a problem says so: the suite is not vacuous. Breaking one expected byte of
/// the header must fail `checkEncodeHeader`, so a one-character change to it turns that check red.
#[test]
fn a_wrong_expected_byte_is_reported() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-wav-package-tests");
    let _ = std::fs::remove_dir_all(&dir);
    let tests = tests_file();
    let source = tests.parent().expect("folder");
    std::fs::create_dir_all(dir.join("packages/wav")).expect("mkdir");
    // The copy must still find the package, which lives above the real folder: link it in.
    let pkg = source.join("../../packages/wav");
    for entry in std::fs::read_dir(&pkg).expect("read_dir") {
        let entry = entry.expect("entry");
        std::fs::copy(entry.path(), dir.join("packages/wav").join(entry.file_name())).expect("copy");
    }
    let copy = dir.join("tests.bench");
    let text = std::fs::read_to_string(&tests).expect("read");
    // The mono header's rate field is 68, 172, 0, 0 (44100 little-endian); break it and the check
    // must say the bytes differ.
    let broken = text.replacen("68, 172, 0, 0", "68, 173, 0, 0", 1);
    assert_ne!(broken, text, "the expected bytes were not found to break");
    std::fs::write(&copy, broken).expect("write");
    let o = Command::new(WB)
        .args(["bench", "run"])
        .arg(&copy)
        .args(["checkEncodeHeader", "--engine", "tree"])
        .output()
        .expect("run wb");
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("mono: wrote"),
        "{out}{}",
        String::from_utf8_lossy(&o.stderr)
    );
}
