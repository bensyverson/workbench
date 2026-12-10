//! The kit's `png` package (`bench/packages/png`): `bench/tests/png/tests.bench` holds its checks,
//! each a function that returns the problems it found. Every one must come back empty on the
//! tree walker, the IR, the LIR and the compiled engine, which also pins that the four count and
//! trap alike (the package's own budgets are in its README).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

const CHECKS: [&str; 7] = [
    "checkChecksums",
    "checkDecode",
    "checkSliced",
    "checkEncode",
    "checkEncodeRefusals",
    "checkZlib",
    "checkRefusals",
];

const ENGINES: [&str; 4] = ["tree", "ir", "lir", "wasm"];

fn tests_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/tests/png/tests.bench")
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
    for function in CHECKS {
        for engine in ENGINES {
            let o = run(function, engine);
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

/// A check that finds a problem says so: the suite is not vacuous. Decoding the wrong pixels must
/// not pass, so a one-byte change to a fixture's expected output turns `checkDecode` red.
#[test]
fn a_wrong_expected_pixel_is_reported() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-png-package-tests");
    let _ = std::fs::remove_dir_all(&dir);
    let tests = tests_file();
    let source = tests.parent().expect("folder");
    std::fs::create_dir_all(dir.join("fixtures")).expect("mkdir");
    std::fs::create_dir_all(dir.join("golden")).expect("mkdir");
    for entry in std::fs::read_dir(source.join("fixtures")).expect("read_dir") {
        let entry = entry.expect("entry");
        std::fs::copy(entry.path(), dir.join("fixtures").join(entry.file_name())).expect("copy");
    }
    for entry in std::fs::read_dir(source.join("golden")).expect("read_dir") {
        let entry = entry.expect("entry");
        std::fs::copy(entry.path(), dir.join("golden").join(entry.file_name())).expect("copy");
    }
    for name in ["tests.bench", "fixtures.bench"] {
        std::fs::copy(source.join(name), dir.join(name)).expect("copy");
    }
    // The copy must still find the package, which lives above the real folder: link it in.
    let packages = dir.join("packages");
    std::fs::create_dir_all(&packages).expect("mkdir");
    let png = source.join("../../packages/png");
    std::fs::create_dir_all(packages.join("png")).expect("mkdir");
    for entry in std::fs::read_dir(&png).expect("read_dir") {
        let entry = entry.expect("entry");
        std::fs::copy(entry.path(), packages.join("png").join(entry.file_name())).expect("copy");
    }
    let target = dir.join("fixtures/rgb8.rgba");
    let mut want = std::fs::read(&target).expect("read");
    want[5] ^= 1;
    std::fs::write(&target, want).expect("write");
    let o = Command::new(WB)
        .args(["bench", "run"])
        .arg(dir.join("tests.bench"))
        .args(["checkDecode", "--engine", "wasm"])
        .output()
        .expect("run wb");
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("rgb8: the pixels differ"),
        "{out}{}",
        String::from_utf8_lossy(&o.stderr)
    );
}
