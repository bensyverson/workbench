//! `wb bench trace`: one call stepped on the IR interpreter, printed as rows. The binary run on a fixture of a branch, a
//! callee, a loop and a trap, and on a corpus function (the FM synth's envelope).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(args: &[&str]) -> Output {
    Command::new(WB).args(args).output().expect("run wb")
}
fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}
fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn path(rel: &str) -> String {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    p.to_string_lossy().into_owned()
}

fn steps() -> String {
    path("tests/fixtures/trace/steps.bench")
}

#[test]
fn the_rows_of_a_call_carry_kind_function_place_source_and_value() {
    let f = steps();
    let o = wb(&["bench", "trace", &f, "pick", "[3]"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(s.starts_with(&format!("trace {f} pick: ")), "{s}");
    assert!(s.contains("steps (cap 20000)"), "the cap is said: {s}");
    let ret = s
        .lines()
        .find(|l| l.contains("stmt") && l.contains("  return double(n)"))
        .unwrap_or_else(|| panic!("no row for the return: {s}"));
    assert!(ret.contains("stmt"), "{ret}");
    assert!(ret.contains(" pick "), "{ret}");
    assert!(ret.contains(":11:"), "line 11 of the file: {ret}");
    assert!(ret.contains("= 6"), "{ret}");
    // the callee's rows are indented one level deeper than the caller's
    let inner = s.lines().find(|l| l.contains(" double ")).expect("a row in double");
    let outer = s.lines().find(|l| l.contains(" pick ")).expect("a row in pick");
    let pad = |l: &str| l.find("stmt").or_else(|| l.find("expr")).expect("a kind");
    assert!(pad(inner) > pad(outer), "{s}");
    assert!(s.trim_end().ends_with("result 6"), "{s}");
}

#[test]
fn a_branch_not_taken_has_no_rows() {
    let f = steps();
    let taken = out(&wb(&["bench", "trace", &f, "pick", "[3]"]));
    assert!(!taken.contains("1000 + 7"), "{taken}");
    let other = out(&wb(&["bench", "trace", &f, "pick", "[-3]"]));
    assert!(other.contains("1000 + 7"), "{other}");
    assert!(!other.contains(" double "), "{other}");
    assert!(other.trim_end().ends_with("result 1007"), "{other}");
}

#[test]
fn the_cap_is_said_and_the_run_still_ends_whole() {
    let f = steps();
    let o = wb(&["bench", "trace", &f, "count", "--cap", "5"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(s.contains("steps (cap 5, cut: "), "{s}");
    assert_eq!(
        s.lines().filter(|l| l.contains("stmt") || l.contains("expr")).count(),
        5,
        "{s}"
    );
    assert!(s.trim_end().ends_with("result 124750"), "{s}");
}

#[test]
fn a_corpus_function_traces_with_its_values() {
    let o = wb(&[
        "bench",
        "trace",
        &path("../../scripts/interp-speed/fm.bench"),
        "coef",
        "[0.25, 44100.0]",
    ]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(s.lines().filter(|l| l.contains(" coef ")).count() > 2, "{s}");
    let run = out(&wb(&[
        "bench",
        "run",
        &path("../../scripts/interp-speed/fm.bench"),
        "coef",
        "[0.25, 44100.0]",
    ]));
    assert!(
        s.trim_end().ends_with(&format!("result {}", run.trim())),
        "{s} vs {run}"
    );
}

#[test]
fn the_output_is_the_same_bytes_each_time() {
    let f = steps();
    let a = out(&wb(&["bench", "trace", &f, "pick", "[3]"]));
    let b = out(&wb(&["bench", "trace", &f, "pick", "[3]"]));
    assert!(a.contains("result 6"), "{a}");
    assert_eq!(a, b);
}

#[test]
fn a_trap_ends_the_rows_and_exits_1() {
    let f = steps();
    let o = wb(&["bench", "trace", &f, "boom", "[0]"]);
    assert_eq!(code(&o), 1, "{}", err(&o));
    assert!(
        out(&o).contains("[d = 0]"),
        "the steps before the trap are shown: {}",
        out(&o)
    );
    assert!(err(&o).contains("trap "), "{}", err(&o));
}

#[test]
fn a_budget_that_runs_out_exits_3() {
    let o = wb(&["bench", "trace", &steps(), "count", "--steps", "50"]);
    assert_eq!(code(&o), 3, "{}", err(&o));
    assert!(err(&o).contains("trap "), "{}", err(&o));
}

#[test]
fn usage_errors_exit_2_and_name_the_remedy() {
    let f = steps();
    let none = wb(&["bench", "trace", &f]);
    assert_eq!(code(&none), 2);
    assert!(err(&none).contains("usage: wb bench trace"), "{}", err(&none));
    let no_fn = wb(&["bench", "trace", &f, "nope"]);
    assert_eq!(code(&no_fn), 2);
    assert!(err(&no_fn).contains("Its functions:"), "{}", err(&no_fn));
    let few = wb(&["bench", "trace", &f, "pick"]);
    assert_eq!(code(&few), 2, "{}", err(&few));
    let bad = wb(&["bench", "trace", &f, "pick", "[3"]);
    assert_eq!(code(&bad), 2);
    let cap = wb(&["bench", "trace", &f, "pick", "[3]", "--cap", "x"]);
    assert_eq!(code(&cap), 2);
    let flag = wb(&["bench", "trace", &f, "pick", "[3]", "--wat"]);
    assert_eq!(code(&flag), 2);
}

#[test]
fn a_missing_file_exits_4_and_a_file_that_does_not_check_exits_1() {
    let missing = wb(&["bench", "trace", "/nonexistent/x.bench", "f"]);
    assert_eq!(code(&missing), 4);
    assert!(err(&missing).contains("wb bench trace"), "{}", err(&missing));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-cli-trace");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let bad = dir.join("bad.bench");
    std::fs::write(&bad, "bench 1\nfn f() -> int { return \"s\" }\n").expect("write");
    let o = wb(&["bench", "trace", &bad.to_string_lossy(), "f"]);
    assert_eq!(code(&o), 1);
    assert!(err(&o).contains("does not check"), "{}", err(&o));
}

#[test]
fn a_lens_bench_ray_launch_traces_to_its_values() {
    let f = path("../../examples/lens-bench-live/lens.bench");
    let o = wb(&["bench", "trace", &f, "launch", "[0.1, 0.0, 0.0]"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    assert!(s.contains("let t = -ZL / dir.z  [t = 12.060251020805465]"), "{s}");
    assert!(s.contains("= 12.060251020805465"), "{s}");
}

#[test]
fn help_has_an_example_and_the_primer_lists_the_verb() {
    let h = wb(&["bench", "trace", "--help"]);
    assert_eq!(code(&h), 0);
    assert!(out(&h).contains("example"), "{}", out(&h));
    assert!(out(&wb(&["bench"])).contains("wb bench trace"));
}

#[test]
fn a_row_names_the_file_its_step_ran_in_not_the_entry() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-cli-trace-two-files");
    let _ = std::fs::remove_dir_all(&dir);
    let base = dir.join("packages").join("geo");
    std::fs::create_dir_all(&base).expect("mkdir");
    let geo = "bench 1\nexport fn twice(x: f64) -> f64 {\n  let d = x * 2.0\n  return d\n}\n";
    std::fs::write(base.join("geo.bench"), geo).expect("write");
    let manifest = format!(
        "{{\"name\": \"geo\", \"version\": \"1.0.0\", \"modules\": [\"geo.bench\"], \"files\": {{\"geo.bench\": \"{}\"}}}}",
        wb_package::hash_bytes(geo.as_bytes())
    );
    std::fs::write(base.join("wb-package.json"), manifest).expect("write");
    let main = dir.join("main.bench");
    std::fs::write(
        &main,
        "bench 1\nuse \"geo\"\nfn f() -> f64 {\n  return geo.twice(3.0)\n}\n",
    )
    .expect("write");
    let f = main.to_string_lossy().into_owned();
    let o = wb(&["bench", "trace", &f, "f"]);
    assert_eq!(code(&o), 0, "{}", err(&o));
    let s = out(&o);
    let inner = s
        .lines()
        .find(|l| l.contains("let d = x * 2.0"))
        .unwrap_or_else(|| panic!("no row for the package's let: {s}"));
    assert!(
        inner.contains("geo.bench:3:"),
        "the row names its own file and line: {inner}"
    );
    assert!(!inner.contains("main.bench"), "{inner}");
    let outer = s
        .lines()
        .find(|l| l.contains("return geo.twice"))
        .expect("the entry's row");
    assert!(outer.contains(&format!("{f}:4:")), "{outer}");
}

#[test]
fn a_form_the_lowering_does_not_lower_exits_5_and_names_the_tree_walker() {
    let f = path("tests/fixtures/trace/unlowered.bench");
    let o = wb(&["bench", "trace", &f, "clamp"]);
    assert_eq!(code(&o), 5, "{}", err(&o));
    assert!(err(&o).contains("cannot trace `clamp`"), "{}", err(&o));
    assert!(err(&o).contains("conversion"), "the form is named: {}", err(&o));
    assert!(err(&o).contains("wb bench run"), "the remedy is named: {}", err(&o));
    assert_eq!(out(&o), "", "no rows for a call that did not trace");
    // the same file still runs on the tree walker, so the exit says the trace is what is missing
    let run = wb(&["bench", "run", &f, "clamp"]);
    assert_eq!(code(&run), 0, "{}", err(&run));
}
