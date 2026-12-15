//! A workbench file's views and Controls in the page (leaf 4jWnye, stage 3): a `<part>.view.<view>` cell is a pane that
//! draws the part's view from its run, a stack is one pane of layers placed by the frame path, and the parts' Controls
//! are one form in the `.controls` pane, played into the run. The packages are `crates/fixtures/workbench-page/`: a lens and a
//! scene (the designed camera), a site, a rover and a tally (the survey), each with a `ui` block.

use wb_abi::schema::{event, job_kind};
use wb_abi::{Event, Patch, RunFile, RunJob};
use wb_core::session_run::SessionRun;

const CAMERA: &str = include_str!("../../../../crates/fixtures/workbench-page/camera/camera.bench");
const LENSBENCH: &str =
    include_str!("../../../../crates/fixtures/workbench-page/camera/packages/lensbench/lensbench.bench");
const SCENE: &str = include_str!("../../../../crates/fixtures/workbench-page/camera/packages/scene/scene.bench");
const SURVEY: &str = include_str!("../../../../crates/fixtures/workbench-page/survey/survey.bench");
const SITE: &str = include_str!("../../../../crates/fixtures/workbench-page/survey/packages/site/site.bench");
const ROVER: &str = include_str!("../../../../crates/fixtures/workbench-page/survey/packages/rover/rover.bench");
const TALLY: &str = include_str!("../../../../crates/fixtures/workbench-page/survey/packages/tally/tally.bench");

fn file(path: &str, text: &str) -> RunFile {
    RunFile {
        pkg: 0,
        path: path.into(),
        bytes: text.into(),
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

fn survey_job() -> RunJob {
    RunJob {
        job: 1,
        name: "survey.bench".into(),
        text: SURVEY.into(),
        step: 1,
        kind: job_kind::TEXT,
        files: vec![
            file("site/site.bench", SITE),
            file("rover/rover.bench", ROVER),
            file("tally/tally.bench", TALLY),
        ],
        ..RunJob::default()
    }
}

fn pointer(kind: u32, node: u32) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: String::new(),
        under: Vec::new(),
    }
}

fn input(node: u32, value: &str) -> Event {
    Event {
        value: value.into(),
        ..pointer(event::INPUT, node)
    }
}

/// The ids of the elements made with `tag`, in order.
fn made(patches: &[Patch], tag: &str) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Create { id, tag: t, .. } | Patch::CreateBefore { id, tag: t, .. } if t == tag => Some(*id),
            _ => None,
        })
        .collect()
}

/// The last value any attribute `name` was given.
fn attrs(patches: &[Patch], name: &str) -> Vec<String> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { name: n, value, .. } if n == name => Some(value.clone()),
            _ => None,
        })
        .collect()
}

fn shown_text(patches: &[Patch]) -> String {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_camera_places_its_views_as_panes_and_draws_them_from_the_parts() {
    let mut s = SessionRun::new();
    let a = s.take(&camera_job(1, CAMERA), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    assert_eq!(
        a.report.views,
        Some(vec![
            "design.view.crossSection".to_owned(),
            "stage.view.floor".into(),
            ".controls".into()
        ])
    );
    let shown = s.show(0);
    // the lens's cross-section: its axis and one line a surface; the scene's floor: a circle a shape
    assert!(made(&shown, "line").len() >= 4, "{shown:?}");
    assert_eq!(
        made(&shown, "circle").len(),
        3,
        "a circle for each of the scene's shapes"
    );
    assert!(
        shown_text(&shown).contains("focal"),
        "the cross-section is labeled from the lens's state"
    );
}

#[test]
fn a_parts_control_is_one_form_in_the_controls_pane_and_plays_into_its_input() {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    let shown = s.show(0);
    let forms = inputs_of(&shown);
    // the three sliders, then the lens's `slide` and the scene's `look` (each slider's number field is left out)
    assert!(forms.len() >= 5, "{} inputs: {shown:?}", forms.len());
    let before = attrs(&shown, "x1");
    // `design.slide` is the form's first Control: its input moves the lens along its axis
    let slide = forms[3];
    let after = s.bench_event(&input(slide, "5")).expect("the workbench answers");
    let moved = attrs(&after, "x1");
    assert!(
        moved.contains(&"5".to_owned()),
        "the first surface line moved to 5: {moved:?} (before {before:?})"
    );
}

#[test]
fn a_range_an_edit_changes_reaches_the_slider_and_its_value_follows_the_run() {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    s.show(0);
    let edited = CAMERA.replace("in: 5.0...120.0", "in: 5.0...200.0");
    let a = s.take(&camera_job(2, &edited), None);
    assert_eq!(a.taken, wb_core::session_run::Taken::InPlace, "{:?}", a.report.diags);
    let shown = s.show(0);
    assert!(
        attrs(&shown, "max").contains(&"200".to_owned()),
        "the slider's max follows the edit: {shown:?}"
    );
}

#[test]
fn the_survey_stacks_the_rovers_marker_over_the_ground_and_places_it_by_the_edge() {
    let mut s = SessionRun::new();
    let a = s.take(&survey_job(), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    assert_eq!(
        a.report.views,
        Some(vec![
            "ground.view.field + scout.view.track".to_owned(),
            ".controls".into(),
            "log.view.board".into()
        ])
    );
    let shown = s.show(0);
    // the ground's five samples, the rover's marker; the rover's layer is placed in the ground's extent, takes no hits
    assert_eq!(made(&shown, "circle").len(), 6, "{shown:?}");
    let classes = attrs(&shown, "class");
    assert!(classes.iter().any(|c| c.contains("wb-hits-none")), "{classes:?}");
    let styles = attrs(&shown, "style");
    assert!(
        styles.iter().any(|c| c.contains("left:") && c.contains("width:")),
        "the stacked layer is placed by its frame path: {styles:?}"
    );
    assert!(shown_text(&shown).contains("found"), "the tally's board is drawn");
}

#[test]
fn the_rovers_drive_buttons_are_held_and_released_into_its_input() {
    let mut s = SessionRun::new();
    s.take(&survey_job(), None);
    let shown = s.show(0);
    let buttons = made(&shown, "button");
    assert!(!buttons.is_empty(), "the Drive Control has buttons: {shown:?}");
    s.frame(0.0);
    s.bench_event(&pointer(event::POINTER_DOWN, buttons[3]))
        .expect("answers");
    // `right` is the fourth button: the rover, a part ticking every 0.05 s, takes the record at its next tick and moves
    // east for one tick, 30 m/s for 0.05 s, from x 20
    let moved: Vec<Patch> = (1..=6).flat_map(|k| s.frame(f64::from(k) * 16.0).patches).collect();
    // a frame point lands as a fraction of the field: 21.5 of 160 m
    assert!(attrs(&moved, "x").contains(&"13.4375%".to_owned()), "{moved:?}");
    s.bench_event(&pointer(event::POINTER_UP, buttons[3])).expect("answers");
}

#[test]
fn a_param_the_text_changes_moves_its_slider_without_a_drag() {
    let mut s = SessionRun::new();
    s.take(&camera_job(1, CAMERA), None);
    s.show(0);
    let edited = CAMERA.replace("param(2.0, in: 0.7...22.0)", "param(4.0, in: 0.7...22.0)");
    let a = s.take(&camera_job(2, &edited), None);
    assert_eq!(a.taken, wb_core::session_run::Taken::InPlace, "{:?}", a.report.diags);
    let shown = s.show(0);
    let values = attrs(&shown, "value");
    assert!(
        values.contains(&"4".to_owned()),
        "the f-number slider shows the text's new value: {values:?}"
    );
}

/// Two parts of one package that declare `nudge` and `shove` Controls, and show how often they have stepped.
const PADS: &str = r#"bench 1
use view { Node, View, el, text }

record Level { value: f64 in 0...1 }

export builder Pads {
  label: String = "",
}

record State {
  n: int,
  last: f64 = 0.0,
}

pub language Pads {
  fn init(p: Pads) -> State { return State(n: 0) }
  fn step(st: inout State, p: Pads, nudge: [Level max 4], shove: [Level max 4]) {
    for l in nudge {
      st.n += 1
      st.last = l.value
    }
    for l in shove {
      st.n += 10
    }
  }
  fn text(st: State, p: Pads) -> String { return "{p.label} n={st.n} last={st.last}" }
}

pub ui Pads {
  /// Nudge
  control nudge = .number(look: .slider)
  /// Shove
  control shove = .number(look: .knob)
}
"#;

fn pads_job(n: u32, steps: &str) -> RunJob {
    let text = format!(
        "bench 1\nuse workbench {{ Workbench }}\nuse pads {{ Pads }}\n\
         let left = Pads().label(\"left\")\nlet right = Pads().label(\"right\")\n\
         pub let w = Workbench()\n  .part(left)\n  .part(right)\n{steps}\n  .clock(.none)\n  .show(.row(items: [(1, left), (1, right), (1, .controls)]))\n"
    );
    RunJob {
        job: n,
        name: "pads.bench".into(),
        text,
        step: n,
        kind: job_kind::TEXT,
        files: vec![file("pads/pads.bench", PADS)],
        ..RunJob::default()
    }
}

/// The ids of the `input` elements of the controls form that play a Control: past the workbench's sliders (it has none).
/// A number's value field, beside its slider, plays the same Control and is left out.
fn inputs_of(patches: &[Patch]) -> Vec<u32> {
    made(patches, "input")
        .into_iter()
        .filter(|id| {
            !patches.iter().any(
                |p| matches!(p, Patch::Attr { id: i, name, value } if i == id && name == "type" && value == "number"),
            )
        })
        .collect()
}

#[test]
fn a_part_without_a_page_wire_has_its_own_controls_and_a_shared_one_plays_every_part_it_names() {
    let mut s = SessionRun::new();
    let a = s.take(&pads_job(1, ""), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    // four Controls: each part's `nudge` and `shove`
    assert_eq!(inputs_of(&s.show(0)).len(), 4);

    let mut s = SessionRun::new();
    let steps = "  .wire(from: page.out.nudge, to: left.in.nudge)\n  .wire(from: page.out.nudge, to: right.in.nudge)";
    let a = s.take(&pads_job(1, steps), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    let shown = s.show(0);
    // `nudge` once, shared, and each part's `shove`
    let forms = inputs_of(&shown);
    assert_eq!(forms.len(), 3, "{shown:?}");
    let played = s.bench_event(&input(forms[0], "0.5")).expect("the workbench answers");
    let t = shown_text(&played);
    assert!(
        t.contains("left n=1 last=0.5") && t.contains("right n=1 last=0.5"),
        "both parts take it: {t}"
    );
}

#[test]
fn hide_takes_a_control_off_the_page() {
    let mut s = SessionRun::new();
    let a = s.take(&pads_job(1, "  .hide(left.in.shove)\n  .hide(right.in.nudge)"), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    assert_eq!(inputs_of(&s.show(0)).len(), 2, "left's nudge and right's shove remain");
}

#[test]
fn a_settled_edit_that_changes_the_pages_controls_opens_a_new_run() {
    let mut s = SessionRun::new();
    s.take(&pads_job(1, ""), None);
    s.show(0);
    let a = s.take(&pads_job(2, "  .hide(left.in.shove)"), None);
    assert_eq!(a.taken, wb_core::session_run::Taken::Restarted, "{:?}", a.report.diags);
    assert_eq!(inputs_of(&s.show(0)).len(), 3);
}

#[test]
fn a_parts_own_control_plays_another_part_too_by_its_page_name() {
    let mut s = SessionRun::new();
    let steps = "  .wire(from: page.out[\"left.nudge\"], to: right.in.shove)";
    let a = s.take(&pads_job(1, steps), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    let shown = s.show(0);
    // left's `nudge`, left's `shove`, right's `nudge`; right's `shove` is left's `nudge` now
    let forms = inputs_of(&shown);
    assert_eq!(forms.len(), 3, "{shown:?}");
    let played = s.bench_event(&input(forms[0], "0.5")).expect("the workbench answers");
    let t = shown_text(&played);
    assert!(t.contains("left n=1 last=0.5"), "its owner takes it: {t}");
    assert!(t.contains("right n=10"), "and so does the part it feeds: {t}");
}

fn key(kind: u32, code: &str) -> Event {
    Event {
        value: code.into(),
        ..pointer(kind, 0)
    }
}

/// The key table and the lock the session last told the page of.
fn routing(s: &mut SessionRun) -> (Vec<Vec<String>>, Vec<bool>) {
    let (mut tables, mut locks) = (Vec::new(), Vec::new());
    for r in s.take_routing() {
        match r {
            wb_abi::Request::Keys { bytes } => tables.push(
                wb_abi::KeyTable::decode(&bytes)
                    .expect("a table")
                    .entries
                    .into_iter()
                    .map(|e| e.code)
                    .collect(),
            ),
            wb_abi::Request::Locked { on } => locks.push(on),
            _ => {}
        }
    }
    (tables, locks)
}

#[test]
fn a_workbench_whose_controls_take_keys_publishes_the_table_and_waits_for_a_gesture() {
    let mut s = SessionRun::new();
    s.take(&survey_job(), None);
    s.show(0);
    let (tables, locks) = routing(&mut s);
    assert_eq!(tables.len(), 1, "the rover's four arrows, bare and with Shift");
    assert!(tables[0].contains(&"ArrowRight".to_owned()), "{tables:?}");
    assert_eq!(locks, [true]);
    assert_eq!(routing(&mut s), (vec![], vec![]), "said once");
    // a key before the gesture plays nothing
    s.frame(0.0);
    s.bench_event(&key(event::KEY_DOWN, "ArrowRight")).expect("answers");
    let early: Vec<Patch> = (1..=6).flat_map(|k| s.frame(f64::from(k) * 16.0).patches).collect();
    assert!(!attrs(&early, "x").contains(&"13.4375%".to_owned()), "{early:?}");
    s.bench_event(&key(event::KEY_UP, "ArrowRight")).expect("answers");
    s.bench_event(&key(event::GESTURE, "")).expect("answers");
    assert_eq!(routing(&mut s), (vec![], vec![false]), "the gesture unlocks the page");
}

#[test]
fn a_key_plays_the_workbench_part_that_declares_it_and_a_blur_lets_go() {
    let mut s = SessionRun::new();
    s.take(&survey_job(), None);
    s.show(0);
    s.bench_event(&key(event::GESTURE, "")).expect("answers");
    s.frame(0.0);
    s.bench_event(&key(event::KEY_DOWN, "ArrowRight")).expect("answers");
    // `right` held: the rover, ticking every 0.05 s, moves east 30 m/s for one tick from x 20
    let moved: Vec<Patch> = (1..=6).flat_map(|k| s.frame(f64::from(k) * 16.0).patches).collect();
    assert!(attrs(&moved, "x").contains(&"13.4375%".to_owned()), "{moved:?}");
    // a blur lets go: the button's record is sent again with `right` false, and the rover stands still
    s.bench_event(&key(event::BLUR, "")).expect("answers");
    for k in 7..=12 {
        s.frame(f64::from(k) * 16.0);
    }
    let later: Vec<Patch> = (13..=60).flat_map(|k| s.frame(f64::from(k) * 16.0).patches).collect();
    assert!(
        attrs(&later, "x").is_empty(),
        "the rover stands still once let go: {later:?}"
    );
}

#[test]
fn a_key_no_control_takes_is_the_pages_own() {
    let mut s = SessionRun::new();
    s.take(&survey_job(), None);
    s.show(0);
    s.bench_event(&key(event::GESTURE, "")).expect("answers");
    let patches = s.bench_event(&key(event::KEY_DOWN, "KeyZ")).expect("answers");
    assert!(patches.is_empty(), "{patches:?}");
}

#[test]
fn a_framed_views_box_is_a_view_so_its_strokes_stay_pixels() {
    // `[land.units]`: the page's `.wb-view svg[wb-layer="frame"] *` rule keeps a stroke at its pixel width, so every layer box
    // that holds a view is a `wb-view`; a stacked layer's paper is the bottom one's (web/host.css)
    let mut s = SessionRun::new();
    s.take(&survey_job(), None);
    let shown = s.show(0);
    let classes = attrs(&shown, "class");
    let boxes: Vec<&String> = classes.iter().filter(|c| c.contains("wb-layer")).collect();
    assert_eq!(
        boxes.len(),
        3,
        "the ground, the marker and the tally's board: {classes:?}"
    );
    assert!(boxes.iter().all(|c| c.split(' ').any(|w| w == "wb-view")), "{boxes:?}");
}

#[test]
fn a_quick_tap_of_a_key_moves_the_rover_one_tick() {
    let mut s = SessionRun::new();
    s.take(&survey_job(), None);
    s.show(0);
    s.bench_event(&key(event::GESTURE, "")).expect("answers");
    s.frame(0.0);
    s.bench_event(&key(event::KEY_DOWN, "ArrowRight")).expect("answers");
    s.bench_event(&key(event::KEY_UP, "ArrowRight")).expect("answers");
    let moved: Vec<Patch> = (1..=10).flat_map(|k| s.frame(f64::from(k) * 16.0).patches).collect();
    assert!(attrs(&moved, "x").contains(&"13.4375%".to_owned()), "{moved:?}");
}
