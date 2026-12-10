//! The kit's `json` package (`bench/packages/json`): `bench/tests/json/tests.bench` holds its checks,
//! each a function that returns the problems it found. Every one must come back empty on the tree
//! walker, the IR, the LIR and the compiled engine.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

const CHECKS: [&str; 9] = [
    "checkPrint",
    "checkPretty",
    "checkPositions",
    "checkRefusals",
    "checkRoundTrip",
    "checkScalars",
    "checkStrings",
    "checkStructure",
    "checkTypedReads",
];

const ENGINES: [&str; 4] = ["tree", "ir", "lir", "wasm"];

fn tests_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/tests/json/tests.bench")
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

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for entry in std::fs::read_dir(from).expect("read_dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        let dest = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &dest);
        } else {
            std::fs::copy(&path, &dest).expect("copy");
        }
    }
}

/// The suite is not vacuous: a wrong expectation turns `checkPrint` red.
#[test]
fn a_wrong_expectation_is_reported() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-json-package-tests");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("packages")).expect("mkdir");
    let source = tests_file();
    let source = source.parent().expect("folder");
    std::fs::copy(source.join("tests.bench"), dir.join("tests.bench")).expect("copy");
    // The copy must still find the package, which lives above the real folder: copy it in.
    copy_dir(&source.join("../../packages/json"), &dir.join("packages/json"));
    let mut text = std::fs::read_to_string(dir.join("tests.bench")).expect("read");
    assert!(
        text.contains("printed(\"whole number\", .number(n: 3), \"3\")"),
        "the line to mutate is gone"
    );
    text = text.replace(
        "printed(\"whole number\", .number(n: 3), \"3\")",
        "printed(\"whole number\", .number(n: 3), \"4\")",
    );
    std::fs::write(dir.join("tests.bench"), text).expect("write");
    let o = Command::new(WB)
        .args(["bench", "run"])
        .arg(dir.join("tests.bench"))
        .args(["checkPrint", "--engine", "wasm"])
        .output()
        .expect("run wb");
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("whole number: printed 3, not 4"),
        "{out}{}",
        String::from_utf8_lossy(&o.stderr)
    );
}
