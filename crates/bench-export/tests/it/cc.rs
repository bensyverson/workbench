//! The C compilers a test can use, and compile-and-run helpers. A compile counts any warning as a failure.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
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
/// A sanitized build compiles at `-O0` unless `WB_SWEEP=full`, and a build made before is not made again
/// (`crate::cc_cache`).
pub fn compile(exe: &str, sources: &[&Path], out: &Path, flags: &[&str]) -> Result<(), String> {
    let flags = crate::cc_cache::gate_flags(flags, wb_sweep::Sweep::new().full());
    let (libs, flags): (Vec<&str>, Vec<&str>) = flags.into_iter().partition(|f| f.starts_with("-l"));
    let mut args: Vec<OsString> = ["-std=c11", "-Wall", "-Wextra", "-Werror", "-ffp-contract=off", "-I"]
        .map(OsString::from)
        .to_vec();
    args.push(c_dir().into());
    args.extend(flags.iter().map(OsString::from));
    args.extend(sources.iter().map(|s| s.as_os_str().to_owned()));
    let o = crate::cc_cache::compile(&[exe.to_string()], &args, &libs, None, out, &crate::cc_cache::dir())?;
    if o.status.success() && o.stderr.is_empty() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).to_string())
    }
}

/// Compiles one source to an object with `flags` as written (no `-Werror` unless they ask), from the cache
/// when it was built before. A vendored codec takes seconds under the sanitizers and never changes.
pub fn object(exe: &str, source: &Path, flags: &[&str], obj: &Path) -> Output {
    let mut args: Vec<OsString> = ["-std=c11", "-ffp-contract=off", "-c", "-I"]
        .map(OsString::from)
        .to_vec();
    args.push(c_dir().into());
    args.extend(flags.iter().map(OsString::from));
    args.push(source.into());
    crate::cc_cache::compile(&[exe.to_string()], &args, &[], None, obj, &crate::cc_cache::dir())
        .unwrap_or_else(|e| panic!("{e}"))
}

/// Compiles `sources` like [`compile`] and answers the binary's path, but the compile is shared: `key`
/// names the build (see [`build_key`]: everything the compile reads decides it), and a later ask with the
/// same key runs no compiler and answers the first call's binary. The binary lives in a scratch folder of
/// its own, so the first build's `-I` folders (which outlive it) stay valid. A warning still fails the
/// build, on the miss that compiles it.
pub fn compile_shared(key: &str, exe: &str, sources: &[&Path], flags: &[&str]) -> Result<PathBuf, String> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, PathBuf>>> = OnceLock::new();
    static N: AtomicU32 = AtomicU32::new(0);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(hit) = cache.lock().expect("cache").get(key) {
        return Ok(hit.clone());
    }
    let dir = scratch("shared");
    let out = dir.join(format!("bin-{}", N.fetch_add(1, Ordering::Relaxed)));
    compile(exe, sources, &out, flags)?;
    cache.lock().expect("cache").insert(key.to_string(), out.clone());
    Ok(out)
}

/// A build's key for [compile_shared]: everything the compile reads decides it — the compiler, the
/// flags, the texts the caller gives (the driver, the generated unit and header, the math library, the
/// hash), and the crate's C headers, which an #include may reach through the -I every compile carries.
/// Two builds with the same key read the same bytes.
pub fn build_key(exe: &str, flags: &[&str], texts: &[&str]) -> String {
    let mut key = String::new();
    key.push_str(exe);
    key.push('|');
    key.push_str(&format!("{flags:?}"));
    for t in texts {
        key.push('|');
        key.push_str(t);
    }
    if let Ok(entries) = std::fs::read_dir(c_dir()) {
        let mut headers: Vec<(String, String)> = Vec::new();
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "h")
                && let Ok(t) = std::fs::read_to_string(&p)
            {
                headers.push((p.display().to_string(), t));
            }
        }
        headers.sort();
        for (name, t) in headers {
            key.push('|');
            key.push_str(&name);
            key.push('|');
            key.push_str(&t);
        }
    }
    wb_base::sha256_hex(key.as_bytes())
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The shared compile: a key names the build (the texts that decide it, the flags, the compiler),
    /// so the same key runs no compiler a second time and answers the first call's binary; a different
    /// key is a different build with its own binary. The key's making is the caller's: these tests hold
    /// the cache to its half of the bargain.
    #[test]
    fn the_shared_compile_reuses_one_binary_per_distinct_build() {
        let Some((_, exe)) = compilers().into_iter().next() else {
            eprintln!("skipping: no C compiler");
            return;
        };
        let dir = scratch("cc-cache");
        let src = dir.join("hello.c");
        std::fs::write(
            &src,
            "#include <stdio.h>\nint main(void) { puts(\"one\"); return 0; }\n",
        )
        .expect("write");
        let first = compile_shared("hello-one", &exe, &[&src], &[]).expect("compiles");
        let out = Command::new(&first).output().expect("runs");
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "one");
        // the same key: the cache answers the first binary, no compiler runs
        let again = compile_shared("hello-one", &exe, &[&src], &[]).expect("compiles");
        assert_eq!(again, first, "the same key reuses its binary");
        // a different key is a different build, whatever the source
        let other = compile_shared("hello-other", &exe, &[&src], &[]).expect("compiles");
        assert_ne!(other, first, "a different key builds its own binary");
        // the flags are part of what the key must say: a flagged build gets its own binary too
        let flagged = compile_shared("hello-one-flagged", &exe, &[&src], &["-DHELLO=1"]).expect("compiles");
        assert_ne!(flagged, first);
        assert_ne!(flagged, other);
    }
}
