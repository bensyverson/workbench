//! The C compilers a test can use, and a compile that counts any warning as a failure. The engine's own
//! compiler discovery is a later leaf; this is the tests' minimum.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Debug)]
pub struct Cc {
    pub name: &'static str,
    pub exe: &'static str,
}

fn version(exe: &str) -> Option<String> {
    let out = Command::new(exe).arg("--version").output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).to_string())
}

/// clang if there is one, and a real gcc if there is one (on macOS `gcc` is clang under another name).
pub fn compilers() -> Vec<Cc> {
    let mut v = Vec::new();
    if version("clang").is_some_and(|t| t.contains("clang")) {
        v.push(Cc {
            name: "clang",
            exe: "clang",
        });
    }
    if version("gcc").is_some_and(|t| !t.contains("clang")) {
        v.push(Cc {
            name: "gcc",
            exe: "gcc",
        });
    }
    v
}

pub fn gcc_missing_note() {
    if !compilers().iter().any(|c| c.name == "gcc") {
        eprintln!("skipping the gcc cases: no gcc (a real one, not clang under that name) on PATH");
    }
}

/// A scratch folder of its own under the target directory.
pub fn scratch(tag: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "bench-c-{tag}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

pub fn c_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("c")
}

/// Compiles `sources` to `out` with `-std=c11 -Wall -Wextra -Werror -ffp-contract=off` and `flags`; the
/// error is the compiler's own text. `syntax_only` stops after parsing (no output file).
pub fn compile(cc: &Cc, sources: &[&Path], out: &Path, flags: &[&str]) -> Result<(), String> {
    let mut cmd = Command::new(cc.exe);
    cmd.args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-ffp-contract=off"])
        .arg("-I")
        .arg(c_dir())
        .args(flags);
    if !flags.contains(&"-fsyntax-only") {
        cmd.arg("-o").arg(out);
    }
    cmd.args(sources);
    if !flags.contains(&"-fsyntax-only") {
        cmd.arg("-lm");
    }
    let o = cmd.output().map_err(|e| format!("{}: {e}", cc.exe))?;
    if o.status.success() && o.stderr.is_empty() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).to_string())
    }
}
