//! A part's Control with `to:` on the workbench page (leaf m38qGl): it previews the composed run with the literal of its
//! target written and, at the release, commits one edit on that literal, as a workbench slider does
//! (`session_bench_commit.rs`). Over the camera workbench, which is no founding example: the lens package gets a Control
//! that plays its first surface's radius.

use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, Patch, RunFile, RunJob};
use wb_core::live::Commit;
use wb_core::session_run::{SessionRun, Taken};

const CAMERA: &str = include_str!("../../../../crates/fixtures/workbench-page/camera/camera.bench");
const LENSBENCH: &str =
    include_str!("../../../../crates/fixtures/workbench-page/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../crates/fixtures/workbench-page/camera/packages/scene/scene.bench");

const RADIUS: &str = "  /// Front radius\n  control rfront = .number(to: (p) => p.surface[0].radius, step: 1.0)\n";
const COMPUTED: &str = "  /// Sensor\n  control sens = .number(to: (p) => p.sensor.value, step: 1.0)\n";

/// The lens package with a Control or two added to its `ui` block, before the one it has.
fn lensbench(extra: &str) -> String {
    let at = "  /// Slide\n  /// Moves the lens along its axis.\n";
    assert!(LENSBENCH.contains(at), "the lens package's ui block moved");
    LENSBENCH.replace(at, &format!("{extra}{at}"))
}

fn file(path: &str, text: &str) -> RunFile {
    RunFile {
        path: path.into(),
        bytes: text.into(),
        pkg: 0,
    }
}

fn job(n: u32, text: &str, lens: &str) -> RunJob {
    RunJob {
        job: n,
        name: "camera.bench".into(),
        text: text.into(),
        step: n,
        kind: job_kind::TEXT,
        files: vec![
            file("lensbench/lensbench.bench", lens),
            file("scene/scene.bench", SCENE),
        ],
        ..RunJob::default()
    }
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

/// The input of the Control whose label is `label`, in whichever pane draws the `.controls` form: the first input after
/// the label's text.
fn range_of(s: &mut SessionRun, label: &str) -> u32 {
    let shown: Vec<Patch> = (0..6).flat_map(|pane| s.show(pane)).collect();
    range_in(&shown, label)
}

fn range_in(shown: &[Patch], label: &str) -> u32 {
    let at = shown
        .iter()
        .position(|p| matches!(p, Patch::TextNode { text, .. } if text == label))
        .unwrap_or_else(|| panic!("no Control labeled `{label}`: {shown:?}"));
    shown[at..]
        .iter()
        .find_map(|p| match p {
            Patch::Create { id, tag, .. } if tag == "input" => Some(*id),
            _ => None,
        })
        .expect("the label has an input")
}

fn applied(base: &str, c: &Commit) -> String {
    let (start, del) = (c.start as usize, c.del as usize);
    let text = String::from_utf16(&c.text).expect("text");
    format!("{}{}{}", &base[..start], text, &base[start + del..])
}

fn opened(lens: &str) -> (SessionRun, u32) {
    let mut s = SessionRun::new();
    let a = s.take(&job(1, CAMERA, lens), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    let node = range_of(&mut s, "Front radius");
    (s, node)
}

/// The value the input `node` shows, in the patches of the panes drawn after `s` took its text.
fn shown_value(s: &mut SessionRun, node: u32) -> String {
    (0..6)
        .flat_map(|pane| s.show(pane))
        .find_map(|p| match p {
            Patch::Prop { id, name, value } if id == node && name == "value" => Some(value),
            _ => None,
        })
        .expect("the input shows a value")
}

#[test]
fn a_part_control_first_shows_its_targets_literal() {
    let mut s = SessionRun::new();
    s.take(&job(1, CAMERA, &lensbench(RADIUS)), None);
    let patches: Vec<Patch> = (0..6).flat_map(|pane| s.show(pane)).collect();
    let at = patches
        .iter()
        .position(|p| matches!(p, Patch::TextNode { text, .. } if text == "Front radius"))
        .expect("the label");
    let shown = patches[at..].iter().find_map(|p| match p {
        Patch::Prop { name, value, .. } if name == "value" => Some(value.as_str()),
        _ => None,
    });
    assert_eq!(shown, Some("60"), "the literal is `radius: 60`");
}

#[test]
fn a_part_control_follows_the_literal_after_a_commit_and_an_undo() {
    let lens = lensbench(RADIUS);
    let (mut s, node) = opened(&lens);
    s.bench_event(&at(event::INPUT, node, "55"));
    s.bench_event(&at(event::CHANGE_VALUE, node, "55"));
    let c = s.take_action_commits().pop().expect("commit");
    let edited = applied(CAMERA, &c);
    s.take(&job(2, &edited, &lens), None);
    let back = s.take(&job(3, CAMERA, &lens), None);
    assert_eq!(back.taken, Taken::InPlace);
    assert_eq!(
        shown_value(&mut s, node),
        "60",
        "the Control shows the restored literal"
    );
}

#[test]
fn a_part_control_with_to_previews_the_literal_and_writes_nothing_until_the_release() {
    let (mut s, node) = opened(&lensbench(RADIUS));
    s.bench_event(&at(event::INPUT, node, "55"));
    let held = s.bench().expect("bench").in_force().to_owned();
    assert!(held.contains(".surface(radius: 55.0, t: 6, index: 1.5)"), "{held}");
    assert!(s.take_action_commits().pop().is_none(), "a preview is not a commit");
}

#[test]
fn a_release_commits_one_edit_on_the_literal_in_the_workbench_file() {
    let (mut s, node) = opened(&lensbench(RADIUS));
    s.bench_event(&at(event::INPUT, node, "50"));
    s.bench_event(&at(event::INPUT, node, "55"));
    s.bench_event(&at(event::CHANGE_VALUE, node, "55"));
    let c = s.take_action_commits().pop().expect("the release commits");
    assert_eq!(applied(CAMERA, &c), CAMERA.replace("radius: 60,", "radius: 55.0,"));
    assert_eq!(c.base_hash, wb_abi::text_hash(CAMERA.encode_utf16()));
    assert!(s.take_action_commits().pop().is_none(), "one edit");
}

#[test]
fn the_edit_is_taken_in_place_and_an_undo_puts_the_literal_back() {
    let lens = lensbench(RADIUS);
    let (mut s, node) = opened(&lens);
    s.bench_event(&at(event::INPUT, node, "55"));
    s.bench_event(&at(event::CHANGE_VALUE, node, "55"));
    let c = s.take_action_commits().pop().expect("commit");
    let edited = applied(CAMERA, &c);
    let a = s.take(&job(2, &edited, &lens), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    assert_eq!(s.bench().expect("bench").in_force(), edited);
    let a = s.take(&job(3, CAMERA, &lens), None);
    assert_eq!(a.taken, Taken::InPlace, "{:?}", a.report.diags);
    assert_eq!(s.bench().expect("bench").in_force(), CAMERA);
}

#[test]
fn a_target_that_is_no_literal_commits_nothing_and_says_why() {
    let mut s = SessionRun::new();
    let a = s.take(&job(1, CAMERA, &lensbench(&format!("{RADIUS}{COMPUTED}"))), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    let node = range_of(&mut s, "Sensor");
    s.bench_event(&at(event::INPUT, node, "30"));
    s.bench_event(&at(event::CHANGE_VALUE, node, "30"));
    assert!(s.take_action_commits().pop().is_none());
    assert_eq!(s.bench().expect("bench").in_force(), CAMERA);
    let why = s
        .bench()
        .expect("bench")
        .slider_refusal("design.sensor.value")
        .expect("a reason");
    assert!(why.contains("H011") && why.contains("Computed"), "{why}");
}

#[test]
fn a_controls_commit_leaves_the_sliders_literal_alone() {
    let (mut s, node) = opened(&lensbench(RADIUS));
    s.bench_event(&at(event::CHANGE_VALUE, node, "55"));
    let c = s.take_action_commits().pop().expect("the Control's release");
    let after_control = applied(CAMERA, &c);
    assert!(after_control.contains("radius: 55.0"), "{after_control}");
    assert!(
        after_control.contains("param(1500.0,"),
        "the slider's literal is untouched"
    );
}

/// One gesture holds the text at a time on the workbench page too: a slider that moves in the middle of a Control's drag
/// ends the Control's first, so the release of each is described against the text the editor then holds.
#[test]
fn a_slider_in_the_middle_of_a_controls_drag_ends_the_controls_first() {
    let mut s = SessionRun::new();
    s.take(&job(1, CAMERA, &lensbench(RADIUS)), None);
    let shown: Vec<Patch> = (0..6).flat_map(|pane| s.show(pane)).collect();
    let objdist = shown
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name, value } if name == "data-slider" && value == "objdist" => Some(*id),
            _ => None,
        })
        .expect("the objdist slider");
    let node = range_in(&shown, "Front radius");
    s.bench_event(&at(event::INPUT, node, "55"));
    s.bench_event(&at(event::INPUT, objdist, "2000"));
    s.bench_event(&at(event::CHANGE_VALUE, objdist, "2000"));
    s.bench_event(&at(event::CHANGE_VALUE, node, "55"));
    let step = s.take_action_commits();
    let mut text = CAMERA.to_owned();
    for c in &step {
        text = applied(&text, c);
    }
    assert!(
        text.contains("radius: 55.0") && text.contains("param(2000.0,"),
        "{text}"
    );
    assert_eq!(s.bench().expect("bench").in_force(), text);
}
