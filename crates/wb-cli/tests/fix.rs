//! `wb bench fix` run as the binary: what it writes, what it prints, the exit codes.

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

/// A scratch folder per test, so a test's files never meet another's.
fn dir(test: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-cli-fix").join(test);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}
fn put(d: &Path, name: &str, text: &str) -> String {
    let p = d.join(name);
    std::fs::write(&p, text).expect("write");
    p.to_string_lossy().into_owned()
}
fn read(path: &str) -> String {
    std::fs::read_to_string(path).expect("read")
}

const COUNTS: &str = "bench 1\nfn f(xs: [int]) -> int {\n  return xs.count()\n}\n";
const FIXED_COUNTS: &str = "bench 1\nfn f(xs: [int]) -> int {\n  return xs.count\n}\n";
/// One safe fix (`A018`) and one suggested (`A033`).
const MIXED: &str = "bench 1\nfn f(xs: [int]) -> int {\n  let r = xs.reversed\n  return xs.count()\n}\n";

#[test]
fn fix_applies_a_safe_fix_writes_the_file_and_reports_code_and_line() {
    let d = dir("safe");
    let f = put(&d, "a.bench", COUNTS);
    let o = wb(&["bench", "fix", &f]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert_eq!(read(&f), FIXED_COUNTS);
    let s = out(&o);
    assert!(s.contains(&format!("{f}:3 A018 safe")), "{s}");
    assert!(s.contains("fixed 1 finding in 1 file"), "{s}");
}

#[test]
fn fix_on_a_clean_file_changes_nothing_and_exits_zero() {
    let d = dir("clean");
    let f = put(&d, "a.bench", FIXED_COUNTS);
    let o = wb(&["bench", "fix", &f]);
    assert_eq!(code(&o), 0);
    assert_eq!(read(&f), FIXED_COUNTS);
    assert!(out(&o).contains("nothing to fix"), "{}", out(&o));
}

#[test]
fn dry_run_prints_a_diff_and_writes_nothing() {
    let d = dir("dry");
    let f = put(&d, "a.bench", COUNTS);
    let o = wb(&["bench", "fix", &f, "--dry-run"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert_eq!(read(&f), COUNTS, "the file is untouched");
    let s = out(&o);
    assert!(s.contains("--- ") && s.contains("+++ "), "{s}");
    assert!(
        s.contains("-  return xs.count()") && s.contains("+  return xs.count"),
        "{s}"
    );
    assert!(s.contains("A018"), "{s}");
}

#[test]
fn a_suggested_fix_is_left_alone_and_reported_until_asked_for() {
    let d = dir("suggested");
    let f = put(&d, "a.bench", MIXED);
    let o = wb(&["bench", "fix", &f]);
    let after = read(&f);
    assert!(
        after.contains("xs.count\n") && after.contains("xs.reversed\n"),
        "{after}"
    );
    assert_eq!(code(&o), 1, "an error is left: {}", out(&o));
    let s = out(&o);
    assert!(s.contains("A033"), "the remaining finding is shown: {s}");
    assert!(
        err(&o).contains("--suggested"),
        "and the way to apply it is named: {}",
        err(&o)
    );

    let o = wb(&["bench", "fix", &f, "--suggested"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(read(&f).contains("xs.reversed()"), "{}", read(&f));
    assert!(out(&o).contains("A033 suggested"), "{}", out(&o));
}

#[test]
fn suggested_and_dry_run_together_show_the_diff_and_write_nothing() {
    let d = dir("suggested-dry");
    let f = put(&d, "a.bench", MIXED);
    let o = wb(&["bench", "fix", &f, "--suggested", "--dry-run"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert_eq!(read(&f), MIXED);
    assert!(out(&o).contains("+  let r = xs.reversed()"), "{}", out(&o));
}

#[test]
fn findings_with_no_fix_exit_one_and_are_printed() {
    let d = dir("remaining");
    let f = put(&d, "a.bench", "bench 1\nfn f() -> int {\n  return missing\n}\n");
    let o = wb(&["bench", "fix", &f]);
    assert_eq!(code(&o), 1);
    assert!(out(&o).contains("A001"), "{}", out(&o));
}

#[test]
fn an_edit_in_an_imported_file_is_written_to_that_file() {
    let d = dir("import");
    let lib = put(
        &d,
        "lib.bench",
        "bench 1\npub fn size(xs: [int]) -> int {\n  return xs.count()\n}\n",
    );
    let main = put(
        &d,
        "main.bench",
        "bench 1\nuse \"lib.bench\" { size }\nfn f() -> int {\n  return size([1])\n}\n",
    );
    let o = wb(&["bench", "fix", &main]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(read(&lib).contains("xs.count\n"), "{}", read(&lib));
    assert!(out(&o).contains("lib.bench:3 A018"), "{}", out(&o));
}

#[test]
fn a_second_run_has_nothing_left_to_do() {
    let d = dir("twice");
    let f = put(&d, "a.bench", COUNTS);
    assert_eq!(code(&wb(&["bench", "fix", &f])), 0);
    let o = wb(&["bench", "fix", &f]);
    assert_eq!(code(&o), 0);
    assert!(out(&o).contains("nothing to fix"), "{}", out(&o));
}

#[test]
fn a_chain_of_fixes_runs_to_a_fixed_point() {
    // `W001`'s suggested edit leaves a stray `&` that `A013` removes on the next pass.
    let d = dir("chain");
    let f = put(
        &d,
        "a.bench",
        "bench 1\nfn total(xs: inout [int]) -> int {\n  return xs.count\n}\nfn f() -> int {\n  var a = [1]\n  return total(&a)\n}\n",
    );
    let o = wb(&["bench", "fix", &f, "--suggested"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let after = read(&f);
    assert!(
        after.contains("fn total(xs: [int])") && after.contains("total(a)"),
        "{after}"
    );
    let check = wb(&["bench", "check", &f]);
    assert_eq!(out(&check), format!("ok {f}\n"));
}

#[test]
fn a_missing_file_is_exit_four_and_a_missing_argument_is_usage() {
    let o = wb(&["bench", "fix", "/nonexistent/none.bench"]);
    assert_eq!(code(&o), 4);
    assert!(err(&o).contains("wb bench fix"), "{}", err(&o));
    assert_eq!(code(&wb(&["bench", "fix"])), 2);
    assert_eq!(code(&wb(&["bench", "fix", "a.bench", "b.bench"])), 2);
    assert_eq!(code(&wb(&["bench", "fix", "a.bench", "--frobnicate"])), 2);
}

#[test]
fn fix_help_and_the_primer_name_the_verb() {
    let o = wb(&["bench", "fix", "--help"]);
    assert_eq!(code(&o), 0);
    let s = out(&o);
    assert!(
        s.contains("example") && s.contains("--suggested") && s.contains("--dry-run"),
        "{s}"
    );
    assert!(out(&wb(&["bench"])).contains("wb bench fix"));
}

#[test]
fn the_pass_count_is_spelled_as_a_plural() {
    // `total`'s `inout` goes (W001), then the stray `&` (A013): two passes.
    let d = dir("passes");
    let f = put(
        &d,
        "a.bench",
        "bench 1\nfn total(xs: inout [int]) -> int { return xs.count }\nfn g() -> int {\n  var a = [1]\n  return total(&a)\n}\n",
    );
    let o = wb(&["bench", "fix", &f, "--suggested"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("(2 passes)"), "{}", out(&o));
}

#[test]
fn dry_run_places_what_remains_in_an_import_by_the_fixed_text() {
    // The fix removes line 3 of lib.bench; the error that remains is then on line 4, column 21.
    let d = dir("dry-import");
    let lib = put(
        &d,
        "lib.bench",
        "bench 1\npub fn size(xs: [int]) -> int {\n  xs.count\n  let junk = 1\n  return xs.count + missing\n}\n",
    );
    let main = put(
        &d,
        "main.bench",
        "bench 1\nuse \"lib.bench\" { size }\nfn f() -> int { return size([1]) }\n",
    );
    let o = wb(&["bench", "fix", &main, "--suggested", "--dry-run"]);
    let s = out(&o);
    assert!(s.contains(&format!("{lib}:4:21 A001")), "{s}");
    assert!(read(&lib).contains("  xs.count\n"), "dry run writes nothing");
}

#[test]
#[ignore = "to file: `&m[k, default: v]` inserts the key even when the callee changes nothing, so W001's fix (then A013's, marked safe) changes the result 1 to 0"]
fn removing_a_never_changed_inout_keeps_what_the_program_returns() {
    let d = dir("map-default");
    let src = "bench 1\nfn total(xs: inout [int]) -> int { return xs.count }\nfn g() -> int {\n  var m: [String: [int]] = []\n  let t = total(&m[\"a\", default: []])\n  return m.count + t\n}\n";
    let f = put(&d, "a.bench", src);
    let before = out(&wb(&["bench", "run", &f, "g"]));
    wb(&["bench", "fix", &f, "--suggested"]);
    assert_eq!(out(&wb(&["bench", "run", &f, "g"])), before);
}

#[test]
fn check_json_edits_are_what_fix_applies() {
    // The same edits, on the wire: the editor can apply them without the verb.
    let d = dir("json");
    let f = put(&d, "a.bench", COUNTS);
    let o = wb(&["bench", "check", &f, "--json"]);
    let s = out(&o);
    assert!(s.contains("\"edits\":[{\"range\":["), "{s}");
    assert!(s.contains("\"text\":\"\""), "{s}");
    assert!(s.contains("\"applicability\":\"safe\""), "{s}");
}
