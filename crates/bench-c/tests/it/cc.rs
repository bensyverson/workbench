//! The C compilers a test can use, and a compile that counts any warning as a failure. The engine's own
//! compiler discovery is a later leaf; this is the tests' minimum.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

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
/// error is the compiler's own text. `syntax_only` stops after parsing (no output file). A sanitized build
/// compiles at `-O0` unless `WB_SWEEP=full`, and a build made before is not made again (`crate::cc_cache`).
pub fn compile(cc: &Cc, sources: &[&Path], out: &Path, flags: &[&str]) -> Result<(), String> {
    let flags = crate::cc_cache::gate_flags(flags, wb_sweep::Sweep::new().full());
    let mut args: Vec<OsString> = ["-std=c11", "-Wall", "-Wextra", "-Werror", "-ffp-contract=off", "-I"]
        .map(OsString::from)
        .to_vec();
    args.push(c_dir().into());
    args.extend(flags.iter().map(OsString::from));
    let syntax_only = flags.contains(&"-fsyntax-only");
    args.extend(sources.iter().map(|s| s.as_os_str().to_owned()));
    let o = if syntax_only {
        Command::new(cc.exe)
            .args(&args)
            .output()
            .map_err(|e| format!("{}: {e}", cc.exe))?
    } else {
        let words = [cc.exe.to_string()];
        crate::cc_cache::compile(&words, &args, &["-lm"], None, out, &crate::cc_cache::dir())?
    };
    if o.status.success() && o.stderr.is_empty() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).to_string())
    }
}

/// The longest a compiled test program may run, in seconds: the slowest real corpus program takes
/// about a second at `-O0` under the sanitizers, so this only ever ends a hang. `WB_C_RUN_LIMIT_SECS`
/// overrides it.
pub fn run_limit() -> Duration {
    let secs = std::env::var("WB_C_RUN_LIMIT_SECS").ok().map_or(20, |v| {
        v.parse()
            .unwrap_or_else(|_| panic!("WB_C_RUN_LIMIT_SECS={v}: not a number of seconds"))
    });
    Duration::from_secs(secs)
}

/// Runs `cmd` to the end like `Command::output`, optionally feeding it `stdin`, but for at most
/// `limit`: past it the child's whole process group is killed (so nothing keeps spinning) and the
/// error says `timed out`.
pub fn run_limited(cmd: &mut Command, stdin: Option<Vec<u8>>, limit: Duration) -> Result<Output, String> {
    cmd.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let pgid = child.id();
    // Each pipe is drained on its own thread: a child's output fills the pipe before its input is all in.
    let writer = stdin.map(|bytes| {
        let mut pipe = child.stdin.take().unwrap();
        std::thread::spawn(move || {
            let _ = pipe.write_all(&bytes);
        })
    });
    fn drain(mut r: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = r.read_to_end(&mut v);
            v
        })
    }
    let out = drain(child.stdout.take().unwrap());
    let err = drain(child.stderr.take().unwrap());
    let start = Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break Ok(s),
            None if start.elapsed() >= limit => break Err(()),
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    let status = match status {
        Ok(s) => s,
        Err(()) => {
            // `kill -KILL -<pgid>` takes the group; the child alone is the fallback.
            let _ = Command::new("kill").arg("-KILL").arg(format!("-{pgid}")).status();
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("timed out after {} s (killed)", limit.as_secs_f64()));
        }
    };
    if let Some(w) = writer {
        let _ = w.join();
    }
    Ok(Output {
        status,
        stdout: out.join().unwrap(),
        stderr: err.join().unwrap(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPIN: &str = "#include <stdio.h>\n#include <unistd.h>\nint main(void){ if (fork()==0) { for(;;); } \
        FILE*f=fopen(\"pid\",\"w\"); fprintf(f,\"%d\",(int)getpid()); fclose(f); for(;;); }\n";

    #[test]
    fn a_looping_program_is_killed_with_its_children_at_the_limit() {
        let Some(cc) = compilers().into_iter().next() else {
            return;
        };
        let dir = scratch("spin");
        let src = dir.join("spin.c");
        std::fs::write(&src, SPIN).unwrap();
        let exe = dir.join("spin");
        let flags = ["-O0", "-Wno-error"];
        compile(&cc, &[&src], &exe, &flags).unwrap();
        let start = Instant::now();
        let r = run_limited(Command::new(&exe).current_dir(&dir), None, Duration::from_secs(1));
        let e = r.expect_err("a loop must not finish");
        assert!(e.contains("timed out"), "{e}");
        assert!(start.elapsed() < Duration::from_secs(10), "took {:?}", start.elapsed());
        let pid = std::fs::read_to_string(dir.join("pid")).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let alive = Command::new("kill")
            .args(["-0", pid.trim()])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(!alive, "the child {pid} is still running");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_program_that_ends_gives_its_output_and_takes_its_input() {
        let r = run_limited(
            &mut Command::new("cat"),
            Some(vec![b'x'; 300_000]),
            Duration::from_secs(20),
        )
        .unwrap();
        assert!(r.status.success());
        assert_eq!(r.stdout.len(), 300_000);
    }
}
