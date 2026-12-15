//! `wb bench check` and warnings: advice is reported beside errors, never changes the exit code
//! unless `--deny-warnings`, and carries its tip and edits in `--json`.

use std::path::Path;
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
fn temp(name: &str, text: &str) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-cli-warnings");
    std::fs::create_dir_all(&dir).expect("mkdir");
    let p = dir.join(name);
    std::fs::write(&p, text).expect("write");
    p.to_string_lossy().into_owned()
}

/// Checks, with an `inout` parameter nothing changes (`W001`).
const WARNS: &str = "bench 1\nfn total(xs: inout [int]) -> int { return xs.count }\n";
const CLEAN: &str = "bench 1\nfn total(xs: [int]) -> int { return xs.count }\n";
const ERRORS: &str = "bench 1\nfn total(xs: inout [int]) -> int { return missing }\n";

#[test]
fn a_warning_is_printed_with_its_tip_and_the_exit_stays_zero() {
    let f = temp("warns.bench", WARNS);
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let s = out(&o);
    assert!(s.contains("W001"), "{s}");
    assert!(s.contains(":2:") && s.contains("xs"), "row with a place: {s}");
    assert!(s.contains("tip:"), "{s}");
    assert!(s.contains("1 warning"), "{s}");
    assert!(s.contains("ok"), "a warning is not a refusal: {s}");
}

#[test]
fn deny_warnings_makes_a_warning_exit_one() {
    let f = temp("deny.bench", WARNS);
    let o = wb(&["bench", "check", &f, "--deny-warnings"]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("W001"));
}

#[test]
fn deny_warnings_on_a_clean_file_is_still_zero() {
    let f = temp("deny-clean.bench", CLEAN);
    let o = wb(&["bench", "check", &f, "--deny-warnings"]);
    assert_eq!(code(&o), 0);
    assert_eq!(out(&o), format!("ok {f}\n"));
}

#[test]
fn a_clean_file_prints_ok_alone() {
    let f = temp("clean.bench", CLEAN);
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 0);
    assert_eq!(out(&o), format!("ok {f}\n"));
}

#[test]
fn errors_come_first_and_warnings_wait() {
    let f = temp("errors.bench", ERRORS);
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 1);
    let s = out(&o);
    assert!(s.contains("A001"), "{s}");
    assert!(!s.contains("W001"), "{s}");
}

#[test]
fn json_carries_severity_edits_and_applicability() {
    let f = temp("json.bench", WARNS);
    let o = wb(&["bench", "check", &f, "--json"]);
    assert_eq!(code(&o), 0);
    let s = out(&o);
    assert!(s.contains("\"ok\":true"), "{s}");
    assert!(s.contains("\"severity\":\"warning\""), "{s}");
    assert!(s.contains("\"applicability\":\"suggested\""), "{s}");
    assert!(s.contains("\"edits\":[{"), "{s}");
}

#[test]
fn json_with_deny_warnings_is_not_ok() {
    let f = temp("json-deny.bench", WARNS);
    let o = wb(&["bench", "check", &f, "--json", "--deny-warnings"]);
    assert_eq!(code(&o), 1);
    assert!(out(&o).contains("\"ok\":false"), "{}", out(&o));
}

#[test]
fn json_edits_of_an_error_say_safe() {
    let f = temp(
        "json-safe.bench",
        "bench 1\nfn f(xs: [int]) -> int { return xs.count() }\n",
    );
    let o = wb(&["bench", "check", &f, "--json"]);
    assert_eq!(code(&o), 1);
    assert!(out(&o).contains("\"applicability\":\"safe\""), "{}", out(&o));
}

#[test]
fn run_still_runs_a_program_that_only_warns() {
    let f = temp(
        "run.bench",
        "bench 1\nfn total(xs: inout [int]) -> int { return xs.count }\nfn f() -> int {\n  var a = [1, 2, 3]\n  return total(&a)\n}\n",
    );
    let o = wb(&["bench", "run", &f, "f"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert_eq!(out(&o).trim(), "3");
}

#[test]
fn deny_warnings_is_not_a_flag_of_run() {
    let f = temp("run-deny.bench", CLEAN);
    let o = wb(&["bench", "run", &f, "total", "[[1]]", "--deny-warnings"]);
    assert_eq!(code(&o), 2);
}

#[test]
fn check_help_names_warnings() {
    let o = wb(&["bench", "check", "--help"]);
    assert!(out(&o).contains("--deny-warnings"), "{}", out(&o));
}

/// A Program that checks and lowers: its hooks do nothing the compiler cannot run.
const LOWERS: &str = "bench 1\nrecord State { n: int }\npub builder Idle { x: int in 1...5 = 1 }\npub language Idle {\n  fn init(p: Idle) -> State { return State(n: 0) }\n  fn step(st: inout State, p: Idle) { }\n}\npub let idle = Idle()\n";

/// A Program that checks but does not lower: a name kind's value made from text is a form the IR
/// lowering refuses (the same shape target_profiles.rs holds, in one file).
const DOES_NOT_LOWER: &str = "bench 1\nrecord State { n: int, u: f64 }\nname Op\nfn scale() -> f64 {\n  let o = Op(\"add\")\n  return 1.0\n}\npub builder Unlowered { x: int in 1...5 = 1 }\npub language Unlowered {\n  fn init(p: Unlowered) -> State { return State(n: 0, u: 0.0) }\n  fn step(st: inout State, p: Unlowered) {\n    st.u = scale()\n  }\n}\npub let unlowered = Unlowered()\n";

#[test]
fn a_program_that_lowers_gets_no_warning() {
    let f = temp("lowers-ok.bench", LOWERS);
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let s = out(&o);
    assert!(!s.contains("W018"), "a Program that lowers says nothing: {s}");
    assert_eq!(s, format!("ok {f}\n"), "{s}");
}

#[test]
fn a_program_that_does_not_lower_warns_with_the_reason_and_place() {
    let f = temp("lowers-bad.bench", DOES_NOT_LOWER);
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 0, "a warning is not a refusal: {}{}", out(&o), err(&o));
    let s = out(&o);
    let row = s
        .lines()
        .find(|l| l.contains("W018"))
        .unwrap_or_else(|| panic!("no W018 row: {s}"));
    assert!(row.starts_with(&format!("{f}:")), "the row carries the place: {row}");
    assert!(row.contains("unlowered"), "the Program is named: {row}");
    assert!(row.contains("does not lower"), "the refusal is told: {row}");
    assert!(s.contains("1 warning"), "{s}");
}

#[test]
fn deny_warnings_fails_a_program_that_does_not_lower() {
    let f = temp("lowers-deny.bench", DOES_NOT_LOWER);
    let o = wb(&["bench", "check", &f, "--deny-warnings"]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("W018"));
}

#[test]
fn a_checker_error_gets_no_lowering_warning_on_top() {
    let mut text = DOES_NOT_LOWER.to_string();
    text.push_str("let broken: int = nowhere\n");
    let f = temp("lowers-err.bench", &text);
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let s = out(&o);
    assert!(s.contains("A001"), "{s}");
    assert!(!s.contains("W018"), "no lowering warning on top of errors: {s}");
}

#[test]
fn the_lowering_warning_is_in_json_with_its_severity() {
    let f = temp("lowers-json.bench", DOES_NOT_LOWER);
    let o = wb(&["bench", "check", &f, "--json"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let s = out(&o);
    assert!(s.contains("\"code\":\"W018\""), "{s}");
    assert!(s.contains("\"severity\":\"warning\""), "{s}");
    assert!(s.contains("\"ok\":true"), "{s}");
}

/// examples/slow holds `==` on a Param on purpose (a form the LIR refuses by design, which keeps
/// the example on the interpreter): it checks, its IR lowers, and the compiled stage refuses it.
#[test]
fn a_program_whose_ir_lowers_but_does_not_compile_warns_with_the_lirs_reason() {
    let f = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/slow/slow.bench")
        .to_string_lossy()
        .into_owned();
    let o = wb(&["bench", "check", &f]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let s = out(&o);
    let row = s
        .lines()
        .find(|l| l.contains("W018"))
        .unwrap_or_else(|| panic!("no W018 row: {s}"));
    assert!(row.contains("slow"), "the Program is named: {row}");
    assert!(row.contains("does not compile"), "the stage is told: {row}");
    assert!(row.contains("== on a Param"), "the reason is the refusal's: {row}");
}
