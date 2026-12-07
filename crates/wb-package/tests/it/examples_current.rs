//! Every package manifest the repo ships under `examples/` and `kit/bench/packages/` lists its files' current hashes
//! (K006), so an edit to a package file without `wb package hash` fails the suite instead of the page (leaf 6pMpyq:
//! the camera example's `scene` manifest had gone stale unseen).

use std::path::{Path, PathBuf};
use wb_package::{Files, MANIFEST_PATH, check_package};

fn manifests(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            manifests(&path, out);
        } else if path.file_name().is_some_and(|n| n == MANIFEST_PATH) {
            out.push(path);
        }
    }
}

fn read_files(dir: &Path, prefix: &str, out: &mut Files) {
    for entry in std::fs::read_dir(dir).expect("read_dir").flatten() {
        let path = entry.path();
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if path.is_dir() {
            read_files(&path, &format!("{name}/"), out);
        } else {
            out.insert(name, std::fs::read(&path).expect("read"));
        }
    }
}

/// The folders of the repo whose packages must be current.
fn roots() -> [PathBuf; 2] {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    [repo.join("examples"), repo.join("kit/bench/packages")]
}

#[test]
fn every_manifest_under_examples_and_the_kit_lists_current_hashes() {
    let mut found = Vec::new();
    for root in roots() {
        manifests(&root, &mut found);
    }
    assert!(found.len() > 20, "the sweep finds the repo's packages: {}", found.len());
    let mut stale = Vec::new();
    for manifest in &found {
        let dir = manifest.parent().expect("a folder");
        let mut files = Files::new();
        read_files(dir, "", &mut files);
        let checked = check_package(&files);
        if checked.diagnostics.iter().any(|d| d.code == "K006") {
            stale.push(dir.display().to_string());
        }
    }
    assert!(
        stale.is_empty(),
        "stale manifests (run `wb package hash <dir>`): {stale:#?}"
    );
}

#[test]
fn a_stale_manifest_is_what_the_sweep_would_flag() {
    let mut files = Files::new();
    files.insert(
        MANIFEST_PATH.to_string(),
        br#"{"name":"a","version":"1.0.0","modules":["a.bench"],"files":{"a.bench":"sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="}}"#.to_vec(),
    );
    files.insert("a.bench".to_string(), b"pub fn f() {}\n".to_vec());
    assert!(check_package(&files).diagnostics.iter().any(|d| d.code == "K006"));
}
