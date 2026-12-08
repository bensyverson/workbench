//! `wb preview` driving the binary on a survey's panels (`tests/fixtures/preview/tally.bench`, no founding example's):
//! the report with each problem and fix, the picture held to a golden PNG, a render view's nodes and gestures, and the
//! refusals that name what to do next.
//!
//! The golden is `tests/golden/preview-readout-narrow.png`: open it to judge the picture. `UPDATE_GOLDEN=1` rewrites it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const WB: &str = env!("CARGO_BIN_EXE_wb");

fn wb(dir: &Path, args: &[&str]) -> Output {
    Command::new(WB).current_dir(dir).args(args).output().expect("run wb")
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

fn here(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

/// A folder holding `tally.bench` beside the kit's `view` package, where `use "view"` finds it.
fn setup(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("wb-preview-tests")
        .join(test);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    std::fs::copy(here("tests/fixtures/preview/tally.bench"), dir.join("tally.bench")).expect("copy");
    copy_dir(&here("../../kit/bench/packages/view"), &dir.join("packages/view"));
    dir
}

const NARROW_REPORT: &str = "\
readout · state few · 110x70
col 0,0 110x63 gap=3 pad=4
  text 4,4 102x15 \"picked 3 of t…\" bold
  meter 4,22 102x15 tone=warn min=0 max=8 value=3
  row 4,40 102x19 gap=4
    button 4,40 51x19 \"clear\" tone=bad send={\"control\":\"g0\",\"value\":{}}
    button 59,40 78x19 \"keep them\" send={\"control\":\"g1\",\"value\":{}}
problems:
  1 clipped  col/text[0]  \"picked 3 of the findings found\" needs 205 px, has 102
    fix: set maxLines: 1 on col/text[0] if the cut is meant; no other change tried here shows it whole without a new problem
  2 overflow  col/row[2]  content needs 133 px wide, has 102
    fix: no one change tried here fixes this without a new problem: col/row[2] is 31 px short in width; take something out or give it more room
";

#[test]
fn a_panel_that_does_not_fit_prints_each_problem_with_its_fix_and_still_exits_0() {
    let dir = setup("report");
    let o = wb(
        &dir,
        &[
            "preview",
            "tally.bench",
            "readout",
            "--state",
            "few",
            "--size",
            "110x70",
        ],
    );
    assert_eq!(out(&o), NARROW_REPORT, "{}", err(&o));
    // a layout finding is information, not a defect (Ben, 2026-12-08): it never fails the run
    assert_eq!(code(&o), 0);
}

/// What must still fail: a layout problem is information, but a panel's own mistake (a G code) is not.
#[test]
fn a_panels_own_mistake_still_exits_1_while_layout_problems_do_not() {
    let dir = setup("mistake");
    std::fs::copy(here("tests/fixtures/preview/broken.bench"), dir.join("broken.bench")).expect("copy");
    let o = wb(&dir, &["preview", "broken.bench", "gauge", "--json"]);
    let text = out(&o);
    assert!(text.starts_with("{\"ok\":false,"), "{text}{}", err(&o));
    assert!(text.contains("G003"), "the mistake is named: {text}");
    assert_eq!(code(&o), 1, "{text}");
}

#[test]
fn its_picture_matches_the_reviewed_golden() {
    let dir = setup("golden");
    let o = wb(
        &dir,
        &[
            "preview",
            "tally.bench",
            "readout",
            "--state",
            "few",
            "--size",
            "110x70",
            "--png",
            "narrow.png",
        ],
    );
    assert_eq!(
        out(&o),
        format!("{NARROW_REPORT}picture   narrow.png  (problems 1, 2)\n")
    );
    assert_eq!(code(&o), 0);
    let png = std::fs::read(dir.join("narrow.png")).expect("the picture is written");
    assert_eq!(&png[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    let golden = here("tests/golden/preview-readout-narrow.png");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(golden.parent().expect("dir")).expect("mkdir");
        std::fs::write(&golden, &png).expect("write the golden");
    }
    let want = std::fs::read(&golden).expect("the golden: run with UPDATE_GOLDEN=1 once and look at it");
    assert!(png == want, "the picture differs from {}", golden.display());
}

#[test]
fn a_panel_that_fits_says_so_and_exits_0() {
    let dir = setup("fits");
    let o = wb(
        &dir,
        &["preview", "tally.bench", "tally", "--state", "few", "--size", "420x260"],
    );
    assert!(out(&o).starts_with("tally · state few · 420x260\n"), "{}", out(&o));
    assert!(out(&o).ends_with("problems: none\n"), "{}", out(&o));
    assert_eq!(code(&o), 0, "{}", err(&o));
}

#[test]
fn a_sample_has_no_size_so_the_default_cell_is_used_until_size_names_one() {
    let dir = setup("size");
    let o = wb(
        &dir,
        &[
            "preview",
            "tally.bench",
            "readout",
            "--state",
            "few",
            "--size",
            "300x70",
        ],
    );
    assert!(out(&o).starts_with("readout · state few · 300x70\n"), "{}", out(&o));
    assert!(out(&o).ends_with("problems: none\n"), "{}", out(&o));
    assert_eq!(code(&o), 0);
    let o = wb(&dir, &["preview", "tally.bench", "readout", "--state", "few"]);
    assert!(out(&o).starts_with("readout · state few · 360x240\n"), "{}", out(&o));
}

#[test]
fn every_state_is_laid_out_and_each_scrolling_box_and_tab_gets_a_named_picture() {
    let dir = setup("states");
    let o = wb(
        &dir,
        &[
            "preview",
            "tally.bench",
            "tally",
            "--size",
            "170x110",
            "--png",
            "shot.png",
        ],
    );
    let text = out(&o);
    for head in [
        "tally · state few · 170x110",
        "tally · state empty · 170x110",
        "tally · state most · 170x110",
    ] {
        assert!(text.contains(head), "{text}");
    }
    assert_eq!(code(&o), 0, "a cell this small has problems, which are notes");
    for file in [
        "shot-few.png",
        "shot-few-tab2.png",
        "shot-most.png",
        "shot-most-tab2.png",
    ] {
        assert!(dir.join(file).exists(), "{file}: {text}");
        assert!(text.contains(&format!("picture   {file}")), "{text}");
    }
    assert!(text.contains("picture   shot-few.png  (problems 1, 2, 3, 4)"), "{text}");
}

#[test]
fn no_view_lays_every_view_on_every_sample_and_names_each_picture_by_both() {
    let dir = setup("every");
    let o = wb(
        &dir,
        &["preview", "tally.bench", "--size", "170x110", "--png", "all.png"],
    );
    let text = out(&o);
    for view in ["tally", "readout"] {
        for state in ["few", "empty", "most"] {
            let head = format!("{view} · state {state} · 170x110\n");
            assert!(text.contains(&head), "{head}{text}");
        }
    }
    for state in ["few", "empty", "most"] {
        assert!(text.contains(&format!("dot · state {state}\n")), "{text}");
    }
    assert!(text.contains("picture   all-tally-few.png"), "{text}");
    assert!(dir.join("all-readout-empty.png").exists(), "{text}");
    assert_eq!(code(&o), 0);
    let o = wb(&dir, &["preview", "tally.bench", "--json", "--state", "empty"]);
    let json = out(&o);
    assert!(
        json.contains("\"view\":null") && json.contains("\"view\":\"dot\""),
        "{json}"
    );
}

#[test]
fn a_sample_with_a_size_is_refused_by_the_checker_with_a_tip() {
    let dir = setup("oldsize");
    let text = std::fs::read_to_string(dir.join("tally.bench")).expect("read");
    std::fs::write(
        dir.join("old.bench"),
        text.replace("preview few()", "preview few(420, 260)"),
    )
    .expect("write");
    let o = wb(&dir, &["preview", "old.bench", "readout"]);
    assert_eq!(code(&o), 4);
    assert!(
        out(&o).contains("A preview has no size") && out(&o).contains("wb preview --size"),
        "{}",
        out(&o)
    );
}

#[test]
fn a_render_view_with_markup_prints_its_nodes_as_markup_and_lists_its_gestures() {
    let dir = setup("view");
    let o = wb(&dir, &["preview", "tally.bench", "dot", "--state", "few", "--markup"]);
    let text = out(&o);
    assert!(text.starts_with("dot · state few\n"), "{text}");
    assert!(text.contains("<circle"), "{text}");
    assert!(text.contains("<svg"), "{text}");
    assert!(
        text.contains("gestures:\n  svg/circle[0]  on: send(pick, {node: 7})\n"),
        "{text}"
    );
    assert_eq!(code(&o), 0, "{}", err(&o));
}

/// A view with two holds, a send, a drag and a drop target, beside the kit's `view` package.
fn pads(test: &str) -> PathBuf {
    let dir = setup(test);
    std::fs::copy(here("tests/fixtures/preview/pads.bench"), dir.join("pads.bench")).expect("copy");
    dir
}

#[test]
fn a_render_view_prints_a_summary_not_its_markup_unless_asked() {
    let dir = pads("summary");
    let o = wb(&dir, &["preview", "pads.bench", "board"]);
    let text = out(&o);
    assert_eq!(code(&o), 0, "{}{text}", err(&o));
    assert!(text.starts_with("board · state rest\n"), "{text}");
    assert!(
        text.contains("markup: 4 elements (div 4), 3 text nodes, ") && text.contains("--markup"),
        "{text}"
    );
    assert!(!text.contains("<div"), "the markup is behind --markup: {text}");
    let o = wb(&dir, &["preview", "pads.bench", "board", "--markup"]);
    assert!(out(&o).contains("<div"), "{}", out(&o));
    assert!(!out(&o).contains("markup: "), "{}", out(&o));
    let j = wb(&dir, &["preview", "pads.bench", "board", "--json"]);
    assert!(!out(&j).contains("<div"), "--json follows the same rows: {}", out(&j));
    let j = wb(&dir, &["preview", "pads.bench", "board", "--json", "--markup"]);
    assert!(out(&j).contains("<div"), "{}", out(&j));
}

#[test]
fn gestures_print_as_an_author_writes_them_and_a_sample_holds_nothing() {
    let dir = pads("spelling");
    let o = wb(&dir, &["preview", "pads.bench", "board", "--markup"]);
    let text = out(&o);
    assert_eq!(code(&o), 0, "{}{text}", err(&o));
    for spelling in [
        "div/div[0]  on: hold(keys, 60)\n",
        "div/div[1]  on: hold(keys, 61)\n",
        "div/div[2]  on: send(pick, {node: 2})\n",
        "div/div[2]  drag: drag(pick, {node: 3})\n",
        "div/div[2]  over: over(4)\n",
    ] {
        assert!(text.contains(spelling), "missing {spelling:?} in {text}");
    }
    assert!(!text.contains("case1") && !text.contains("wb-controls"), "{text}");
    assert!(
        !text.contains("data-hold"),
        "a sample has no run, so no place is held; the page's own marker is not the author's: {text}"
    );
}

#[test]
fn json_is_one_document_with_the_rows() {
    let dir = setup("json");
    let o = wb(
        &dir,
        &[
            "preview",
            "tally.bench",
            "readout",
            "--state",
            "few",
            "--size",
            "110x70",
            "--json",
        ],
    );
    let text = out(&o);
    assert!(
        text.starts_with("{\"ok\":true,"),
        "layout problems do not make the run not ok: {text}"
    );
    assert!(
        text.contains("\"clean\":false") && text.contains("\"name\":\"few\""),
        "the state still says it is not clean: {text}"
    );
    assert_eq!(text.lines().count(), 1);
    assert_eq!(code(&o), 0);
}

#[test]
fn a_view_or_state_there_is_not_is_exit_2_and_lists_those_there_are() {
    let dir = setup("refusals");
    let o = wb(&dir, &["preview", "tally.bench", "tally2"]);
    assert_eq!(code(&o), 2);
    assert!(
        err(&o).contains("no view or panel `tally2`") && err(&o).contains("tally, readout, dot"),
        "{}",
        err(&o)
    );
    let o = wb(&dir, &["preview", "tally.bench", "tally", "--state", "wide"]);
    assert_eq!(code(&o), 2);
    assert!(
        err(&o).contains("no preview state `wide`") && err(&o).contains("few, empty, most"),
        "{}",
        err(&o)
    );
}

#[test]
fn a_file_with_no_previews_says_how_to_declare_one() {
    let dir = setup("nopreviews");
    let text = std::fs::read_to_string(dir.join("tally.bench")).expect("read");
    let kept: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim_start().starts_with("preview "))
        .collect();
    std::fs::write(dir.join("bare.bench"), kept.join("\n") + "\n").expect("write");
    let o = wb(&dir, &["preview", "bare.bench", "readout"]);
    assert_eq!(code(&o), 2);
    assert!(
        err(&o).contains("has no previews") && err(&o).contains("preview <sample>() -> (<State>, <B>)"),
        "{}",
        err(&o)
    );
}

#[test]
fn bad_invocations_are_usage_errors_that_say_what_to_write() {
    let dir = setup("usage");
    let o = wb(&dir, &["preview", "tally.bench", "readout", "extra"]);
    assert_eq!(code(&o), 2);
    assert!(
        err(&o).contains("takes a target and, if you want one, a view") && err(&o).contains("usage: wb preview"),
        "{}",
        err(&o)
    );
    let o = wb(&dir, &["preview", "tally.bench", "readout", "--size", "wide"]);
    assert_eq!(code(&o), 2);
    assert!(
        err(&o).contains("`--size wide` is not a size") && err(&o).contains("--size 360x240"),
        "{}",
        err(&o)
    );
    let o = wb(&dir, &["preview", "tally.bench", "readout", "--size", "0x20"]);
    assert_eq!(code(&o), 2);
    let o = wb(&dir, &["preview", "tally.bench", "readout", "--png"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("`--png` needs a file"), "{}", err(&o));
    let o = wb(&dir, &["preview", "tally.bench", "readout", "--wide"]);
    assert_eq!(code(&o), 2);
    assert!(err(&o).contains("not a flag of `wb preview`"), "{}", err(&o));
}

#[test]
fn a_file_that_is_missing_or_does_not_check_is_exit_4() {
    let dir = setup("target");
    let o = wb(&dir, &["preview", "nothing.bench", "readout"]);
    assert_eq!(code(&o), 4);
    assert!(
        err(&o).contains("cannot read `nothing.bench`") && err(&o).contains("again"),
        "{}",
        err(&o)
    );
    std::fs::write(dir.join("broken.bench"), "bench 1\nlet x: int = \"s\"\n").expect("write");
    let o = wb(&dir, &["preview", "broken.bench", "readout"]);
    assert_eq!(code(&o), 4);
    assert!(
        err(&o).contains("does not check") && err(&o).contains("wb bench check broken.bench"),
        "{}",
        err(&o)
    );
}

#[test]
fn a_picture_that_cannot_be_written_is_exit_4_naming_the_path() {
    let dir = setup("unwritable");
    let o = wb(
        &dir,
        &[
            "preview",
            "tally.bench",
            "readout",
            "--state",
            "few",
            "--png",
            "nowhere/a.png",
        ],
    );
    assert_eq!(code(&o), 4);
    assert!(err(&o).contains("cannot write `nowhere/a.png`"), "{}", err(&o));
}

#[test]
fn help_has_no_preconditions_and_a_bare_preview_is_the_help() {
    let dir = setup("help");
    for args in [
        &["preview", "--help"][..],
        &["preview"],
        &["preview", "--size", "x", "--help"],
    ] {
        let o = wb(&dir, args);
        assert_eq!(code(&o), 0, "{args:?}");
        assert!(
            out(&o).starts_with("wb preview <target> [<view>]") && out(&o).contains("example\n  wb preview"),
            "{}",
            out(&o)
        );
    }
    let o = wb(&dir, &[]);
    assert!(out(&o).contains("wb preview"), "the primer lists it");
}
