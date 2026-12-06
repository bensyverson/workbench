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
