//! The kit's own Bench packages (`kit/bench/packages/`: `workbench`, `units`) check clean through
//! `kit/bench/packages/check.bench`, so a stale manifest hash or a bad edit fails the suite.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}
fn all(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}
fn kit_packages() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kit/bench/packages")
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

#[test]
fn the_kit_packages_check_clean_with_warnings_denied() {
    let entry = kit_packages().join("check.bench");
    let o = wb(&["bench", "check", "--deny-warnings", entry.to_str().expect("utf-8")]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "kit/bench/packages/check.bench must check clean; after editing a package, run \
         `wb package hash kit/bench/packages/<package>`:\n{}",
        all(&o)
    );
    assert!(all(&o).contains("ok "), "{}", all(&o));
}

#[test]
fn an_edit_without_a_rehash_fails_the_check() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-kit-packages-stale");
    let _ = std::fs::remove_dir_all(&dir);
    // The folder keeps its name: `use "<name>"` looks for `packages/<name>/` upward.
    let packages = dir.join("packages");
    copy_dir(&kit_packages(), &packages);
    let module = packages.join("workbench/workbench.bench");
    let mut text = std::fs::read_to_string(&module).expect("read");
    text.push_str("// an edit after hashing\n");
    std::fs::write(&module, text).expect("write");
    let entry = packages.join("check.bench");
    let o = wb(&["bench", "check", "--deny-warnings", entry.to_str().expect("utf-8")]);
    assert_eq!(o.status.code(), Some(1), "{}", all(&o));
    assert!(all(&o).contains("K006"), "{}", all(&o));
}
