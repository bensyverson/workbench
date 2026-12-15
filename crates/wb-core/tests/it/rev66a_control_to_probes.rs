//! Review 66a probes over the control_to helpers. A part's Control with `to:` on the workbench page (leaf m38qGl): it previews the composed run with the literal of its
//! target written and, at the release, commits one edit on that literal, as a workbench slider does
//! (`session_bench_commit.rs`). Over the camera workbench, which is no founding example: the lens package gets a Control
//! that plays its first surface's radius.
#![allow(dead_code, unused_imports)]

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
fn p7_a_refused_move_after_a_preview_leaves_the_drag_and_the_release_commits_the_last_good_preview() {
    let lens = lensbench(RADIUS);
    let (mut s, node) = opened(&lens);
    s.bench_event(&at(event::INPUT, node, "55"));
    s.bench_event(&at(event::INPUT, node, "1e999"));
    let held = s.bench().expect("bench").in_force().to_owned();
    assert!(
        held.contains("radius: 55.0"),
        "the refused move took back the last good preview"
    );
    s.bench_event(&at(event::CHANGE_VALUE, node, "1e999"));
    let c = s
        .take_action_commits()
        .pop()
        .expect("the release commits the last good preview");
    let held = s.bench().expect("bench").in_force().to_owned();
    assert_eq!(
        applied(CAMERA, &c),
        held,
        "the commit carries what is in force to the editor"
    );
    assert!(held.contains("radius: 55.0"));
}

#[test]
fn p7b_a_refused_first_move_commits_nothing() {
    let lens = lensbench(RADIUS);
    let (mut s, node) = opened(&lens);
    s.bench_event(&at(event::INPUT, node, "1e999"));
    s.bench_event(&at(event::CHANGE_VALUE, node, "1e999"));
    assert!(s.take_action_commits().pop().is_none());
    assert_eq!(s.bench().expect("bench").in_force(), CAMERA);
}

#[test]
fn p8_negative_and_odd_values() {
    for v in ["-40", "0", "1e-9", "123456789012345678"] {
        let lens = lensbench(RADIUS);
        let (mut s, node) = opened(&lens);
        s.bench_event(&at(event::CHANGE_VALUE, node, v));
        let c = s.take_action_commits().pop();
        eprintln!(
            "{v}: {:?}",
            c.map(|c| applied(CAMERA, &c)
                .lines()
                .find(|l| l.contains("surface(radius"))
                .map(str::to_owned))
        );
    }
}
