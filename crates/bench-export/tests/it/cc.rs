//! The C compilers a test can use, and compile-and-run helpers. A compile counts any warning as a failure.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

/// The compiler to use: `WB_CC`, else clang, else a real gcc (on macOS `gcc` is clang). `None` when the
/// machine has neither (a test says so and returns).
pub fn compilers() -> Vec<(&'static str, String)> {
    let mut v = Vec::new();
    let version = |exe: &str| {
        let out = Command::new(exe).arg("--version").output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).to_string())
    };
    if version("clang").is_some_and(|t| t.contains("clang")) {
        v.push(("clang", "clang".to_string()));
    }
    if version("gcc").is_some_and(|t| !t.contains("clang")) {
        v.push(("gcc", "gcc".to_string()));
    }
    v
}

pub fn c_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("c")
}

/// A scratch folder of its own under the target directory.
pub fn scratch(tag: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "bench-export-{tag}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Compiles `sources` with `-std=c11 -Wall -Wextra -Werror` and `flags`; the error is the compiler's text.
pub fn compile(exe: &str, sources: &[&Path], out: &Path, flags: &[&str]) -> Result<(), String> {
    let mut cmd = Command::new(exe);
    cmd.args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-ffp-contract=off"])
        .arg("-I")
        .arg(c_dir())
        .args(flags)
        .arg("-o")
        .arg(out)
        .args(sources);
    let o = cmd.output().map_err(|e| format!("{exe}: {e}"))?;
    if o.status.success() && o.stderr.is_empty() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).to_string())
    }
}

pub fn hash_c() -> PathBuf {
    c_dir().join("hash.c")
}

pub fn json_c() -> PathBuf {
    c_dir().join("json.c")
}

pub fn platform_cli_c() -> PathBuf {
    c_dir().join("platform_cli.c")
}
