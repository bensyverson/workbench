//! A workbench's book on the command line: `wb bench check`, `wb check` and `wb bundle` read `book/` beside the entry and
//! resolve its links against the built workbench; `wb show` prints the names as ready links.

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

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn fresh(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-book-tests").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("book")).expect("mkdir");
    dir
}

const PROGRAM: &str = "bench 1\n/// Gain\nlet gain = param(0.5, in: 0.0...1.0)\npub let size: int = 3\n";

/// A Program with a book whose Quick Start is `steps` after a title and a summary.
fn project(name: &str, steps: &str) -> PathBuf {
    let dir = fresh(name);
    std::fs::write(dir.join("p.bench"), PROGRAM).expect("write");
    std::fs::write(
        dir.join("book/quick-start.md"),
        format!("# T\n\nWhat it is.\n\n{steps}\n"),
    )
    .expect("write");
    dir
}

const GOOD: &str = "1. [open](wb:open?name=size)\n2. [quieter](wb:set?param=gain&value=0.25)\n3. [see it](wb:reveal?file=p.bench&name=size)";

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[test]
fn a_program_whose_book_holds_resolves_clean() {
    let dir = project("good", GOOD);
    let o = wb(&["bench", "check", &s(&dir.join("p.bench"))]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(!out(&o).contains(" M0"), "{}", out(&o));
}

#[test]
fn a_dead_link_is_an_error_with_its_page_line_and_a_tip_and_the_exit_is_one() {
    let dir = project(
        "dead",
        "1. [a](wb:open?name=size)\n2. [b](wb:set?param=gane&value=0.2)\n3. [c](wb:set?param=gain&value=7)",
    );
    let o = wb(&["bench", "check", &s(&dir.join("p.bench"))]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let t = out(&o);
    assert!(
        t.contains("book/quick-start.md:6:1 M002 no param `gane`") && t.contains("did you mean `gain`?"),
        "{t}"
    );
    assert!(t.contains("book/quick-start.md:7:1 M003"), "{t}");
}

#[test]
fn json_carries_the_books_findings() {
    let dir = project("json", "1. [b](wb:open?name=nosuch)");
    let o = wb(&["bench", "check", &s(&dir.join("p.bench")), "--json"]);
    assert_eq!(code(&o), 1);
    assert!(
        out(&o).contains("\"book\":[") && out(&o).contains("\"code\":\"M002\""),
        "{}",
        out(&o)
    );
}

#[test]
fn an_edit_link_must_leave_the_workbench_checking() {
    let ok = project(
        "edit-ok",
        "1. [x](wb:edit?file=p.bench&find=pub%20let%20size%3A%20int%20%3D%203&with=pub%20let%20size%3A%20int%20%3D%204)",
    );
    assert!(!out(&wb(&["bench", "check", &s(&ok.join("p.bench"))])).contains("M006"));
    let bad = project(
        "edit-bad",
        "1. [x](wb:edit?file=p.bench&find=pub%20let%20size%3A%20int%20%3D%203&with=pub%20let%20size%3A%20int%20%3D%20nope)",
    );
    let o = wb(&["bench", "check", &s(&bad.join("p.bench"))]);
    assert_eq!(code(&o), 1);
    assert!(out(&o).contains("M006"), "{}", out(&o));
}

#[test]
fn a_program_with_no_book_says_nothing_and_a_workbench_with_none_warns() {
    let dir = fresh("nobook");
    std::fs::remove_dir(dir.join("book")).expect("rmdir");
    std::fs::write(dir.join("p.bench"), PROGRAM).expect("write");
    let o = wb(&["bench", "check", &s(&dir.join("p.bench"))]);
    assert_eq!(
        (code(&o), out(&o).as_str()),
        (0, format!("ok {}\n", s(&dir.join("p.bench"))).as_str())
    );
}

#[test]
fn bundle_carries_the_book_with_the_role_book_and_refuses_on_a_book_error() {
    let wasm = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wb-book-tests/core.wasm");
    std::fs::create_dir_all(wasm.parent().expect("dir")).expect("mkdir");
    std::fs::write(&wasm, [0, 97, 115, 109, 1, 0, 0, 0]).expect("write");
    let dir = project("bundle", GOOD);
    let page = dir.join("page.html");
    let o = wb(&[
        "bundle",
        &s(&dir.join("p.bench")),
        "--wasm",
        &s(&wasm),
        "--out",
        &s(&page),
    ]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let html = std::fs::read_to_string(&page).expect("page");
    assert!(
        html.contains("\"name\":\"book/quick-start.md\"") && html.contains("\"role\":\"book\""),
        "the book rides wb-docs"
    );
    // a book folder named by --book
    let other = fresh("bundle-other");
    std::fs::write(other.join("p.bench"), PROGRAM).expect("write");
    let elsewhere = fresh("bundle-elsewhere");
    std::fs::write(
        elsewhere.join("book/quick-start.md"),
        "# E\n\nElsewhere.\n\n1. [a](wb:pause)",
    )
    .expect("write");
    let page2 = other.join("page.html");
    let o = wb(&[
        "bundle",
        &s(&other.join("p.bench")),
        "--wasm",
        &s(&wasm),
        "--out",
        &s(&page2),
        "--book",
        &s(&elsewhere.join("book")),
    ]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(std::fs::read_to_string(&page2).expect("page").contains("Elsewhere."));
    // an error refuses and writes nothing
    let bad = project("bundle-bad", "1. [b](wb:open?name=nosuch)");
    let page3 = bad.join("page.html");
    let o = wb(&[
        "bundle",
        &s(&bad.join("p.bench")),
        "--wasm",
        &s(&wasm),
        "--out",
        &s(&page3),
    ]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("M002") && !page3.exists());
}

#[test]
fn the_lens_bench_workbench_holds_a_real_quick_start() {
    let o = wb(&["check", &s(&repo("examples/lens-bench/lens-bench.bench"))]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(!out(&o).contains(" M0"), "its book resolves: {}", out(&o));
}

#[test]
fn a_workbench_file_with_no_quick_start_is_a_warning() {
    let dir = fresh("wb-noqs");
    std::fs::copy(
        repo("examples/lens-bench/lens-bench.bench"),
        dir.join("lens-bench.bench"),
    )
    .expect("copy");
    copy_dir(&repo("examples/lens-bench/packages"), &dir.join("packages"));
    let _ = std::fs::remove_dir_all(dir.join("book"));
    let o = wb(&["check", &s(&dir.join("lens-bench.bench"))]);
    assert_eq!(
        code(&o),
        0,
        "a missing Quick Start is a warning: {}{}",
        out(&o),
        err(&o)
    );
    assert!(out(&o).contains("M011"), "{}", out(&o));
}

#[test]
fn a_workbench_files_names_are_scoped_to_the_part_that_declares_them() {
    let dir = fresh("wb-scope");
    std::fs::copy(
        repo("examples/lens-bench/lens-bench.bench"),
        dir.join("lens-bench.bench"),
    )
    .expect("copy");
    copy_dir(&repo("examples/lens-bench/packages"), &dir.join("packages"));
    let steps = "1. [bare](wb:control?name=format&value=.apsC)\n2. [other part](wb:control?name=stage.format&value=.apsC)\n3. [button](wb:control?name=design.bestFocus&press=nosuch)\n4. [fine](wb:control?name=design.bestFocus&press=best)\n5. [clockless](wb:pause)";
    std::fs::write(dir.join("book/quick-start.md"), format!("# T\n\nS.\n\n{steps}\n")).expect("write");
    let o = wb(&["check", &s(&dir.join("lens-bench.bench"))]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let t = out(&o);
    for line in [5, 6, 7] {
        assert!(
            t.contains(&format!("book/quick-start.md:{line}:1 M002")),
            "line {line}: {t}"
        );
    }
    assert!(
        t.contains("M004") && t.contains("no clock"),
        "the lens bench has no clock: {t}"
    );
    assert!(
        !t.contains("book/quick-start.md:8:"),
        "a Control of the part, a button of its record: {t}"
    );
}

#[test]
fn show_prints_the_addressable_names_as_ready_links() {
    let o = wb(&["show", &s(&repo("examples/lens-bench/lens-bench.bench"))]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let t = out(&o);
    assert!(t.contains("link wb:open?name=lensBench"), "{t}");
    assert!(t.contains("link wb:set?param=fnumber&value=2  range 0.7...22"), "{t}");
    assert!(t.contains("link wb:control?name=design."), "{t}");
    assert!(t.contains("link wb:show?pane=editor"), "{t}");
    assert!(!t.contains("wb:seek"), "the lens bench has no clock: {t}");
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for e in std::fs::read_dir(from).expect("read_dir") {
        let e = e.expect("entry");
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).expect("copy");
        }
    }
}
