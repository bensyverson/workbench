//! Every example and dogfood Program lowers (leaf xcOG9g): the checker can accept what lowering
//! refuses, and `wb bench check` now warns `W018` when it does. This walks the repo's own entry
//! files and holds that every refusal is on the allow-list below, with its reason. A Program that
//! cannot lower is a finding: it stays on the list until its form lowers, and an entry that lowers
//! fails the test, so the list cannot rot.
//!
//! The walk: `examples/<name>/*.bench` (entry files; a `packages/` folder holds parts, not
//! entries), `crates/fixtures/workbench-page/<name>/*.bench` (the test fixtures), the top-level `*.bench` of every
//! `scripts/*-dogfood/` folder, and `scripts/dmg-dogfood/reference/*.bench` (the reference
//! games). The dogfood legs' files are not walked: they check only after their folder's
//! `setup.sh` lays the packages beside them. A file that does not check has no lowering to warn
//! about (`W018` is a warning, shown only once a file checks clean), so it is skipped.

use std::path::{Path, PathBuf};
use std::process::Command;

const WB: &str = env!("CARGO_BIN_EXE_wb");

/// Programs that do not lower today: `(file below the repo root, Program name, why)`.
const ALLOWED: &[(&str, &str, &str)] = &[(
    "examples/slow/slow.bench",
    "slow",
    "on purpose: `==` on a Param keeps the example on the interpreter, where an update can outlast a compiled hook's budget (wb-run/tests/it/slow_example.rs holds it)",
)];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The `*.bench` files directly in `dir`, in order.
fn bench_files_in(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()));
    for e in entries.flatten() {
        let p = e.path();
        if p.is_file() && p.extension().is_some_and(|x| x == "bench") {
            out.push(p);
        }
    }
}

/// The folders directly in `dir`, in order.
fn subdirs(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()));
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            out.push(p);
        }
    }
    out.sort();
}

#[test]
fn every_example_and_dogfood_program_lowers() {
    let repo = repo();
    let mut files = Vec::new();
    let mut ex = Vec::new();
    subdirs(&repo.join("examples"), &mut ex);
    for d in &ex {
        bench_files_in(d, &mut files);
    }
    bench_files_in(&repo.join("crates/fixtures/workbench-page/camera"), &mut files);
    bench_files_in(&repo.join("crates/fixtures/workbench-page/survey"), &mut files);
    let mut dogs = Vec::new();
    subdirs(&repo.join("scripts"), &mut dogs);
    for d in dogs
        .iter()
        .filter(|d| d.file_name().is_some_and(|n| n.to_string_lossy().ends_with("-dogfood")))
    {
        bench_files_in(d, &mut files);
    }
    bench_files_in(&repo.join("scripts/dmg-dogfood/reference"), &mut files);
    files.sort();
    assert!(files.len() >= 25, "the walk found only {} files", files.len());

    let mut found: Vec<(String, String)> = Vec::new();
    let mut skipped = 0;
    for f in &files {
        let rel = f
            .strip_prefix(&repo)
            .expect("under the repo")
            .to_string_lossy()
            .into_owned();
        let o = Command::new(WB)
            .arg("bench")
            .arg("check")
            .arg(f)
            .output()
            .expect("run wb");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        match o.status.code() {
            Some(0) => {}
            // a file that does not check has no lowering to warn about
            Some(1) => {
                skipped += 1;
                continue;
            }
            other => panic!("{rel}: `wb bench check` exited {other:?}: {text}"),
        }
        for line in text.lines() {
            if let Some(rest) = line.split("W018 ").nth(1) {
                let name = rest
                    .split("Program `")
                    .nth(1)
                    .and_then(|r| r.split('`').next())
                    .unwrap_or("?")
                    .to_string();
                found.push((rel.clone(), name));
            }
        }
    }
    // Every refusal found is on the allow-list, with its reason.
    for (file, name) in &found {
        let ok = ALLOWED.iter().any(|(f, n, _)| f == file && n == name);
        assert!(
            ok,
            "{file}: Program `{name}` does not lower and is not on the allow-list; the reason belongs there, or the form should lower"
        );
    }
    // And every allow-list entry is still refused, so the list cannot rot.
    for (file, name, why) in ALLOWED {
        let seen = found.iter().any(|(f, n)| f == file && n == name);
        assert!(
            seen,
            "the allow-list entry {file} (`{name}`) lowers now: {why}. Remove it from ALLOWED."
        );
    }
    assert!(
        skipped < files.len(),
        "every walked file failed to check: the walk is broken"
    );
}
