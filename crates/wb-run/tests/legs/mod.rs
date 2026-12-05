//! The stage 2 dogfood's legs (`scripts/bench-pkg-dogfood/legs/`) loaded as packages: each leg's
//! top-level `.bench` files, its `data/` files, and its `packages/<name>/<name>.bench` libraries.
//! The legs are read in place and never changed.

use bench_check::{Checked, MemorySources, check};
use std::path::{Path, PathBuf};

pub fn leg_dir(leg: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/bench-pkg-dogfood/legs")
        .join(leg)
}

fn sorted(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.map(|e| e.expect("entry").path()).collect(),
        Err(_) => Vec::new(),
    };
    out.sort();
    out
}

/// The leg's `entry` file checked with everything beside it, leaked for the run's lifetime.
pub fn checked_leg(leg: &str, entry: &str) -> &'static Checked {
    let dir = leg_dir(leg);
    let mut m = MemorySources::new();
    for p in sorted(&dir) {
        let name = p.file_name().and_then(|n| n.to_str()).expect("name").to_string();
        if p.extension().is_some_and(|x| x == "bench") {
            m = m.with_file(&name, &std::fs::read_to_string(&p).expect("read"));
        }
    }
    for p in sorted(&dir.join("data")) {
        let name = p.file_name().and_then(|n| n.to_str()).expect("name");
        m = m.with_data_file(&format!("data/{name}"), &std::fs::read(&p).expect("read"));
    }
    for pkg in sorted(&dir.join("packages")) {
        let name = pkg.file_name().and_then(|n| n.to_str()).expect("name").to_string();
        let text = std::fs::read_to_string(pkg.join(format!("{name}.bench"))).expect("package");
        m = m.with_package(&name, &text);
    }
    let src = std::fs::read_to_string(dir.join(entry)).expect("entry");
    let ck = check(entry, &src, &m);
    assert!(ck.ok(), "{leg}/{entry} does not check: {:?}", ck.codes());
    Box::leak(Box::new(ck))
}
