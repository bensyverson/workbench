//! `wb run <file> --book`: each page of `book/` beside the entry runs on a fresh headless page, its links in document
//! order, and a link that is refused or traps at run time fails the run naming the page, line and link.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn run(args: &[&str]) -> Output {
    Command::new(WB)
        .arg("run")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run wb")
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

/// A folder holding the counter workbench and a book of `pages` (stem, text).
fn project(name: &str, pages: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-run-book-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("book")).expect("mkdir");
    let counter = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/run/counter.bench");
    std::fs::copy(counter, dir.join("counter.bench")).expect("copy");
    for (stem, text) in pages {
        std::fs::write(dir.join(format!("book/{stem}.md")), text).expect("write");
    }
    dir
}

fn entry(dir: &Path) -> String {
    dir.join("counter.bench").to_string_lossy().into_owned()
}

#[test]
fn the_lens_bench_book_runs_clean_and_prints_a_block_per_link() {
    let f = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/lens-bench/lens-bench.bench")
        .to_string_lossy()
        .into_owned();
    let o = run(&[&f, "--book"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    let text = out(&o);
    for want in [
        "> open name=lensBench",
        "> set param=fnumber value=8",
        "> show pane=design.spots",
        "> control name=design.format value=.apsC",
        "> reveal file=lens-bench.bench name=design",
        "> open name=singlet",
    ] {
        assert!(text.contains(want), "no block `{want}`: {text}");
    }
    assert!(text.contains("> edit file=lens-bench.bench"), "the edit link: {text}");
    assert!(text.contains("> ask "), "the ask link is a note: {text}");
    assert!(text.contains("quick-start"), "the page is named: {text}");
}

#[test]
fn a_link_refused_only_in_the_state_its_page_reaches_fails_naming_page_and_line() {
    let page = "# T\n\nWhat it is.\n\n1. [rename](wb:edit?file=counter.bench&find=Speed&with=Pace)\n2. [again](wb:edit?file=counter.bench&find=Speed&with=Rate)\n";
    let dir = project("state", &[("quick-start", page)]);
    let o = run(&[&entry(&dir), "--book"]);
    assert_eq!(code(&o), 1, "{}{}", out(&o), err(&o));
    let e = err(&o);
    assert!(e.contains("quick-start"), "names the page: {e}");
    assert!(e.contains("line 6"), "names the line: {e}");
    assert!(e.contains("edit"), "names the link: {e}");
    assert!(!e.contains("line 5"), "the first link ran fine: {e}");
    assert!(out(&o).contains("> edit file=counter.bench"), "{}", out(&o));
}

#[test]
fn every_page_starts_on_a_fresh_session() {
    let a = "# A\n\nFirst.\n\n1. [rename](wb:edit?file=counter.bench&find=Speed&with=Pace)\n";
    let b = "# B\n\nSecond.\n\n1. [rename](wb:edit?file=counter.bench&find=Speed&with=Rate)\n";
    let dir = project("fresh", &[("quick-start", a), ("more", b)]);
    let o = run(&[&entry(&dir), "--book"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
}

#[test]
fn an_ask_link_is_a_note_not_a_failure() {
    let page = "# T\n\nWhat it is.\n\n1. [why](wb:ask?q=Why%20is%20it%20so)\n";
    let dir = project("ask", &[("quick-start", page)]);
    let o = run(&[&entry(&dir), "--book"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("Why is it so"), "{}", out(&o));
}

#[test]
fn a_program_with_no_book_folder_is_refused_with_advice() {
    let dir = project("none", &[]);
    std::fs::remove_dir_all(dir.join("book")).expect("rm");
    let o = run(&[&entry(&dir), "--book"]);
    assert_eq!(code(&o), 4, "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("book/"), "{}", err(&o));
}

#[test]
fn json_keeps_stdout_to_json_lines() {
    let page = "# T\n\nWhat it is.\n\n1. [x](wb:set?param=speed&value=2)\n";
    let dir = project("json", &[("quick-start", page)]);
    let o = run(&[&entry(&dir), "--book", "--json"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    for l in out(&o).lines() {
        assert!(l.starts_with('{'), "a JSON line: {l}");
    }
}

#[test]
fn a_page_that_is_not_utf8_is_left_out_with_a_warning_and_the_exit_stays_0() {
    let page = "# T\n\nWhat it is.\n\n1. [x](wb:set?param=speed&value=2)\n";
    let dir = project("utf8", &[("quick-start", page)]);
    std::fs::write(dir.join("book/bad.md"), [0xff, 0xfe, 0x23]).expect("write");
    let o = run(&[&entry(&dir), "--book"]);
    assert_eq!(code(&o), 0, "{}{}", out(&o), err(&o));
    // `wb run`'s check already reports the book's warnings (stdout in text mode), so `--book` adds none of its own
    assert!(
        out(&o).contains("book/bad.md") && out(&o).contains("M018"),
        "{}",
        out(&o)
    );
    assert_eq!(out(&o).matches("M018").count(), 1, "said once: {}", out(&o));
    assert!(!out(&o).contains("# book/bad.md"), "the page is not run: {}", out(&o));
    let j = run(&[&entry(&dir), "--book", "--json"]);
    assert_eq!(code(&j), 0);
    assert!(err(&j).contains("M018"), "{}", err(&j));
    assert!(out(&j).lines().all(|l| l.starts_with('{')), "{}", out(&j));
}
