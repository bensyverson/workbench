//! `bench_check::fix`: apply the checker's edits, check again, repeat to a fixed point. No I/O:
//! the files are in memory.

use bench_check::*;
use wb_base::Applicability::{Safe, Suggested};

fn entry(body: &str) -> String {
    format!("bench 1\n{body}\n")
}

fn safe() -> FixOptions {
    FixOptions::default()
}

fn suggested() -> FixOptions {
    FixOptions {
        up_to: Suggested,
        ..FixOptions::default()
    }
}

fn run(body: &str, opts: &FixOptions) -> Fixed {
    fix("main.bench", &entry(body), &MemorySources::new(), opts)
}

fn text<'a>(f: &'a Fixed, path: &str) -> &'a str {
    &f.files.iter().find(|x| x.path == path).expect("file was changed").after
}

#[test]
fn a_clean_program_is_left_alone() {
    let f = run("fn f(xs: [int]) -> int { return xs.count }", &safe());
    assert!(f.files.is_empty() && f.applied.is_empty());
    assert_eq!(f.passes, 0);
    assert_eq!(f.stop, Stop::NothingLeft);
    assert!(f.remaining.ok());
}

#[test]
fn a_safe_fix_is_applied_and_the_program_checks() {
    let f = run("fn f(xs: [int]) -> int { return xs.count() }", &safe());
    assert!(
        text(&f, "main.bench").contains("xs.count }"),
        "{}",
        text(&f, "main.bench")
    );
    assert!(f.remaining.diagnostics.is_empty());
    assert_eq!(f.stop, Stop::NothingLeft);
    assert_eq!(f.applied.len(), 1);
    let a = &f.applied[0];
    assert_eq!(
        (a.file.as_str(), a.code.as_str(), a.line),
        ("main.bench", codes::PROPERTY_CALLED, 2)
    );
    assert_eq!(a.applicability, Safe);
}

#[test]
fn several_fixes_in_one_pass_and_the_report_is_in_source_order() {
    let f = run(
        "fn inc(n: inout int) { n += 1 }\nfn f(xs: [int]) -> int {\n  var a = 1\n  inc(a)\n  return xs.count()\n}",
        &safe(),
    );
    let got: Vec<(&str, u32)> = f.applied.iter().map(|a| (a.code.as_str(), a.line)).collect();
    assert_eq!(got, [(codes::INOUT_MARK, 5), (codes::PROPERTY_CALLED, 6)]);
    assert!(f.remaining.diagnostics.is_empty());
    assert_eq!(f.passes, 1);
}

#[test]
fn a_suggested_fix_waits_for_permission() {
    let src = "fn f(xs: [int]) -> [int] { return xs.reversed }";
    let f = run(src, &safe());
    assert!(f.files.is_empty(), "nothing safe to apply");
    assert!(f.remaining.codes().contains(&codes::NO_MEMBER));
    assert_eq!(f.skipped_suggested, 1);
    let g = run(src, &suggested());
    assert!(text(&g, "main.bench").contains("xs.reversed() }"));
    assert!(g.remaining.diagnostics.is_empty());
    assert_eq!(g.skipped_suggested, 0);
    assert_eq!(g.applied[0].applicability, Suggested);
}

#[test]
fn a_fix_that_makes_another_visible_is_followed_to_a_fixed_point() {
    // Removing `inout` (W001, suggested) leaves a stray `&` (A013, safe) at the call.
    let src =
        "fn total(xs: inout [int]) -> int { return xs.count }\nfn f() -> int {\n  var a = [1]\n  return total(&a)\n}";
    let f = run(src, &suggested());
    let after = text(&f, "main.bench");
    assert!(
        after.contains("fn total(xs: [int])") && after.contains("total(a)"),
        "{after}"
    );
    assert!(f.remaining.diagnostics.is_empty());
    assert_eq!(f.passes, 2);
    assert_eq!(f.stop, Stop::NothingLeft);
}

#[test]
fn the_pass_bound_stops_the_loop_and_says_so() {
    let src =
        "fn total(xs: inout [int]) -> int { return xs.count }\nfn f() -> int {\n  var a = [1]\n  return total(&a)\n}";
    let opts = FixOptions {
        max_passes: 1,
        ..suggested()
    };
    let f = run(src, &opts);
    assert_eq!(f.passes, 1);
    assert_eq!(f.stop, Stop::PassLimit);
    assert!(
        text(&f, "main.bench").contains("fn total(xs: [int])"),
        "the first pass is kept"
    );
    assert!(
        f.remaining.codes().contains(&codes::INOUT_MARK),
        "what is left is reported"
    );
}

#[test]
fn a_fixed_program_has_nothing_more_to_fix() {
    let f = run("fn f(xs: [int]) -> int { return xs.count() }", &safe());
    let again = fix("main.bench", text(&f, "main.bench"), &MemorySources::new(), &safe());
    assert!(again.files.is_empty());
    assert_eq!(again.passes, 0);
}

#[test]
fn an_error_with_no_edit_stays_and_is_reported() {
    let f = run("fn f(xs: [int]) -> int { return xs.count() + missing }", &safe());
    assert!(text(&f, "main.bench").contains("xs.count +"));
    assert!(f.remaining.codes().contains(&codes::UNKNOWN_NAME));
    assert!(!f.remaining.ok());
}

#[test]
fn the_parsers_edits_are_applied_too() {
    let f = fix(
        "main.bench",
        "fn f() -> int { return 1; }\n",
        &MemorySources::new(),
        &safe(),
    );
    let after = text(&f, "main.bench");
    assert!(after.starts_with("bench 1\n") && !after.contains(';'), "{after}");
    assert!(f.remaining.diagnostics.is_empty(), "{:?}", f.remaining.codes());
}

#[test]
fn an_edit_in_an_imported_file_goes_to_that_file() {
    let files = MemorySources::new().with_file(
        "lib.bench",
        "bench 1\nexport fn size(xs: [int]) -> int { return xs.count() }\n",
    );
    let main = "bench 1\nuse \"lib.bench\" { size }\nfn f() -> int { return size([1]) }\n";
    let f = fix("main.bench", main, &files, &safe());
    assert_eq!(f.files.len(), 1);
    assert_eq!(f.files[0].path, "lib.bench");
    assert!(f.files[0].after.contains("xs.count }"));
    assert!(f.files[0].before.contains("xs.count()"));
    assert_eq!(f.applied[0].file, "lib.bench");
    assert!(f.remaining.diagnostics.is_empty());
}

#[test]
fn edits_in_the_entry_and_an_import_both_apply() {
    let files = MemorySources::new().with_file(
        "lib.bench",
        "bench 1\nexport fn size(xs: [int]) -> int { return xs.count() }\n",
    );
    let main = "bench 1\nuse \"lib.bench\" { size }\nfn f(xs: [int]) -> int { return xs.count() + size(xs) }\n";
    let f = fix("main.bench", main, &files, &safe());
    let paths: Vec<&str> = f.files.iter().map(|x| x.path.as_str()).collect();
    assert_eq!(paths, ["main.bench", "lib.bench"], "entry first");
    assert!(f.remaining.diagnostics.is_empty());
}

#[test]
fn a_package_is_not_a_file_so_its_edits_are_not_applied() {
    let files = MemorySources::new().with_package(
        "geometry",
        "bench 1\nexport fn size(xs: [int]) -> int { return xs.count() }\n",
    );
    let main = "bench 1\nuse \"geometry\" { size }\nfn f() -> int { return size([1]) }\n";
    let f = fix("main.bench", main, &files, &safe());
    assert!(f.files.is_empty());
    assert_eq!(f.skipped_unwritable, 1);
    assert!(f.remaining.codes().contains(&codes::PROPERTY_CALLED));
}

#[test]
fn warnings_with_a_safe_edit_would_be_applied_but_none_exists_yet() {
    // Every warning's edit is suggested: a safe run leaves the warning and says nothing broke.
    let f = run("fn total(xs: inout [int]) -> int { return xs.count }", &safe());
    assert!(f.files.is_empty());
    assert!(f.remaining.ok());
    assert_eq!(f.remaining.warnings().count(), 1);
    assert_eq!(f.skipped_suggested, 1);
}
