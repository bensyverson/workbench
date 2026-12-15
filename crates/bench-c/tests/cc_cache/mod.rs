//! One compile for every test that asks for the same bytes, kept on disk under `target/tmp/cc-cache` so
//! the next run of the suite pays for no C compile whose inputs have not changed.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, Once, OnceLock};
use std::time::{Duration, SystemTime};

/// Entries older than this are removed, so a cache of changing units does not grow for ever.
const KEEP: Duration = Duration::from_secs(14 * 24 * 60 * 60);

/// A scratch folder idle this long belongs to a run that has ended (a test writes in its folder as it runs).
const SCRATCH_KEEP: Duration = Duration::from_secs(30 * 60);
/// The most time one process spends removing them.
const SCRATCH_BUDGET: Duration = Duration::from_secs(5);

/// Where the suite's binaries are kept. `WB_CC_CACHE=off` turns the cache off.
pub fn dir() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("cc-cache")
}

/// What `words --version` says, asked once a process: a new compiler is a new cache.
fn version(words: &[String]) -> Result<String, String> {
    static SEEN: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    let name = words.join(" ");
    if let Some(v) = seen.lock().expect("versions").get(&name) {
        return Ok(v.clone());
    }
    let o = Command::new(&words[0])
        .args(&words[1..])
        .arg("--version")
        .output()
        .map_err(|e| format!("{}: {e}", words[0]))?;
    let v = String::from_utf8_lossy(&o.stdout).to_string();
    seen.lock().expect("versions").insert(name, v.clone());
    Ok(v)
}

fn add(key: &mut Vec<u8>, part: &[u8]) {
    key.extend_from_slice(&(part.len() as u64).to_le_bytes());
    key.extend_from_slice(part);
}

/// The name and bytes of every C source and header in `folder` and the folders below it (vendored code
/// sits in one), which an `#include` can reach.
fn add_folder(key: &mut Vec<u8>, folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        let name = p.file_name().map_or(&[][..], |n| n.as_encoded_bytes());
        if p.is_dir() {
            add(key, b"below");
            add(key, name);
            add_folder(key, &p);
        } else if p.extension().is_some_and(|x| x == "c" || x == "h" || x == "inc") {
            add(key, name);
            add(key, &std::fs::read(&p).unwrap_or_default());
        }
    }
}

/// The variables a C compiler reads that change its output, which the key holds beside its arguments.
const COMPILER_ENV: &[&str] = &[
    "CC",
    "CFLAGS",
    "CPPFLAGS",
    "CPATH",
    "C_INCLUDE_PATH",
    "CPLUS_INCLUDE_PATH",
    "OBJC_INCLUDE_PATH",
    "LIBRARY_PATH",
    "SDKROOT",
    "MACOSX_DEPLOYMENT_TARGET",
];

/// The key of a build: the compiler and every argument, with a file argument read for its bytes (and for
/// what sits beside it) and a folder argument for its sources. Paths are left out, so the same build in
/// another scratch folder has the same key.
fn key_of(
    version: &str,
    words: &[String],
    args: &[OsString],
    libs: &[&str],
    cwd: Option<&Path>,
) -> Result<String, String> {
    let mut key = Vec::new();
    add(&mut key, version.as_bytes());
    for w in words {
        add(&mut key, w.as_bytes());
    }
    if let Some(d) = cwd {
        add_folder(&mut key, d);
    }
    for a in args {
        let path = cwd.map_or_else(|| PathBuf::from(a), |d| d.join(a));
        if path.is_file() {
            add(&mut key, b"file");
            add(&mut key, path.file_name().map_or(&[][..], |n| n.as_encoded_bytes()));
            add(
                &mut key,
                &std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?,
            );
            if let Some(beside) = path.parent() {
                add_folder(&mut key, beside);
            }
        } else if path.is_dir() {
            add(&mut key, b"folder");
            add_folder(&mut key, &path);
        } else {
            add(&mut key, b"word");
            add(&mut key, a.as_encoded_bytes());
        }
    }
    for l in libs {
        add(&mut key, l.as_bytes());
    }
    // The environment the compiler reads changes what it builds (`CPATH` adds an include folder,
    // `SDKROOT` picks the system headers), so a value, or its absence, is part of the key.
    for var in COMPILER_ENV {
        add(&mut key, var.as_bytes());
        add(
            &mut key,
            std::env::var_os(var)
                .as_deref()
                .map_or(&[][..], |v| v.as_encoded_bytes()),
        );
    }
    Ok(wb_base::sha256_hex(&key))
}

fn prune(cache: &Path) {
    let Ok(entries) = std::fs::read_dir(cache) else { return };
    let now = SystemTime::now();
    for e in entries.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > KEEP));
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Removes the test scratch folders (`<tag>-<pid>[-<n>]`) in `tmp` untouched for `keep`, for at most `budget`:
/// every run leaves its own, and a session's gate runs reached 4.7 GB (a folder of an earlier run that wrote
/// in it again within `keep` stays). The time bound lets a first run over a huge backlog finish.
fn prune_scratch(tmp: &Path, keep: Duration, budget: Duration) {
    let Ok(entries) = std::fs::read_dir(tmp) else { return };
    let (now, start) = (SystemTime::now(), std::time::Instant::now());
    let is_scratch = |name: &str| {
        let numbers = name
            .rsplit('-')
            .take_while(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
        (1..=2).contains(&numbers.count())
    };
    for e in entries.flatten() {
        if start.elapsed() > budget {
            return;
        }
        let name = e.file_name();
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > keep));
        if old && e.path().is_dir() && name.to_str().is_some_and(is_scratch) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// `entry` at `out`, as a file of its own (on APFS a clone, so it costs no copy). Not a hard link: with
/// one, about one run in five of bench-export's tests saw a placed binary SIGKILLed; with copies, none of
/// fifteen did. The mechanism is not established.
fn place(entry: &Path, out: &Path) -> bool {
    let _ = std::fs::remove_file(out);
    std::fs::copy(entry, out).is_ok()
}

/// Runs `words` (the compiler and any leading words) with `args`, then `-o out`, then `libs`, in `cwd`.
/// A build that succeeded and said nothing is kept in `cache`; the next ask for the same bytes runs no
/// compiler. A warning or a failure is never kept. A `-g` program is not kept (an object is): its symbols
/// sit in a folder named after the binary it was built as.
pub fn compile(
    words: &[String],
    args: &[OsString],
    libs: &[&str],
    cwd: Option<&Path>,
    out: &Path,
    cache: &Path,
) -> Result<Output, String> {
    let run = |to: &Path| {
        let mut cmd = Command::new(&words[0]);
        cmd.args(&words[1..]).args(args).arg("-o").arg(to).args(libs);
        if let Some(d) = cwd {
            cmd.current_dir(d);
        }
        cmd.output().map_err(|e| format!("{}: {e}", words[0]))
    };
    let out = &cwd.map_or_else(|| out.to_path_buf(), |d| d.join(out));
    let linked_symbols = args.iter().any(|a| a == "-g") && !args.iter().any(|a| a == "-c");
    if linked_symbols || std::env::var_os("WB_CC_CACHE").is_some_and(|v| v == "off") {
        return run(out);
    }
    std::fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    static PRUNE: Once = Once::new();
    PRUNE.call_once(|| {
        prune(&dir());
        if let Some(tmp) = dir().parent() {
            prune_scratch(tmp, SCRATCH_KEEP, SCRATCH_BUDGET);
        }
    });
    let entry = cache.join(key_of(&version(words)?, words, args, libs, cwd)?);
    if entry.is_file() && place(&entry, out) {
        return Ok(Output {
            status: ExitStatus::default(),
            stdout: Vec::new(),
            stderr: Vec::new(),
        });
    }
    static N: AtomicU32 = AtomicU32::new(0);
    let fresh = cache.join(format!(
        "new-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let o = run(&fresh)?;
    if o.status.success() && o.stderr.is_empty() {
        // renamed into place whole, so another process reads the entry or none
        std::fs::rename(&fresh, &entry).map_err(|e| format!("{}: {e}", entry.display()))?;
        if !place(&entry, out) {
            return Err(format!("{}: cannot be placed at {}", entry.display(), out.display()));
        }
    } else if fresh.is_file() {
        let _ = std::fs::rename(&fresh, out);
    }
    Ok(o)
}

/// The flags a test program compiles with. A sanitized build compiles at `-O0` and without `-g` in the
/// gate: clang takes many times longer over a large generated unit at `-O1` under the sanitizers (20 s
/// against 1.8 s on one of 132,000 lines), and they check what the source does at either level. The
/// optimizer is covered by the unsanitized builds. `-g` only adds lines to a sanitizer's report, and its
/// symbols cannot be cached. `full` (the release run) compiles as written.
pub fn gate_flags<'a>(flags: &[&'a str], full: bool) -> Vec<&'a str> {
    if full || !flags.iter().any(|f| f.starts_with("-fsanitize")) {
        return flags.to_vec();
    }
    flags
        .iter()
        .filter(|f| **f != "-g")
        .map(|f| if matches!(*f, "-O1" | "-O2") { "-O0" } else { f })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn dir() -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "cc-cache-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&d).expect("dir");
        d
    }

    /// A fake compiler: says its version from `version`, adds a line to `calls` per compile, writes its
    /// arguments to the `-o` file, warns when an argument is `--warn` and fails on `--fail`.
    struct Fake {
        d: PathBuf,
        words: Vec<String>,
    }

    impl Fake {
        fn new() -> Fake {
            let d = dir();
            let exe = d.join("fakecc");
            let script = format!(
                "#!/bin/sh\nd='{}'\nif [ \"$1\" = --version ]; then cat \"$d/version\"; exit 0; fi\n\
                 echo x >> \"$d/calls\"\nall=\"$*\"\n\
                 case \"$all\" in *--fail*) echo broken >&2; exit 1;; *--warn*) echo warning >&2;; esac\n\
                 while [ $# -gt 0 ]; do if [ \"$1\" = -o ]; then printf '%s' \"$all\" > \"$2\"; fi; shift; done\n",
                d.display()
            );
            std::fs::write(d.join("version"), "fake 1\n").expect("write");
            std::fs::write(&exe, script).expect("write");
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).expect("chmod");
            Fake {
                words: vec![exe.display().to_string()],
                d,
            }
        }
        fn calls(&self) -> usize {
            std::fs::read_to_string(self.d.join("calls")).map_or(0, |t| t.lines().count())
        }
        /// A source folder of its own: `main.c` and, beside it in the `-I` folder, `unit.c`.
        fn sources(&self, unit: &str) -> (PathBuf, Vec<OsString>) {
            let s = dir();
            std::fs::write(s.join("main.c"), "#include \"unit.c\"\n").expect("write");
            std::fs::write(s.join("unit.c"), unit).expect("write");
            let args = vec![
                "-I".into(),
                s.clone().into_os_string(),
                s.join("main.c").into_os_string(),
            ];
            (s, args)
        }
        fn build(&self, args: &[OsString], cache: &Path) -> (PathBuf, Output) {
            let out = dir().join("bin");
            let o = compile(&self.words, args, &["-lm"], None, &out, cache).expect("runs");
            (out, o)
        }
    }

    #[test]
    fn the_same_bytes_in_another_folder_run_no_compiler_and_give_the_same_binary() {
        let (f, cache) = (Fake::new(), dir());
        let (a, _) = f.build(&f.sources("int x;\n").1, &cache);
        let (b, o) = f.build(&f.sources("int x;\n").1, &cache);
        assert_eq!(f.calls(), 1);
        assert!(o.status.success() && o.stderr.is_empty());
        let file = |p: &Path| std::fs::metadata(p).expect("placed").ino();
        assert_ne!(file(&a), file(&b), "each ask has a file of its own");
        assert_eq!(std::fs::read(a).expect("a"), std::fs::read(b).expect("b"));
    }

    #[test]
    fn an_included_file_a_flag_and_the_compilers_version_are_each_part_of_the_key() {
        let (f, cache) = (Fake::new(), dir());
        let (_, args) = f.sources("int x;\n");
        f.build(&args, &cache);
        f.build(&f.sources("int y;\n").1, &cache);
        assert_eq!(f.calls(), 2, "an included file");
        let mut flagged = vec![OsString::from("-DX=1")];
        flagged.extend(args.clone());
        f.build(&flagged, &cache);
        assert_eq!(f.calls(), 3, "a flag");
        let key = |v: &str, words: &[String]| key_of(v, words, &args, &[], None).expect("a key");
        assert_ne!(key("fake 1", &f.words), key("fake 2", &f.words), "a new version");
        assert_ne!(
            key("fake 1", &f.words),
            key("fake 1", &Fake::new().words),
            "another compiler"
        );
    }

    #[test]
    fn a_file_in_a_folder_below_is_part_of_the_key() {
        let (f, cache) = (Fake::new(), dir());
        for vendored in ["int v;\n", "int v;\n", "int w;\n"] {
            let (s, args) = f.sources("#include \"vendor/lib.c\"\n");
            std::fs::create_dir_all(s.join("vendor")).expect("mkdir");
            std::fs::write(s.join("vendor/lib.c"), vendored).expect("write");
            f.build(&args, &cache);
        }
        assert_eq!(f.calls(), 2);
    }

    #[test]
    fn relative_arguments_are_read_under_the_working_folder() {
        let (f, cache) = (Fake::new(), dir());
        let args: Vec<OsString> = vec!["main.c".into()];
        for unit in ["int x;\n", "int x;\n", "int y;\n"] {
            let (s, _) = f.sources(unit);
            let out = dir().join("bin");
            compile(&f.words, &args, &[], Some(&s), &out, &cache).expect("runs");
        }
        assert_eq!(f.calls(), 2);
    }

    #[test]
    fn a_warning_or_a_failure_is_answered_every_time_and_never_cached() {
        let (f, cache) = (Fake::new(), dir());
        for (flag, said) in [("--warn", "warning"), ("--fail", "broken")] {
            let (_, mut args) = f.sources("int x;\n");
            args.insert(0, flag.into());
            let before = f.calls();
            for _ in 0..2 {
                let (_, o) = f.build(&args, &cache);
                assert!(String::from_utf8_lossy(&o.stderr).contains(said));
            }
            assert_eq!(f.calls(), before + 2, "{flag}");
        }
    }

    #[test]
    fn a_debug_info_build_is_not_cached_for_its_symbols_sit_beside_the_binary() {
        let (f, cache) = (Fake::new(), dir());
        let (_, mut args) = f.sources("int x;\n");
        args.insert(0, "-g".into());
        f.build(&args, &cache);
        f.build(&args, &cache);
        assert_eq!(f.calls(), 2);
        // an object holds its own symbols, so it is kept
        args.insert(0, "-c".into());
        f.build(&args, &cache);
        f.build(&args, &cache);
        assert_eq!(f.calls(), 3);
    }

    #[test]
    fn old_scratch_folders_go_and_fresh_ones_and_the_cache_stay() {
        let root = dir();
        let make = |name: &str, age: u64| {
            let d = root.join(name);
            std::fs::create_dir_all(d.join("deep")).expect("dir");
            std::fs::write(d.join("deep/f"), "x").expect("write");
            let t = SystemTime::now() - Duration::from_secs(age);
            std::fs::File::open(&d).expect("open").set_modified(t).expect("mtime");
        };
        make("bench-export-hash-12-3", 7200);
        make("wb-run-9", 7200);
        make("bench-export-hash-12-4", 10);
        make("cc-cache", 7200);
        make("a-fixture", 7200);
        prune_scratch(&root, Duration::from_secs(3600), Duration::from_secs(60));
        let left = |n: &str| root.join(n).exists();
        assert!(
            !left("bench-export-hash-12-3") && !left("wb-run-9"),
            "old, and named with a pid"
        );
        assert!(left("bench-export-hash-12-4"), "fresh");
        assert!(left("cc-cache") && left("a-fixture"), "not scratch folders");
    }

    #[test]
    fn a_sanitized_build_compiles_unoptimized_and_no_other_flag_changes() {
        let san = ["-O1", "-g", "-fsanitize=address,undefined", "-DBOUNDS"];
        assert_eq!(
            gate_flags(&san, false),
            ["-O0", "-fsanitize=address,undefined", "-DBOUNDS"]
        );
        assert_eq!(gate_flags(&san, true), san, "the release run compiles as written");
        assert_eq!(gate_flags(&["-O2", "-g", "-DBOUNDS"], false), ["-O2", "-g", "-DBOUNDS"]);
    }
}
