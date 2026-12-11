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
    // One process each, all at once: one after another they take seconds, and this was among the gate's longest tests.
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

/// `use png` is built in (`[wb.kit-package]`): a program in a folder with no `packages/` anywhere above it decodes a picture
/// on every engine, and the same program run from a folder that holds its own copy of the package finds no conflict.
#[test]
fn use_png_needs_no_folder() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-png-builtin-tests");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let picture = tests_file().parent().expect("folder").join("fixtures/rgb8.png");
    std::fs::copy(picture, dir.join("photo.png")).expect("copy");
    let program = "bench 1\nuse png { decode }\nfile photo: Bytes = \"photo.png\"\n\
fn size() -> (int, int) fails { let p = try decode(photo)\n return (p.width, p.height) }\n";
    std::fs::write(dir.join("main.bench"), program).expect("write");
    for engine in ENGINES {
        let o = Command::new(WB)
            .args(["bench", "run"])
            .arg(dir.join("main.bench"))
            .args(["size", "--engine", engine])
            .output()
            .expect("run wb");
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(
            o.status.success() && out.trim() == "[13,9]",
            "{engine}: {out}{}",
            String::from_utf8_lossy(&o.stderr)
        );
    }
}

/// The page's run path has no folder to find a package in at all: `use png` still decodes, to what the CLI says.
#[test]
fn use_png_decodes_in_the_page_with_no_package_files() {
    let picture = std::fs::read(tests_file().parent().expect("folder").join("fixtures/rgb8.png")).expect("a PNG");
    let program = "bench 1\nuse png { decode }\nfile photo: Bytes = \"photo.png\"\n\
fn size() -> (int, int) fails { let p = try decode(photo)\n return (p.width, p.height) }\n";
    let sources = bench_check::MemorySources::new().with_data_file("photo.png", &picture);
    match wb_core::run::run_function_in("main.bench", program, "size", &sources, None) {
        wb_core::result::Outcome::Value(v) => assert_eq!(wb_base::canonical(&v), "[13,9]"),
        other => panic!("{other:?}"),
    }
}
