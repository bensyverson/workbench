//! A Grip drag snaps to the `step` the Controls naming its targets carry — every target named, every naming
//! Control carrying the one step, so a translate Grip's two axes snap or stay as one (leaf GwDf1a item 3) — as
//! the Control's own slider snaps (`wb_ui::play::literal_of`'s `round_number`), and the page does not say
//! "This workbench has no sliders." above the Controls form (item 4).
//! The workbench is `tests/fixtures/grip-step/`: one number (`size`, `f64 in 0...10`) a handle drags and a
//! `.number(to: …, step: 2.0)` Control plays, on a page with no top-level params.

use wb_abi::schema::event;
use wb_abi::{Event, Patch, RunFile};
use wb_core::live::Commit;
use wb_core::live_bench::LiveBench;

const PAGE: &str = include_str!("../fixtures/grip-step/grip-step.bench");
const DIAL: &str = include_str!("../fixtures/grip-step/packages/dial/dial.bench");

fn files() -> Vec<RunFile> {
    vec![RunFile {
        pkg: 0,
        path: "dial/dial.bench".into(),
        bytes: DIAL.into(),
    }]
}

fn open() -> LiveBench {
    LiveBench::open("grip-step.bench", PAGE, &files())
        .expect("composes")
        .expect("holds a workbench")
}

fn pointer(kind: u32, node: u32, at: [f32; 2]) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 1,
        x: at[0],
        y: at[1],
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![],
    }
}

/// The id of the one node that listens for a press: the strip's handle.
fn handle(patches: &[Patch]) -> u32 {
    let ids: Vec<u32> = patches
        .iter()
        .filter_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(ids.len(), 1, "the strip's one handle: {ids:?}");
    ids[0]
}

/// `text` with the commit applied, as the editor core applies it.
fn apply(text: &str, c: &Commit) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = units[..c.start as usize].to_vec();
    out.extend_from_slice(&c.text);
    out.extend_from_slice(&units[(c.start + c.del) as usize..]);
    String::from_utf16(&out).expect("text")
}

/// The number the text holds at `marker` (`.<field>(`), however its literal is written.
fn number_at(text: &str, marker: &str) -> f64 {
    let at = text
        .find(marker)
        .unwrap_or_else(|| panic!("the text holds no `{marker}…`: {text}"));
    let rest = &text[at + marker.len()..];
    let end = rest.find(')').expect("a closing paren");
    rest[..end]
        .trim()
        .parse()
        .unwrap_or_else(|e| panic!("the literal `{}` is no number: {e}", &rest[..end]))
}

/// `text` with its one `from` replaced by `to`: a fixture edit that matched nothing would test the wrong thing.
fn replace_one(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "the fixture holds no `{from}`");
    text.replacen(from, to, 1)
}

/// A drag of the handle from `x0` to `x1` px (the strip's extent is 0...10 over the 1000 px box, so 100 px is one
/// unit), up to its release and one frame; the text the release commits over the base the drag began on.
fn drag_to_text(b: &mut LiveBench, h: u32, x0: f32, x1: f32) -> (String, String) {
    let base = b.in_force().to_owned();
    b.event(&pointer(event::POINTER_DOWN, h, [x0, 500.0]));
    b.event(&pointer(event::POINTER_MOVE, h, [x1, 500.0]));
    b.frame(0.016);
    b.event(&pointer(event::POINTER_UP, h, [x1, 500.0]));
    let commit = b.take_commits().pop().expect("a release commits");
    let after = apply(&base, &commit);
    (base, after)
}

/// A drag of the handle from `x0` to `x1` px, up to its release and one frame; the number the release commits
/// at `.size(…)`.
fn drag_to_size(b: &mut LiveBench, h: u32, x0: f32, x1: f32) -> f64 {
    let (_, after) = drag_to_text(b, h, x0, x1);
    number_at(&after, ".size(")
}

/// As `drag_to_size`, for the translate variant: the pair the release commits at `.size(…)` and `.tilt(…)`.
fn drag_to_pair(b: &mut LiveBench, h: u32, x0: f32, x1: f32) -> (f64, f64) {
    let (_, after) = drag_to_text(b, h, x0, x1);
    (number_at(&after, ".size("), number_at(&after, ".tilt("))
}

/// The strip is drawn 0...10 over the box, so pressing at 200 px and moving to 450 px gives the raw 6.5 from the
/// 4.0 the file holds.
#[test]
fn a_grip_drag_writes_the_step_snapped_value_the_controls_slider_would() {
    let mut b = open();
    let h = handle(&b.show());
    assert_eq!(
        drag_to_size(&mut b, h, 200.0, 450.0),
        6.0,
        "raw 6.5 snaps to the Control's step 2"
    );
}

/// A step that does not divide the range (3 over 0...10): the snap counts from the min, and a drag past the max
/// lands on the last multiple inside it, not on the max.
#[test]
fn a_step_that_does_not_divide_the_range_snaps_from_the_min_and_a_drag_past_the_max_clamps_inside() {
    let dial = DIAL.replace("step: 2.0", "step: 3.0");
    let files = vec![RunFile {
        pkg: 0,
        path: "dial/dial.bench".into(),
        bytes: dial.into(),
    }];
    let mut b = LiveBench::open("grip-step.bench", PAGE, &files)
        .expect("composes")
        .expect("holds a workbench");
    let h = handle(&b.show());
    assert_eq!(
        drag_to_size(&mut b, h, 400.0, 440.0),
        3.0,
        "raw 4.4 snaps down to the nearest multiple of 3 from 0"
    );
    let mut b2 = LiveBench::open("grip-step.bench", PAGE, &files)
        .expect("composes")
        .expect("holds a workbench");
    let h2 = handle(&b2.show());
    assert_eq!(
        drag_to_size(&mut b2, h2, 400.0, 2400.0),
        9.0,
        "a drag past the max 10 lands on 9, the last multiple of 3 inside the range"
    );
}

/// A drag past the min clamps to it: raw -2 (the press at 400 px, the move 600 px left of the strip's start)
/// writes the min 0, not a negative number.
#[test]
fn a_drag_past_the_min_writes_the_min() {
    let mut b = open();
    let h = handle(&b.show());
    assert_eq!(drag_to_size(&mut b, h, 400.0, -200.0), 0.0);
}

/// The handle's own `step:` wins over the Control's: the raw 6.5 snaps to 7 by the gesture's step 1, not to 6 by
/// the Control's 2.
#[test]
fn the_grips_own_step_wins_over_the_controls() {
    let dial = DIAL.replace(
        "grip(.length(to: p.size, axis: vec2(1.0, 0.0)))",
        "grip(.length(to: p.size, axis: vec2(1.0, 0.0), step: 1.0))",
    );
    let files = vec![RunFile {
        pkg: 0,
        path: "dial/dial.bench".into(),
        bytes: dial.into(),
    }];
    let mut b = LiveBench::open("grip-step.bench", PAGE, &files)
        .expect("composes")
        .expect("holds a workbench");
    let h = handle(&b.show());
    assert_eq!(drag_to_size(&mut b, h, 200.0, 450.0), 7.0);
}

/// A number Control with no `step` snaps nothing: the raw value still writes, as before.
#[test]
fn a_control_without_a_step_leaves_the_drag_unsnapped() {
    let dial = DIAL.replace(", step: 2.0", "");
    let files = vec![RunFile {
        pkg: 0,
        path: "dial/dial.bench".into(),
        bytes: dial.into(),
    }];
    let mut b = LiveBench::open("grip-step.bench", PAGE, &files)
        .expect("composes")
        .expect("holds a workbench");
    let h = handle(&b.show());
    assert_eq!(drag_to_size(&mut b, h, 200.0, 450.0), 6.5);
}

/// The Grip-step workbench with a translate variant: the dial gains a second number (`tilt`, 1.0 on the page)
/// and the handle's Grip becomes `.translate(x: p.size, y: p.tilt)`, with one `.number` Control per axis —
/// the size one carries `step: 2.0`, the tilt one `tilt_control` (its line as written in the `ui` block).
/// Pressing at 400 px and moving to 650 px gives the raw 6.5 at `size` and the raw 1.0 at `tilt`: 100 px is
/// one unit over the strip's extent, and the press and the move share y.
fn translate_open(tilt_control: &str) -> LiveBench {
    let mut dial = DIAL.to_owned();
    for (from, to) in [
        (
            "size: f64 in 0...10 = 4.0,",
            "size: f64 in 0...10 = 4.0,\n  tilt: f64 in 0...10 = 1.0,",
        ),
        (
            "record State {\n  size: f64,\n}",
            "record State {\n  size: f64,\n  tilt: f64,\n}",
        ),
        ("return State(size: p.size)", "return State(size: p.size, tilt: p.tilt)"),
        (
            "    st.size = p.size\n  }",
            "    st.size = p.size\n    st.tilt = p.tilt\n  }",
        ),
        (
            "on: grip(.length(to: p.size, axis: vec2(1.0, 0.0)))",
            "on: grip(.translate(x: p.size, y: p.tilt))",
        ),
        (
            "  control size = .number(to: (p) => p.size, step: 2.0)",
            "  control size = .number(to: (p) => p.size, step: 2.0)\n  control tilt = .number(to: (p) => p.tilt, step: 2.0)",
        ),
        ("control tilt = .number(to: (p) => p.tilt, step: 2.0)", tilt_control),
    ] {
        dial = replace_one(&dial, from, to);
    }
    let page = replace_one(PAGE, ".size(4.0)", ".size(4.0)\n  .tilt(1.0)");
    LiveBench::open(
        "grip-step.bench",
        &page,
        &[RunFile {
            pkg: 0,
            path: "dial/dial.bench".into(),
            bytes: dial.into(),
        }],
    )
    .expect("composes")
    .expect("holds a workbench")
}

/// A translate Grip has two targets, so one axis's Control `step` must not snap the other: a Control with a
/// step on `size` alone leaves the whole move unsnapped, the tilt Control carrying no step.
#[test]
fn a_translate_grip_is_not_snapped_when_only_one_axis_has_a_stepped_control() {
    let mut b = translate_open("control tilt = .number(to: (p) => p.tilt)");
    let h = handle(&b.show());
    let (size, tilt) = drag_to_pair(&mut b, h, 400.0, 650.0);
    assert_eq!(
        (size, tilt),
        (6.5, 1.0),
        "the raw 6.5 and 1.0 stay: the tilt axis carries no step"
    );
}

/// Two Controls that disagree on the step leave the move unsnapped too: the move carries one step for both
/// targets, so disagreeing steps snap neither.
#[test]
fn a_translate_grip_is_not_snapped_when_the_two_controls_disagree_on_the_step() {
    let mut b = translate_open("control tilt = .number(to: (p) => p.tilt, step: 1.0)");
    let h = handle(&b.show());
    let (size, tilt) = drag_to_pair(&mut b, h, 400.0, 650.0);
    assert_eq!(
        (size, tilt),
        (6.5, 1.0),
        "the raw 6.5 and 1.0 stay: the steps 2 and 1 disagree"
    );
}

/// Two Controls that carry the same step snap the whole move, as one Control on one target snaps: the raw
/// 6.5 and 1.0 snap from the min 0 to the step 2. What must keep working when the one-step rule lands.
#[test]
fn a_translate_grip_snaps_when_both_controls_carry_the_same_step() {
    let mut b = translate_open("control tilt = .number(to: (p) => p.tilt, step: 2.0)");
    let h = handle(&b.show());
    let (size, tilt) = drag_to_pair(&mut b, h, 400.0, 650.0);
    assert_eq!(
        (size, tilt),
        (6.0, 2.0),
        "the raw 6.5 and 1.0 snap from the min 0 to the step 2"
    );
}

fn texts(patches: &[Patch]) -> Vec<&str> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Text { text, .. } | Patch::TextNode { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The page says "This workbench has no sliders." only where there are no sliders *and* no Controls below: a
/// page with Controls and no top-level params shows the Controls form and no such line.
#[test]
fn the_page_does_not_say_no_sliders_when_the_form_below_has_controls() {
    let mut b = open();
    let shown = b.show();
    let said: Vec<&str> = texts(&shown);
    assert!(
        !said.iter().any(|t| t.contains("no sliders")),
        "the Controls form is below: {said:?}"
    );
    assert!(
        said.iter().any(|t| t.contains("Size")),
        "the Control's form is drawn: {said:?}"
    );
}

/// A page with neither sliders nor Controls still says so (the message is not lost, only stopped where Controls
/// answer it). The plots fixture's `ui` block declares no Control.
#[test]
fn a_page_with_no_sliders_and_no_controls_still_says_so() {
    let page =
        include_str!("../fixtures/plots-page/plots-page.bench").replace("(2, stakes.view.marks)", "(2, .controls)");
    let mut b = LiveBench::open(
        "plots-page.bench",
        &page,
        &[RunFile {
            pkg: 0,
            path: "plots/plots.bench".into(),
            bytes: include_str!("../fixtures/plots-page/packages/plots/plots.bench").into(),
        }],
    )
    .expect("composes")
    .expect("holds a workbench");
    let shown = b.show();
    let said: Vec<&str> = texts(&shown);
    assert!(
        said.iter().any(|t| t.contains("no sliders")),
        "nothing answers the empty form: {said:?}"
    );
}
