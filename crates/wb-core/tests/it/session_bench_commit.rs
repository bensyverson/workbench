//! A slider of a workbench file commits to its text (leaf qlewTM): a drag previews the composed run with the `param(...)`
//! literal written, its release is one edit for the editor core, and the in-place rebuild of the text that edit makes keeps
//! what the slider showed. The same choice the single Program's Controls make (`live/controls.rs`).

use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, Patch, RunFile, RunJob};
use wb_core::live::Commit;
use wb_core::session_run::{SessionRun, Taken};

const CAMERA: &str = include_str!("../../../bench-check/tests/fixtures/workbench/camera/camera.bench");
const LENSBENCH: &str =
    include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../scripts/bench-wb-dogfood/kits/camera/packages/scene/scene.bench");

fn file(path: &str, text: &str) -> RunFile {
    RunFile {
        path: path.into(),
        bytes: text.into(),
        pkg: 0,
    }
}

fn camera_job(n: u32, text: &str) -> RunJob {
    RunJob {
        job: n,
        name: "camera.bench".into(),
        text: text.into(),
        step: n,
        kind: job_kind::TEXT,
        files: vec![
            file("lensbench/lensbench.bench", LENSBENCH),
            file("scene/scene.bench", SCENE),
        ],
        ..RunJob::default()
    }
}

fn texts(patches: &[Patch]) -> String {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn slider(patches: &[Patch], name: &str) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name: n, value } if n == "data-slider" && value == name => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no slider `{name}` in {patches:?}"))
}

fn at(kind: u32, node: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: Vec::new(),
    }
}

/// `base` with the commit's one edit applied (the test texts are ASCII, so UTF-16 units are bytes).
fn applied(base: &str, c: &Commit) -> String {
    let (start, del) = (c.start as usize, c.del as usize);
    let text = String::from_utf16(&c.text).expect("text");
    format!("{}{}{}", &base[..start], text, &base[start + del..])
}

fn opened() -> (SessionRun, u32) {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    let shown = s.show(0);
    let objdist = slider(&shown, "objdist");
    (s, objdist)
}

#[test]
fn a_drag_previews_with_the_literal_written_and_commits_nothing_until_the_release() {
    let (mut s, objdist) = opened();
    let after = texts(
        &s.bench_event(&at(event::INPUT, objdist, "2000"))
            .expect("the workbench answers"),
    );
    assert!(after.contains("focus 2000 mm"), "the lens refocuses: {after}");
    let held = s.bench().expect("bench").in_force().to_owned();
    assert!(
        held.contains("let objdist = param(2000.0, in: 150.0...1000000.0)"),
        "{held}"
    );
    assert!(s.take_action_commits().pop().is_none(), "a preview is not a commit");
}

#[test]
fn a_release_commits_one_edit_on_the_param_literal() {
    let (mut s, objdist) = opened();
    s.bench_event(&at(event::INPUT, objdist, "1800"));
    s.bench_event(&at(event::INPUT, objdist, "2000"));
    s.bench_event(&at(event::CHANGE_VALUE, objdist, "2000"));
    let c = s.take_action_commits().pop().expect("the release commits");
    assert_eq!(applied(CAMERA, &c), CAMERA.replace("param(1500.0,", "param(2000.0,"));
    assert_eq!(c.base_hash, wb_abi::text_hash(CAMERA.encode_utf16()));
    assert!(s.take_action_commits().pop().is_none(), "one edit");
}

#[test]
fn the_edit_the_commit_makes_is_taken_in_place_and_keeps_the_slider_and_an_undo_puts_it_back() {
    let (mut s, objdist) = opened();
    s.bench_event(&at(event::INPUT, objdist, "2000"));
    s.bench_event(&at(event::CHANGE_VALUE, objdist, "2000"));
    let c = s.take_action_commits().pop().expect("commit");
    let edited = applied(CAMERA, &c);
    let a = s.take(&camera_job(2, &edited), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    assert_eq!(s.bench().expect("bench").in_force(), edited);
    assert!(!texts(&s.show(0)).contains("focus 1500 mm"), "the moved slider is kept");
    // the editor's undo: the text before, taken in place, and the slider follows the literal
    let a = s.take(&camera_job(3, CAMERA), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    let back = texts(&s.show(0));
    assert!(back.contains("focus 1500 mm"), "{back}");
}

#[test]
fn a_release_after_the_text_moved_commits_against_the_text_then_in_force() {
    let (mut s, objdist) = opened();
    s.bench_event(&at(event::INPUT, objdist, "2000"));
    let moved = CAMERA.replace("size: 0.5)", "size: 0.6)");
    s.take(&camera_job(2, &moved), None);
    assert!(
        s.take_action_commits().pop().is_none(),
        "the older gesture's preview is not committed"
    );
    s.bench_event(&at(event::CHANGE_VALUE, objdist, "2000"));
    let c = s.take_action_commits().pop().expect("a release is its own gesture");
    assert_eq!(c.base_hash, wb_abi::text_hash(moved.encode_utf16()));
    assert_eq!(applied(&moved, &c), moved.replace("param(1500.0,", "param(2000.0,"));
}

#[test]
fn a_param_whose_argument_is_no_literal_plays_without_a_commit_and_says_why() {
    let computed = CAMERA.replace("param(1500.0,", "param(1000.0 + 500.0,");
    let mut s = SessionRun::new();
    let a = s.take(&camera_job(1, &computed), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    let shown = s.show(0);
    let objdist = slider(&shown, "objdist");
    let after = texts(&s.bench_event(&at(event::INPUT, objdist, "2000")).expect("answers"));
    assert!(after.contains("focus 2000 mm"), "it still plays: {after}");
    s.bench_event(&at(event::CHANGE_VALUE, objdist, "2000"));
    assert!(s.take_action_commits().pop().is_none());
    assert_eq!(s.bench().expect("bench").in_force(), computed);
    let why = s.bench().expect("bench").slider_refusal("objdist").expect("a reason");
    assert!(why.contains("H011") && why.contains("Computed"), "{why}");
}
