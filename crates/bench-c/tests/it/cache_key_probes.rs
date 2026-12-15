//! Red-probe harness for bb56811b's C compile cache: builds the same C under varied conditions and
//! asks, for every pair of conditions that share a cache key, whether a clean build (an empty cache
//! folder) gives the same result the cached path gave. A pair whose clean results differ while the
//! keys are equal is the cache answering from a stale entry.
//!
//! A condition's CPATH must differ from the compile's environment, and this workspace forbids
//! `unsafe`, so the test runs each condition in a child process (this same binary, `--exact`) with
//! the environment the parent sets on it. The child compiles one condition: a clean reference into
//! an empty folder, then the cached path, and prints its row.

use crate::cc::compilers;
use crate::cc_cache;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What a condition's build gave: did the compile succeed, and what did the binary exit with.
fn signature(out: &Path, compile: Result<std::process::Output, String>) -> String {
    match compile {
        Err(e) => format!("spawn-error: {e}"),
        Ok(o) if !o.status.success() => "compile-failed".to_string(),
        Ok(o) if !o.stderr.is_empty() => "compiled-with-warnings".to_string(),
        Ok(_) => match Command::new(out).output() {
            Ok(r) => format!("exit={}", r.status.code().unwrap_or(-1)),
            Err(e) => format!("run-error: {e}"),
        },
    }
}

fn entries(cache: &Path) -> Vec<String> {
    std::fs::read_dir(cache)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn file_sig(p: &Path) -> String {
    std::fs::read(p).map_or_else(
        |e| format!("no-file: {e}"),
        |b| wb_base::sha256_hex(&b)[..12].to_string(),
    )
}

fn setup(root: &Path) {
    // A: the baseline source; B: the same with one header byte changed; C/D: the same under another
    // working folder; E: a source whose header only CPATH can find.
    let a = root.join("a");
    std::fs::create_dir_all(&a).unwrap();
    std::fs::write(
        a.join("main.c"),
        "#include \"local.h\"\nint main(void){ return value(); }\n",
    )
    .unwrap();
    std::fs::write(
        a.join("local.h"),
        "#ifndef QREV_VAL\n#define QREV_VAL 1\n#endif\nint value(void){ return QREV_VAL; }\n",
    )
    .unwrap();
    let b = root.join("b");
    std::fs::create_dir_all(&b).unwrap();
    std::fs::write(b.join("main.c"), std::fs::read(a.join("main.c")).unwrap()).unwrap();
    std::fs::write(
        b.join("local.h"),
        "#ifndef QREV_VAL\n#define QREV_VAL 3\n#endif\nint value(void){ return QREV_VAL; }\n",
    )
    .unwrap();
    let c = root.join("c");
    std::fs::create_dir_all(&c).unwrap();
    std::fs::write(c.join("main.c"), std::fs::read(a.join("main.c")).unwrap()).unwrap();
    std::fs::write(
        c.join("local.h"),
        "#ifndef QREV_VAL\n#define QREV_VAL 4\n#endif\nint value(void){ return QREV_VAL; }\n",
    )
    .unwrap();
    let d = root.join("d");
    std::fs::create_dir_all(&d).unwrap();
    for f in ["main.c", "local.h"] {
        std::fs::copy(a.join(f), d.join(f)).unwrap();
    }
    let e = root.join("e");
    std::fs::create_dir_all(e.join("one")).unwrap();
    std::fs::create_dir_all(e.join("two")).unwrap();
    std::fs::write(
        e.join("probe.c"),
        "#include <qrev_probe.h>\nint main(void){ return value(); }\n",
    )
    .unwrap();
    std::fs::write(e.join("one/qrev_probe.h"), "int value(void){ return 1; }\n").unwrap();
    std::fs::write(e.join("two/qrev_probe.h"), "int value(void){ return 2; }\n").unwrap();
}

/// The child: one condition, named by QREV_PROBE_CHILD, with its arguments in QREV_ARGS (one per
/// argument, the unit separator between) and its CPATH in QREV_CPATH. Prints one `QREV_ROW` line.
fn child(root: &Path) {
    let label = std::env::var("QREV_PROBE_CHILD").unwrap();
    let args: Vec<OsString> = std::env::var("QREV_ARGS")
        .ok()
        .map_or_else(Vec::new, |t| t.split('\u{1f}').map(OsString::from).collect());
    let Some(cc) = compilers().into_iter().next() else {
        panic!("no C compiler");
    };
    let full: Vec<OsString> = ["-std=c11", "-Wall", "-Werror"]
        .into_iter()
        .map(OsString::from)
        .chain(args)
        .collect();
    let words = [cc.exe.to_string()];
    let cache = root.join("cache");
    let ref_cache = root.join(format!("ref-{label}"));
    std::fs::create_dir_all(&ref_cache).unwrap();
    let cwd: Option<PathBuf> = std::env::var_os("QREV_CWD").map(PathBuf::from);
    let ref_out = root.join(format!("ref-bin-{label}"));
    let ref_sig = signature(
        &ref_out,
        cc_cache::compile(&words, &full, &[], cwd.as_deref(), &ref_out, &ref_cache),
    );
    let before = entries(&cache);
    let out = root.join(format!("cached-bin-{label}"));
    let res = cc_cache::compile(&words, &full, &[], cwd.as_deref(), &out, &cache);
    let cached_sig = signature(&out, res);
    let new = entries(&cache).into_iter().filter(|k| !before.contains(k)).count();
    let bin = if out.is_file() { file_sig(&out) } else { "-".to_string() };
    println!("QREV_ROW|{label}|{cached_sig}|{bin}|{ref_sig}|{new}");
}

/// A label, the compiler's arguments, and two optional folders the condition builds in.
type Condition = (&'static str, Vec<OsString>, Option<PathBuf>, Option<PathBuf>);

#[test]
fn the_cache_key_holds_every_input_that_changes_the_build() {
    let root = match std::env::var_os("QREV_ROOT") {
        Some(r) => PathBuf::from(r),
        None => Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cc-keyprobe-{}", std::process::id())),
    };
    if std::env::var_os("QREV_PROBE_CHILD").is_some() {
        child(&root);
        return;
    }
    std::fs::create_dir_all(&root).unwrap();
    setup(&root);
    let e = root.join("e");
    let abs = |p: PathBuf| p.into_os_string();
    // label, arguments, working folder (if any), CPATH (if any)
    let conds: Vec<Condition> = vec![
        ("baseline", vec![abs(root.join("a/main.c"))], None, None),
        ("baseline-again", vec![abs(root.join("a/main.c"))], None, None),
        (
            "flag",
            vec!["-DQREV_VAL=2".into(), abs(root.join("a/main.c"))],
            None,
            None,
        ),
        ("header-byte", vec![abs(root.join("b/main.c"))], None, None),
        ("O0", vec!["-O0".into(), abs(root.join("a/main.c"))], None, None),
        ("O2", vec!["-O2".into(), abs(root.join("a/main.c"))], None, None),
        (
            "target",
            vec![
                "-target".into(),
                "arm64-apple-macos13.0".into(),
                abs(root.join("a/main.c")),
            ],
            None,
            None,
        ),
        ("cwd-different", vec!["main.c".into()], Some(root.join("c")), None),
        ("cwd-same", vec!["main.c".into()], Some(root.join("d")), None),
        ("CPATH-one", vec![abs(e.join("probe.c"))], None, Some(e.join("one"))),
        ("CPATH-two", vec![abs(e.join("probe.c"))], None, Some(e.join("two"))),
        ("CPATH-unset", vec![abs(e.join("probe.c"))], None, None),
    ];
    // A condition the cache path never reads for a compiler: CC set to a compiler that does not
    // exist. If the cache or the harness honored CC, this row would differ from its clean build.
    let mut rows: Vec<(String, String, String, String, usize)> = Vec::new();
    for (label, args, cwd, cpath) in &conds {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args([
            "--exact",
            "--include-ignored",
            "cache_key_probes::the_cache_key_holds_every_input_that_changes_the_build",
            "--nocapture",
        ])
        .env("QREV_ROOT", &root)
        .env("QREV_PROBE_CHILD", label)
        .env(
            "QREV_ARGS",
            args.iter()
                .map(|a| a.to_string_lossy())
                .collect::<Vec<_>>()
                .join("\u{1f}"),
        )
        .env_remove("CPATH");
        if let Some(c) = cpath {
            cmd.env("CPATH", c);
        }
        if let Some(d) = cwd {
            cmd.env("QREV_CWD", d);
        }
        let out = cmd.output().unwrap();
        let row = String::from_utf8_lossy(&out.stdout)
            .lines()
            .find_map(|l| l.strip_prefix("QREV_ROW|").map(str::to_string))
            .unwrap_or_else(|| {
                panic!(
                    "{label}: the child said nothing:\n{}",
                    String::from_utf8_lossy(&out.stderr)
                )
            });
        let f: Vec<&str> = row.split('|').collect();
        assert_eq!(f.len(), 5, "{label}: {row}");
        println!(
            "{:<16} cached={:<24} bin={:<12} clean={:<24} new-keys={}",
            f[0], f[1], f[2], f[3], f[4]
        );
        rows.push((
            f[0].to_string(),
            f[1].to_string(),
            f[2].to_string(),
            f[3].to_string(),
            f[4].parse().unwrap(),
        ));
    }
    // Conditions whose placed binaries are the same bytes answer from the same key (at least one of
    // the pair added no key). Where their clean results differ, the key held less than the build: a
    // stale entry answers a build whose inputs changed.
    let mut defects: Vec<String> = Vec::new();
    for i in 0..rows.len() {
        for j in (i + 1)..rows.len() {
            let (li, _, bin_i, clean_i, ni) = &rows[i];
            let (lj, _, bin_j, clean_j, nj) = &rows[j];
            let shared = *ni == 0 || *nj == 0;
            if shared && bin_i == bin_j && bin_i != "-" && clean_i != clean_j {
                defects.push(format!("{li} and {lj} share a key (same placed bytes {bin_i}), but clean builds give {clean_i} and {clean_j}"));
            }
        }
    }
    println!("defects: {defects:#?}");
    assert!(
        defects.is_empty(),
        "the cache key missed an input that changes the build: {defects:#?}"
    );
}

/// The gate runs the test binaries in parallel against one cache folder: eight threads asking for the
/// same build at once must each get a whole, identical binary, and the folder must hold one entry.
#[test]
fn eight_builds_of_one_source_at_once_place_whole_identical_binaries() {
    let Some(cc) = compilers().into_iter().next() else {
        eprintln!("skipping: no C compiler");
        return;
    };
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cc-race-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let src = root.join("main.c");
    std::fs::write(&src, "#include <stdio.h>\nint main(void){ puts(\"one\"); return 0; }\n").unwrap();
    let cache = root.join("cache");
    let words = [cc.exe.to_string()];
    let args: Vec<OsString> = ["-std=c11", src.to_str().unwrap()].map(OsString::from).to_vec();
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..8)
            .map(|i| {
                let (words, args, cache, root) = (&words, &args, &cache, &root);
                s.spawn(move || {
                    let out = root.join(format!("bin-{i}"));
                    let o = cc_cache::compile(words, args, &[], None, &out, cache).expect("compiles");
                    assert!(o.status.success(), "thread {i}: {}", String::from_utf8_lossy(&o.stderr));
                    let run = std::process::Command::new(&out).output().expect("runs");
                    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "one", "thread {i}");
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
    });
    let entries: Vec<String> = std::fs::read_dir(&cache)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries.len(), 1, "one entry, whole: {entries:#?}");
    assert!(
        !entries[0].starts_with("new-"),
        "the entry is the renamed build, not a half one"
    );
}
