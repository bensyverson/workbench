//! `[control.to]` end to end on a single Program's page: a Control declared with `to: (p) => p.n`
//! is read by `Live` with its target, previews the literal by a rebuild while a slider moves and
//! commits one text edit at the release. A lens of its own, with no Event input for the Control.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use view { Node, View, el, text }

record State { n: int }
pub builder Dev { n: f64 in 0...4 = 1.0, size: int in 1...9 = 3 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(n: 0) }
  fn step(st: inout State, p: Dev) {}
}
pub let dev = Dev().n(1.0).size(3)

pub ui Dev {
  /// Gain
  control gain = .number(to: (p) => p.n, step: 0.25)
  /// Readout
  /// The Program's gain.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("gain {p.n:.2}")]) }
}
"#;

fn open() -> Live {
    Live::open("dev.bench", SOURCE).expect("opens").expect("has views")
}

fn ev(node: u32, kind: u32, value: &str) -> Event {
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
        value: value.to_owned(),
        under: vec![],
    }
}

fn index_of(live: &Live, name: &str) -> usize {
    live.views().iter().position(|v| v.name == name).expect(name)
}

fn range_node(patches: &[Patch]) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name, value } if name == "type" && value == "range" => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no range input: {patches:?}"))
}

#[test]
fn a_control_with_to_is_drawn_as_a_slider_over_its_targets_range() {
    let mut live = open();
    let shown = live.show(index_of(&live, "controls"));
    range_node(&shown);
    let attr = |n: &str| {
        shown.iter().find_map(|p| match p {
            Patch::Attr { name, value, .. } if name == n => Some(value.clone()),
            _ => None,
        })
    };
    assert_eq!(attr("max").as_deref(), Some("4"), "n is f64 in 0...4: {shown:?}");
}

#[test]
fn a_control_with_to_previews_the_literal_and_commits_one_edit_to_it() {
    let mut live = open();
    let base = live.in_force();
    assert!(base.contains(".n(1.0)"), "{base}");
    let shown = live.show(index_of(&live, "controls"));
    let range = range_node(&shown);
    // a drag in flight previews by a rebuild and writes nothing
    let r = live.event(&ev(range, event::INPUT, "2.5"));
    assert!(r.commit.is_none(), "a preview writes no text");
    live.tick();
    assert!(live.in_force().contains(".n(2.5)"), "{}", live.in_force());
    // the release writes the literal once, as one edit of the text
    let r = live.event(&ev(range, event::CHANGE_VALUE, "2.5"));
    let commit = r.commit.expect("the release commits");
    let written = String::from_utf16(&commit.text).unwrap();
    assert_eq!(written, "2.5", "the edit is the literal the Control names");
    assert!(live.tick().commit.is_none(), "one commit, however many previews");
    let back = live.show(index_of(&live, "readout"));
    assert!(
        back.iter().any(
            |p| matches!(p, Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains("gain 2.50"))
        ),
        "{back:?}"
    );
}

fn range_value(patches: &[Patch]) -> String {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Prop { name, value, .. } if name == "value" => Some(value.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no value shown: {patches:?}"))
}

#[test]
fn a_control_with_to_first_shows_the_targets_literal() {
    let mut live = open();
    let shown = live.show(index_of(&live, "controls"));
    assert_eq!(range_value(&shown), "1", "the literal is .n(1.0)");
}

#[test]
fn a_control_with_to_follows_the_literal_after_a_commit_and_an_undo() {
    let mut live = open();
    let shown = live.show(index_of(&live, "controls"));
    let range = range_node(&shown);
    live.event(&ev(range, event::INPUT, "2.5"));
    live.tick();
    let r = live.event(&ev(range, event::CHANGE_VALUE, "2.5"));
    assert!(r.commit.is_some());
    assert_eq!(range_value(&live.show(index_of(&live, "controls"))), "2.5");
    // the editor's undo: the text before, taken in place
    live.retext(SOURCE).expect("taken in place");
    let back = live.show(index_of(&live, "controls"));
    assert_eq!(
        range_value(&back),
        "1",
        "the Control shows the restored literal: {back:?}"
    );
}

fn after(live: &Live) -> String {
    format!("{:?}", live.status())
}

#[test]
fn a_drag_of_a_control_is_one_input_in_the_status_count_and_its_landing_adds_none() {
    let mut live = open();
    let range = range_node(&live.show(index_of(&live, "controls")));
    assert!(after(&live).contains("count: 0"), "{}", after(&live));
    for v in ["1.5", "2.0", "2.5", "3.0"] {
        live.event(&ev(range, event::INPUT, v));
        live.tick();
    }
    assert!(
        after(&live).contains("count: 0"),
        "previews are no input: {}",
        after(&live)
    );
    live.event(&ev(range, event::CHANGE_VALUE, "3.0"));
    live.tick();
    assert!(
        after(&live).contains("count: 1"),
        "the release is the one input: {}",
        after(&live)
    );
    // the editor takes the commit as an edit: the text the run already holds is no new input
    let text = live.in_force().to_owned();
    live.retext(&text).expect("lands");
    assert!(after(&live).contains("count: 1"), "{}", after(&live));
    // a typed edit is an input
    live.retext(&text.replace(".size(3)", ".size(4)")).expect("lands");
    assert!(after(&live).contains("count: 2"), "{}", after(&live));
}

/// A Grip on the Control's target snaps as the Control's slider would (leaf GwDf1a): the raw 1.248 commits as
/// 1.25, the step's multiple, not the pointer's number.
#[test]
fn a_grip_on_a_controls_target_snaps_to_the_controls_step() {
    let source = SOURCE
        .replace(
            "use view { Node, View, el, text }",
            "use view { Node, View, Extent, el, text, grip }",
        )
        .replace(
            "pub let dev = Dev().n(1.0).size(3)",
            "pub let dev = Dev().n(1.0).size(3)\n\nframe dial: 2",
        )
        .replace(
            "  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text(\"gain {p.n:.2}\")]) }\n}",
            "  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text(\"gain {p.n:.2}\")]) }\n\n  frame dial(st: State, p: Dev) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(4.0, 1.0)) }\n\n  /// Dial\n  /// The handle to drag; a release writes the gain into the file.\n  fn dial(st: State, p: Dev, v: View) -> Node @ dial {\n    return el(.svg, .(), [el(.circle, .(at: vec2(p.n, 0.5), r: 0.1, fill: .ink(of: .good), on: grip(.length(to: p.n, axis: vec2(1.0, 0.0)))), [])])\n  }\n}",
        );
    let mut live = Live::open("dev.bench", &source).expect("opens").expect("has views");
    let shown = live.show(index_of(&live, "dial"));
    let handle = shown
        .iter()
        .find_map(|p| match p {
            Patch::Listen { id, event: e } if *e == event::POINTER_DOWN => Some(*id),
            _ => None,
        })
        .expect("the dial's handle");
    let pointer = |kind: u32, at: f32| Event {
        node: handle,
        target: handle,
        kind,
        mods: 0,
        pointer: 1,
        x: at,
        y: 500.0,
        box_w: 1000.0,
        box_h: 1000.0,
        value: String::new(),
        under: vec![],
    };
    // the extent is 0...4 over the 1000 px box, so 250 px is one unit: the press at 250 and the move to 312
    // give the raw 1.248 from the 1.0 the file holds
    let base = live.in_force();
    live.event(&pointer(event::POINTER_DOWN, 250.0));
    live.event(&pointer(event::POINTER_MOVE, 312.0));
    live.tick();
    let up = live.event(&pointer(event::POINTER_UP, 312.0));
    let commit = up.commit.expect("a release commits");
    let units: Vec<u16> = base.encode_utf16().collect();
    let mut after_units = units[..commit.start as usize].to_vec();
    after_units.extend_from_slice(&commit.text);
    after_units.extend_from_slice(&units[(commit.start + commit.del) as usize..]);
    let after = String::from_utf16(&after_units).expect("text");
    assert!(
        after.contains(".n(1.25)"),
        "the raw 1.248 snaps to the Control's step 0.25: {after}"
    );
}
