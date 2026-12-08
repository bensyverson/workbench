//! `fix()` applies the checker's safe fixes to the file in force, through the same build-first write as `edit`; `at`
//! asks `wb bench at` what is at a place.

use crate::snippet::Fake;
use wb_agent::{FileKind, run_input};

const PROPERTY_CALLED: &str = "bench 1\nfn size(xs: [int]) -> int {\n  return xs.count()\n}\n";

#[test]
fn fix_applies_the_safe_fixes_and_says_which() {
    let mut w = Fake::open(PROPERTY_CALLED, FileKind::Workbench);
    let r = run_input("return fix()", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(
        w.writes,
        ["bench 1\nfn size(xs: [int]) -> int {\n  return xs.count\n}\n"]
    );
    assert!(
        r.result.starts_with("fixed 1 in a.bench: A018 line 3\n"),
        "{}",
        r.result
    );
    assert!(
        r.result.contains("applied"),
        "the write's own answer follows: {}",
        r.result
    );
}

#[test]
fn fix_with_nothing_to_fix_writes_nothing() {
    let mut w = Fake::open("bench 1\nfn one() -> int {\n  return 1\n}\n", FileKind::Workbench);
    let r = run_input("return fix()", &mut w);
    assert!(!r.error, "{}", r.result);
    assert!(w.writes.is_empty());
    assert!(
        r.result
            .starts_with("nothing to fix: the checker has no safe fix for a.bench."),
        "{}",
        r.result
    );
}

#[test]
fn fix_leaves_a_suggested_fix_for_the_author_and_says_so() {
    // W001 suggests removing an `inout` that is never changed: callers lose their `&`, so it waits for a person
    let text = "bench 1\nfn bump(n: inout int) -> int {\n  return n + 1\n}\nfn g() -> int {\n  var k = 1\n  return bump(&k)\n}\n";
    let mut w = Fake::open(text, FileKind::Workbench);
    let r = run_input("return fix()", &mut w);
    assert!(!r.error, "{}", r.result);
    assert!(w.writes.is_empty());
    assert!(r.result.contains("1 suggested fix is left"), "{}", r.result);
}

#[test]
fn a_fixed_text_that_does_not_build_changes_nothing() {
    // the stand-in refuses any text holding BROKEN, as a build would refuse it
    let text = "bench 1\n// BROKEN\nfn size(xs: [int]) -> int {\n  return xs.count()\n}\n";
    let mut w = Fake::open(text, FileKind::Workbench);
    let r = run_input("return fix()", &mut w);
    assert!(!r.error, "{}", r.result);
    assert!(w.writes.is_empty());
    assert!(
        r.result.contains("changed nothing: the text does not build."),
        "{}",
        r.result
    );
}

#[test]
fn fix_with_no_file_open_says_so() {
    let mut w = Fake::new(PROPERTY_CALLED);
    let r = run_input("return fix()", &mut w);
    assert!(!r.error, "{}", r.result);
    assert!(w.writes.is_empty());
    assert!(r.result.starts_with("changed nothing:"), "{}", r.result);
}

#[test]
fn at_asks_the_command_line_and_the_bare_line_works_too() {
    let mut w = Fake::new("x");
    let r = run_input("return at(\"3:12\")", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(w.clis[0], vec!["bench", "at", "3:12"]);
    let r = run_input("at Settings.gain", &mut w);
    assert!(!r.error, "{}", r.result);
    assert_eq!(w.clis[1], vec!["bench", "at", "Settings.gain"]);
}
