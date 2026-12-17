//! `wb export c`: the folder it writes builds with the line it prints (under clang, no warnings, no `-I`), runs
//! through a `main.c` of the test's own, and each refusal names its cause. The folders' contents beyond what the verb
//! decides (the header, the run, the platform) are bench-export's own tests.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::cc_cache;

fn wb(dir: Option<&Path>, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_wb"));
    c.args(args)
        .env("WB_C_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-c"));
    if let Some(d) = dir {
        c.current_dir(d);
    }
    c.output().expect("run wb")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn all(o: &Output) -> String {
    format!("{}{}", out(o), err(o))
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn example(path: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(path)
        .to_string_lossy()
        .into_owned()
}

/// A file of the test fixtures (`crates/fixtures`), which the gallery's stand-ins used to live under `examples/`.
fn fixture(path: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/fixtures")
        .join(path)
        .to_string_lossy()
        .into_owned()
}

/// A fresh folder of this test's own.
fn scratch(tag: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-export-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn has_clang() -> bool {
    Command::new("clang")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Exports `args` into a new folder named for `tag`; its path and the verb's answer.
fn export(tag: &str, args: &[&str]) -> (PathBuf, Output) {
    let dir = scratch(tag);
    let target = dir.join("folder");
    let mut a = vec!["export", "c"];
    a.extend(args);
    a.extend(["--out", target.to_str().expect("utf-8")]);
    let o = wb(None, &a);
    (target, o)
}

fn files(dir: &Path) -> Vec<String> {
    let mut v = Vec::new();
    fn walk(base: &Path, dir: &Path, v: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).expect("read_dir").flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, v);
            } else {
                v.push(p.strip_prefix(base).expect("under").to_string_lossy().into_owned());
            }
        }
    }
    walk(dir, dir, &mut v);
    v.sort();
    v
}

/// The `cc` line the verb printed: the line that begins with `cc `.
fn printed_cc(o: &Output) -> String {
    out(o)
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("cc "))
        .unwrap_or_else(|| panic!("no cc line in:\n{}", out(o)))
        .to_string()
}

/// The printed line, run word for word from inside the folder with `clang` for `cc`: no `-I`, no `-W` flag of ours. A
/// warning is a failure. Answers the binary's path.
fn build_printed(dir: &Path, line: &str) -> PathBuf {
    build_printed_in(dir, line, &cc_cache::dir())
}

/// As [`build_printed`], with the compile kept in `cache` (`crate::cc_cache`, as bench-c's and bench-export's tests
/// keep theirs): the key holds the sources' bytes and the compile-affecting environment, so the same bytes run no
/// compiler and a changed source does. The printed `-o <name>` is the build's output, not an argument: the cache
/// places `-o` itself.
fn build_printed_in(dir: &Path, line: &str, cache: &Path) -> PathBuf {
    let words: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(words[0], "cc");
    assert!(!words.iter().any(|w| w.starts_with("-I")), "no -I: {line}");
    for flag in ["-std=c11", "-O1", "-ffp-contract=off", "-lm"] {
        assert!(words.contains(&flag), "{flag} in {line}");
    }
    let at = words.iter().position(|w| *w == "-o").expect("-o");
    let name = words[at + 1];
    let args: Vec<OsString> = words
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 0 && *i != at && *i != at + 1)
        .map(|(_, w)| OsString::from(w))
        .collect();
    let o = cc_cache::compile(&["clang".to_string()], &args, &[], Some(dir), Path::new(name), cache)
        .expect("the cache runs clang");
    assert!(
        o.status.success() && o.stderr.is_empty(),
        "the printed line `{line}` did not build clean:\n{}",
        err(&o)
    );
    dir.join(name)
}

/// A `main.c` that opens a run on the CLI platform's host, steps it a few times, closes it and prints each status; with
/// `record`, the run's record too (it carries the state hash of the first step, the last and any a second apart).
fn main_c(prefix: &str, header: &str, steps: usize, record: bool) -> String {
    let upper = prefix.to_ascii_uppercase();
    let wall = header
        .lines()
        .find(|l| l.contains(&format!("{prefix}_step(")))
        .is_some_and(|l| l.contains("wb_WallTime"));
    let has_step = header.contains(&format!("{prefix}_step("));
    let step = match (has_step, wall) {
        (false, _) => String::new(),
        (true, false) => format!("for (i = 0; i < {steps}; i++) printf(\"step %d\\n\", {prefix}_step(run));"),
        (true, true) => format!(
            "{{ wb_WallTime now; wb_cli_date(\"2026-12-12\", &now); for (i = 0; i < {steps}; i++) printf(\"step %d\\n\", {prefix}_step(run, now)); }}"
        ),
    };
    let opts = if record {
        "wb_options o = { 7, sink, NULL, NULL, NULL }; options = &o;"
    } else {
        ""
    };
    format!(
        r#"#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "{prefix}.h"
#include "wb_cli.h"

static int sink(void *ctx, const char *text, size_t len) {{ (void)ctx; fwrite(text, 1, len, stdout); return 0; }}

int main(void) {{
  size_t size = {upper}_MEMORY_MIN + (size_t)2 * 1024 * 1024;
  void *buffer = malloc(size);
  wb_cli *cli = wb_cli_new(NULL, NULL);
  const wb_options *options = NULL;
  {prefix}_run *run = NULL;
  int i;
  {opts}
  (void)i;
  printf("open %d\n", {prefix}_open(buffer, size, wb_cli_host(cli), options, &run));
  {step}
  printf("close %d\n", {prefix}_close(run));
  wb_cli_free(cli);
  free(buffer);
  return 0;
}}
"#
    )
}

/// Every `"hash":"<64 hex>"` of a record in `text`.
fn hashes(text: &str) -> Vec<String> {
    text.split("\"hash\":\"")
        .skip(1)
        .map(|s| s[..64].to_string())
        .inspect(|h| assert!(h.chars().all(|c| c.is_ascii_hexdigit()), "{h}"))
        .collect()
}

/// Exports `args`, builds the printed line over a `main.c`, runs it; the program's stdout.
fn export_build_run(tag: &str, args: &[&str], prefix: &str, steps: usize, record: bool) -> (PathBuf, String) {
    let (dir, o) = export(tag, args);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let header = std::fs::read_to_string(dir.join(format!("{prefix}.h"))).expect("header");
    std::fs::write(dir.join("main.c"), main_c(prefix, &header, steps, record)).expect("main.c");
    let bin = build_printed(&dir, &printed_cc(&o));
    let run = Command::new(&bin)
        .current_dir(&dir)
        .output()
        .expect("the exported program");
    assert_eq!(code(&run), 0, "{}", all(&run));
    (dir, out(&run))
}

// ---- m5f: the folder builds ----

#[test]
fn csv_explorer_exports_a_folder_that_builds_with_the_printed_line_and_runs() {
    if !has_clang() {
        eprintln!("skipping: no clang");
        return;
    }
    let (dir, said) = export_build_run("csv", &[&example("csv-explorer/program.bench")], "csv", 3, true);
    assert_eq!(
        files(&dir.parent().expect("parent").join("folder"))
            .iter()
            .filter(|f| !f.contains("main.c") && !f.starts_with("csv") && !f.starts_with('.'))
            .map(String::as_str)
            .collect::<Vec<_>>(),
        [
            "README",
            "hash.c",
            "hash.h",
            "json.c",
            "json.h",
            "platform_cli.c",
            "platform_cli.h",
            "wb.h",
            "wb_cli.h"
        ],
        "exactly what the README lists: no math, no pictures"
    );
    assert!(said.contains("open 0") && said.contains("close 0"), "{said}");
    let h = hashes(&said);
    assert!(!h.is_empty(), "the record has the state's hash: {said}");
    // the same program run twice answers the same hashes (the run is deterministic)
    let again = Command::new(dir.join("csv")).current_dir(&dir).output().expect("again");
    assert_eq!(hashes(&out(&again)), h);
}

#[test]
fn the_readme_lists_the_files_and_the_one_cc_line() {
    let (dir, o) = export("readme", &[&example("csv-explorer/program.bench")]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let readme = std::fs::read_to_string(dir.join("README")).expect("README");
    assert!(
        readme.contains(&printed_cc(&o)),
        "the README has the printed line:\n{readme}"
    );
    assert!(
        readme.contains("-ffp-contract=off") && readme.contains("CSV_MEMORY_MIN"),
        "{readme}"
    );
    for f in files(&dir).iter().filter(|f| *f != "README") {
        assert!(readme.contains(f.as_str()), "the README lists {f}:\n{readme}");
    }
    assert_eq!(
        printed_cc(&o).matches("cc ").count(),
        1,
        "one line, one compiler command"
    );
}

#[test]
fn the_habit_tracker_and_the_epidemic_build_and_run() {
    if !has_clang() {
        eprintln!("skipping: no clang");
        return;
    }
    // a step with a wall clock and kept values, and a Program with no `step` hook
    let (_, said) = export_build_run("habits", &[&example("habit-tracker/habits.bench")], "habits", 4, true);
    assert!(
        said.contains("open 0") && said.contains("step 0") && !said.contains("step 2"),
        "{said}"
    );
    assert!(!hashes(&said).is_empty(), "{said}");
    let (_, said) = export_build_run("epidemic", &[&example("epidemic/epidemic.bench")], "town", 1, true);
    assert!(said.contains("open 0") && said.contains("close 0"), "{said}");
    // its `to:` Controls give it `town_step`, which answers WB_IDLE and runs no instant with nothing adjusted
    assert!(said.contains("step 1") && !said.contains("step 0"), "{said}");
    assert!(said.contains("\"init\":\""), "init's hash is in the record: {said}");
}

#[test]
fn the_photo_filter_folder_has_the_picture_files_and_builds() {
    if !has_clang() {
        eprintln!("skipping: no clang");
        return;
    }
    let (dir, said) = export_build_run("photo", &[&example("photo-filter/photo.bench")], "photo", 2, false);
    let held = files(&dir);
    for f in [
        "platform_pictures.c",
        "platform_pictures.h",
        "platform_pictures_wuffs.c",
        "platform_pictures_stb.c",
        "vendor/wuffs-v0.4.c",
        "vendor/stb_image_write.h",
        "vendor/LICENSE-APACHE",
        "vendor/LICENSE-MIT",
    ] {
        assert!(held.iter().any(|h| h == f), "{f} in {held:?}");
    }
    assert!(said.contains("open 0") && said.contains("close 0"), "{said}");
    // a Program with no picture request ships none of them
    let (csv, o) = export("csv-nopics", &[&example("csv-explorer/program.bench")]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(
        !files(&csv)
            .iter()
            .any(|f| f.contains("pictures") || f.starts_with("vendor")),
        "{:?}",
        files(&csv)
    );
}

#[test]
fn lens_bench_exports_as_a_workbench_that_builds_and_runs() {
    if !has_clang() {
        eprintln!("skipping: no clang");
        return;
    }
    let (dir, said) = export_build_run(
        "lens",
        &[&example("lens-bench/lens-bench.bench"), "--workbench", "lensBench"],
        "lensBench",
        3,
        false,
    );
    let held = files(&dir);
    for f in [
        "lensBench.h",
        "lensBench.c",
        "design.h",
        "design.c",
        "stage.h",
        "stage.c",
        "bench_math.c",
        "bench_math.h",
    ] {
        assert!(held.iter().any(|h| h == f), "{f} in {held:?}");
    }
    assert!(said.contains("open 0") && said.contains("close 0"), "{said}");
}

#[test]
fn build_compiles_every_source_to_an_object_with_the_discovered_compiler() {
    let (dir, o) = export("build", &[&example("csv-explorer/program.bench"), "--build"]);
    if code(&o) == 5 {
        assert!(err(&o).contains("compiler"), "no compiler says so: {}", all(&o));
        return;
    }
    assert_eq!(code(&o), 0, "{}", all(&o));
    assert!(out(&o).contains("built 4 objects"), "{}", out(&o));
    assert!(err(&o).is_empty(), "a clean build says nothing on stderr: {}", err(&o));
    for source in ["csv.c", "hash.c", "json.c", "platform_cli.c"] {
        assert!(dir.join("obj").join(format!("{source}.o")).is_file(), "{source}.o");
    }
}

#[test]
fn a_stripped_build_says_so_in_the_readme_and_the_default_does_not() {
    let (dir, o) = export("strip", &[&example("csv-explorer/program.bench"), "--budgets", "strip"]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let readme = std::fs::read_to_string(dir.join("README")).expect("README");
    assert!(readme.contains("--budgets strip"), "{readme}");
    let kept_text = std::fs::read_to_string(dir.join("csv.c")).expect("csv.c");
    let (dir2, o2) = export("keep", &[&example("csv-explorer/program.bench"), "--budgets", "keep"]);
    assert_eq!(code(&o2), 0, "{}", all(&o2));
    assert_ne!(
        std::fs::read_to_string(dir2.join("csv.c")).expect("csv.c"),
        kept_text,
        "strip changes the unit"
    );
    assert!(
        !std::fs::read_to_string(dir2.join("README"))
            .expect("README")
            .contains("--budgets strip")
    );
}

/// The cached build (leaf g69ajT): the same bytes run no compiler, and a changed source misses the cache and builds
/// anew. The cache is one of the test's own, so no parallel test's entries are counted.
#[test]
fn the_cached_build_runs_the_compiler_only_when_a_source_changes() {
    if !has_clang() {
        eprintln!("skipping: no clang");
        return;
    }
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("wb-export-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cache);
    let (dir, o) = export("cachetest", &[&example("csv-explorer/program.bench")]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let header = std::fs::read_to_string(dir.join("csv.h")).expect("header");
    std::fs::write(dir.join("main.c"), main_c("csv", &header, 3, true)).expect("main.c");
    let line = printed_cc(&o);
    // the entries of a cache: every kept build but the half-written ones of a compile in flight
    let entries = || {
        std::fs::read_dir(&cache)
            .expect("cache dir")
            .flatten()
            .filter(|e| !e.file_name().to_str().is_some_and(|n| n.starts_with("new-")))
            .count()
    };
    let first = build_printed_in(&dir, &line, &cache);
    assert_eq!(entries(), 1, "a fresh build is kept");
    let first_bytes = std::fs::read(&first).expect("read first");
    let again = build_printed_in(&dir, &line, &cache);
    assert_eq!(entries(), 1, "the same bytes run no compiler");
    assert_eq!(
        std::fs::read(&again).expect("read again"),
        first_bytes,
        "the same binary"
    );
    // a changed source is a new key: the cache misses, and the new build is kept beside the old
    let main = std::fs::read_to_string(dir.join("main.c")).expect("read main.c");
    std::fs::write(dir.join("main.c"), main.replace("step %d", "step %d!")).expect("write main.c");
    let changed = build_printed_in(&dir, &line, &cache);
    assert_eq!(entries(), 2, "a changed source misses the cache");
    // the builds land at the printed name, so the first one's bytes are held above, not re-read
    assert!(
        std::fs::read(&changed).expect("read changed") != first_bytes,
        "the changed source builds a binary of its own"
    );
}

// ---- Lh6: each refusal names its cause ----

/// A source file in a folder of its own: its path.
fn source(tag: &str, text: &str) -> PathBuf {
    let dir = scratch(tag);
    let path = dir.join("program.bench");
    std::fs::write(&path, text).expect("write");
    path
}

#[test]
fn a_file_with_a_finding_exits_1_with_the_findings_and_writes_nothing() {
    let file = source("finding", "pub let x: int = \"text\"\n");
    let target = file.parent().expect("dir").join("folder");
    let o = wb(
        None,
        &[
            "export",
            "c",
            file.to_str().expect("utf-8"),
            "--out",
            target.to_str().expect("utf-8"),
        ],
    );
    assert_eq!(code(&o), 1, "{}", all(&o));
    let said = all(&o);
    assert!(
        said.contains("program.bench:1:1") && said.contains("E005") && said.contains("bench 1"),
        "the finding is printed with its place and code: {said}"
    );
    assert!(!target.exists(), "no folder for a file that does not check");
}

#[test]
fn a_port_with_no_c_form_is_refused_naming_the_port() {
    let file = source(
        "refused-type",
        r#"bench 1
record Bag { xs: [int] }
record State { n: int = 0 }
pub builder B { x: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, t: Time, fill: [Bag max 1]) { st.n += 1 }
}
pub let b = B()
"#,
    );
    let target = file.parent().expect("dir").join("folder");
    let o = wb(
        None,
        &[
            "export",
            "c",
            file.to_str().expect("utf-8"),
            "--out",
            target.to_str().expect("utf-8"),
        ],
    );
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(
        err(&o).contains("`b` cannot be exported") && err(&o).contains("port `fill`"),
        "{}",
        err(&o)
    );
    assert!(!target.exists());
}

#[test]
fn an_audio_clock_is_refused_naming_the_port() {
    let (dir, o) = export("audio", &[&example("fm-synth/fm-synth.bench"), "--program", "sine"]);
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(err(&o).contains("`sine`") && err(&o).contains("audio"), "{}", err(&o));
    assert!(!dir.exists());
}

#[test]
fn a_composition_with_a_tick_part_is_refused_naming_the_part() {
    let (dir, o) = export(
        "tick",
        &[&fixture("workbench-page/survey/survey.bench"), "--workbench", "survey"],
    );
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(
        err(&o).contains("part `ground`") && err(&o).contains(".tick") && err(&o).contains("`survey`"),
        "{}",
        err(&o)
    );
    assert!(!dir.exists());
}

#[test]
fn a_name_that_is_one_of_the_folders_files_is_refused() {
    let file = source(
        "reserved",
        r#"bench 1
record State { n: int = 0 }
pub builder B { x: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, t: Time) { st.n += 1 }
}
pub let hash = B()
"#,
    );
    let o = wb(
        None,
        &[
            "export",
            "c",
            file.to_str().expect("utf-8"),
            "--out",
            file.parent().expect("dir").join("f").to_str().expect("utf-8"),
        ],
    );
    assert_eq!(code(&o), 1, "{}", all(&o));
    assert!(
        err(&o).contains("`hash`") && err(&o).contains("own files"),
        "{}",
        err(&o)
    );
}

#[test]
fn an_import_with_no_c_names_the_module_and_the_function() {
    // no source reaches bench-c's `Import` refusal (every import the lowering makes has a C library), so the words are
    // held where they are made: the verb prints `bench-c refuses it: {error}` from this Display
    let e = bench_c::EmitError::Import {
        module: "bench_math".into(),
        name: "erf".into(),
    };
    let said = format!("bench-c refuses it: {e}");
    assert!(said.contains("import bench_math.erf has no C library"), "{said}");
}

// ---- the arguments ----

#[test]
fn several_targets_need_a_name_and_a_wrong_name_lists_the_right_ones() {
    let file = example("lens-bench/lens-bench.bench");
    let o = wb(None, &["export", "c", &file]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(
        err(&o).contains("`design`") && err(&o).contains("--workbench"),
        "{}",
        err(&o)
    );
    let o = wb(None, &["export", "c", &file, "--program", "nope"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(
        err(&o).contains("`nope` is no Program") && err(&o).contains("`stage`"),
        "{}",
        err(&o)
    );
    let o = wb(None, &["export", "c", &file, "--workbench", "stage"]);
    assert_eq!(code(&o), 2, "{}", all(&o));
    assert!(
        err(&o).contains("`stage` is no workbench") && err(&o).contains("`lensBench`"),
        "{}",
        err(&o)
    );
}

#[test]
fn bad_arguments_are_usage_errors_and_an_unreadable_file_is_exit_4() {
    let csv = example("csv-explorer/program.bench");
    for (args, said) in [
        (vec!["export", "c"], "needs a file"),
        (vec!["export", "go", csv.as_str()], "only `c` exists"),
        (
            vec!["export", "c", csv.as_str(), "--budgets", "some"],
            "`keep` or `strip`",
        ),
        (
            vec!["export", "c", csv.as_str(), "--platform", "esp32"],
            "`cli`, `esp32-c3` and `macos` exist",
        ),
        (vec!["export", "c", csv.as_str(), "--wat"], "not a flag"),
        (vec!["export", "c", csv.as_str(), "--out"], "needs a folder"),
        (
            vec!["export", "c", csv.as_str(), "--program", "csv", "--workbench", "w"],
            "one target each",
        ),
    ] {
        let o = wb(None, &args);
        assert_eq!(code(&o), 2, "{args:?}: {}", all(&o));
        assert!(err(&o).contains(said), "{args:?}: {}", err(&o));
    }
    let o = wb(None, &["export", "c", "/nonexistent/program.bench"]);
    assert_eq!(code(&o), 4, "{}", all(&o));
    assert!(err(&o).contains("cannot read"), "{}", err(&o));
}

// ---- kfI: the help ----

#[test]
fn export_help_is_the_page_and_help_export_is_the_same_page() {
    let page = wb(None, &["export", "--help"]);
    assert_eq!(code(&page), 0, "{}", all(&page));
    let text = out(&page);
    for word in [
        "--program",
        "--workbench",
        "--out",
        "--budgets",
        "--platform",
        "--build",
        "-ffp-contract=off",
        "Exit codes",
    ] {
        assert!(text.contains(word), "{word} in the help: {text}");
    }
    assert_eq!(out(&wb(None, &["export", "c", "--help"])), text);
    assert_eq!(out(&wb(None, &["help", "export"])), text);
    assert!(out(&wb(None, &[])).contains("wb export"), "the primer lists it");
}

/// Exports `file`, builds the printed line over a `main.c` whose middle is `body`, runs it: its output and the
/// record it wrote, with the folder. The buffer is what the header says adjusting takes.
fn export_adjusted(tag: &str, file: &str, program: &str, body: &str) -> (PathBuf, String) {
    let (dir, o) = export(tag, &[file, "--program", program]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let upper = program.to_ascii_uppercase();
    let main = format!(
        r#"#include <stdio.h>
#include <stdlib.h>
#include "{program}.h"
#include "wb_cli.h"
#ifndef {upper}_MEMORY_ADJUST
#define {upper}_MEMORY_ADJUST 0u
#endif

static int sink(void *ctx, const char *text, size_t len) {{ return fwrite(text, 1, len, (FILE *)ctx) == len ? 0 : 1; }}

int main(void) {{
  size_t size = (size_t){upper}_MEMORY_MIN + {upper}_MEMORY_ADJUST + 4 * 1024 * 1024;
  void *buffer = malloc(size);
  wb_cli *cli = wb_cli_new(NULL, NULL);
  FILE *rec = fopen("record.json", "wb");
  wb_options o = {{ 0, sink, NULL, NULL, NULL }};
  {program}_run *run = NULL;
  int i;
  (void)i;
  o.record_ctx = rec;
  printf("open %d\n", {program}_open(buffer, size, wb_cli_host(cli), &o, &run));
{body}
  printf("close %d\n", {program}_close(run));
  fclose(rec);
  wb_cli_free(cli);
  free(buffer);
  return 0;
}}
"#
    );
    std::fs::write(dir.join("main.c"), main).expect("main.c");
    let bin = build_printed(&dir, &printed_cc(&o));
    let run = Command::new(&bin)
        .current_dir(&dir)
        .output()
        .expect("the exported program");
    assert_eq!(code(&run), 0, "{}", all(&run));
    (dir, out(&run))
}

fn replays_on(dir: &Path, file: &str, engine: &str) {
    let record = dir.join("record.json").to_string_lossy().into_owned();
    let r = wb(None, &["bench", "play", file, "--replay", &record, "--engine", engine]);
    assert_eq!(code(&r), 0, "{engine}: {}", all(&r));
    assert!(out(&r).contains("same state hashes"), "{engine}: {}", all(&r));
}

const LOAN_ADJUSTS: &str = r#"
  printf("adjust %d\n", first_adjust_principal(run, 410000.0));
  printf("step %d\n", first_step(run));
  printf("step %d\n", first_step(run));
  printf("adjust %d\n", first_adjust_years(run, 40));
  printf("adjust %d\n", first_adjust_payment(run, true, 2500.0));
  printf("step %d\n", first_step(run));
"#;

#[test]
fn the_loan_explorers_folder_takes_an_adjust_through_first_step_once() {
    let file = example("loan-explorer/loan-explorer.bench");
    let (dir, said) = export_adjusted("adjust-loan", &file, "first", LOAN_ADJUSTS);
    let steps: Vec<&str> = said.lines().filter(|l| l.starts_with("step")).collect();
    assert_eq!(steps, ["step 0", "step 1", "step 0"], "{said}");
    replays_on(&dir, &file, "tree");
}

#[test]
#[ignore = "prerelease"]
fn adjusted_runs_replay_on_tree_wasm_and_c() {
    let loan = example("loan-explorer/loan-explorer.bench");
    // the dish keeps its state across an adjust on a frame clock, CHIP-8 on a tick clock
    let dish = example("reaction-diffusion/reaction.bench");
    let chip8 = example("chip8/chip8.bench");
    let dish_body = r#"
  for (i = 0; i < 90; i++) {
    if (i == 3) { printf("adjust %d\n", dish_adjust_feed(run, 0.03)); printf("adjust %d\n", dish_adjust_speed(run, 4)); }
    if (i == 40) printf("adjust %d\n", dish_adjust_kill(run, 0.06));
    { wb_status s = dish_step(run); if (s != WB_OK) { printf("step %d at %d trap %s %s\n", s, i, dish_trap(run).name, dish_trap(run).file); return 1; } }
  }
"#;
    let chip8_body = r#"
  for (i = 0; i < 90; i++) {
    if (i == 3) printf("adjust %d\n", machine_adjust_speed(run, 1200));
    if (i == 40) { printf("adjust %d\n", machine_adjust_speed(run, 60)); printf("adjust %d\n", machine_adjust_style(run, machine_Style_original)); }
    { wb_status s = machine_step(run); if (s != WB_OK) { printf("step %d at %d trap %s\n", s, i, machine_trap(run).name); return 1; } }
  }
"#;
    for (tag, file, program, body) in [
        ("all-loan", &loan, "first", LOAN_ADJUSTS),
        ("all-dish", &dish, "dish", dish_body),
        ("all-chip8", &chip8, "machine", chip8_body),
    ] {
        let (dir, said) = export_adjusted(tag, file, program, body);
        assert!(
            said.lines()
                .filter(|l| l.starts_with("adjust"))
                .all(|l| l == "adjust 0"),
            "{said}"
        );
        let record = std::fs::read_to_string(dir.join("record.json")).expect("record");
        assert!(record.contains("\"kind\":\"target\""), "{program}");
        for engine in ["tree", "wasm", "c"] {
            replays_on(&dir, file, engine);
        }
    }
}

#[test]
fn a_target_the_clock_reads_is_printed_and_listed_as_not_live() {
    let src = scratch("not-live-src");
    let file = src.join("beat.bench");
    std::fs::write(
        &file,
        "bench 1
use view { Node, View, el, text }
record State { n: int = 0 }
pub builder Beat { rate: f64 in 1.0...10.0 = 2.0 }
pub language Beat {
  fn clock(p: Beat) -> Clock { return .tick(seconds: 1 / p.rate) }
  fn init(p: Beat) -> State { return State() }
  fn step(st: inout State, p: Beat) { st.n += 1 }
}
pub ui Beat {
  fn face(st: State, p: Beat, v: View) -> Node { return el(.div, .(), [text(\"\")]) }
  control rate = .number(to: (p) => p.rate)
}
pub let beat = Beat()
",
    )
    .expect("source");
    let (dir, o) = export("not-live", &[&file.to_string_lossy()]);
    assert_eq!(code(&o), 0, "{}", all(&o));
    let line = "`rate` is not live in the app: the clock reads it";
    assert!(out(&o).contains(line), "{}", out(&o));
    let readme = std::fs::read_to_string(dir.join("README")).expect("README");
    assert!(readme.contains("Not adjustable") && readme.contains(line), "{readme}");
}
