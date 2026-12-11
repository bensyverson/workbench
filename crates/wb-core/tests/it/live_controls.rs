//! The generated controls view among the live entries, a panel's `bind` slider over its target's range, and a Control's
//! or a bind's preview dropped on a view change (leaf p8UBsO, 9JSkO1). A fixture of its own: a number Control, a
//! toggle, a bound param and a readout of the state, no workbench's.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use view { Node, Box, View, el, text, col, slider, bind }

record Level { value: f64 in 0...8 = 2.0 }
record Mute { value: bool }
record Pads { fire: bool, jump: bool }
record State { v: f64, muted: bool, fire: bool }
pub builder Dev { n: f64 in -2...4 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(v: 0.0, muted: false, fire: false) }
  fn step(st: inout State, p: Dev, level: [Level max 4], mute: [Mute max 4], pads: [Pads max 4]) {
    for q in pads { st.fire = q.fire }
    for l in level { st.v = l.value }
    for m in mute { st.muted = m.value }
  }
}
pub let dev = Dev().n(0.5)

pub ui Dev {
  control level = .number(step: 0.5)
  control mute = .toggle()
  control pads = .buttons()
  /// Readout
  /// The last level played.
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("level {st.v:.1} n {p.n:.2} muted {st.muted} fire {st.fire}")]) }
  /// Tune
  /// A slider over n.
  fn tune(st: State, p: Dev, v: View) -> Box { return col(.(pad: 4.0), [slider(.(on: bind(p.n)))]) }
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

/// The node of the first element made with `attr` set to `value`.
fn node_with(patches: &[Patch], attr: &str, value: &str) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::Attr { id, name, value: v } if name == attr && v == value => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no node with {attr}={value}: {patches:?}"))
}

fn has_text(patches: &[Patch], what: &str) -> bool {
    patches
        .iter()
        .any(|p| matches!(p, Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains(what)))
}

#[test]
fn the_chooser_offers_the_generated_controls_view_after_the_others_when_a_control_can_be_drawn() {
    let live = open();
    let names: Vec<(&str, bool)> = live.views().iter().map(|v| (v.name.as_str(), v.generated)).collect();
    assert_eq!(
        names,
        [("readout", false), ("tune", false), ("controls", true)],
        "the declared entries, then the kit's own"
    );
    assert_eq!(live.views()[2].label, "Controls");
}

#[test]
fn a_language_with_only_a_record_control_or_none_offers_no_controls_view() {
    let lens = include_str!("../../../../examples/lens-bench-live/lens.bench");
    let live = Live::open("lens.bench", lens).expect("opens").expect("views");
    assert!(
        live.views().iter().all(|v| !v.generated),
        "a record Control has no form to draw"
    );
}

#[test]
fn the_controls_view_draws_a_form_for_each_control_from_its_declaration() {
    let mut live = open();
    let patches = live.show(index_of(&live, "controls"));
    // a slider over the declared range, a checkbox for the toggle
    node_with(&patches, "type", "range");
    assert!(
        patches
            .iter()
            .any(|p| matches!(p, Patch::Attr { name, value, .. } if name == "max" && value == "8")),
        "{patches:?}"
    );
    node_with(&patches, "type", "checkbox");
}

#[test]
fn a_slider_of_the_controls_view_previews_then_commits_and_the_run_takes_each_record() {
    let mut live = open();
    let controls = index_of(&live, "controls");
    let shown = live.show(controls);
    let range = node_with(&shown, "type", "range");
    let r = live.event(&ev(range, event::INPUT, "6"));
    assert!(r.commit.is_none(), "a Control with no target writes no text");
    live.event(&ev(range, event::CHANGE_VALUE, "6"));
    // the readout shows the run took it
    let back = live.show(index_of(&live, "readout"));
    assert!(has_text(&back, "level 6.0"), "{back:?}");
}

#[test]
fn a_checkbox_of_the_controls_view_plays_its_toggle() {
    let mut live = open();
    let shown = live.show(index_of(&live, "controls"));
    let check = node_with(&shown, "type", "checkbox");
    live.event(&ev(check, event::CHANGE_VALUE, "true"));
    let back = live.show(index_of(&live, "readout"));
    assert!(has_text(&back, "muted true"), "{back:?}");
}

/// The panel's slider among everything every view drew (the generated controls view has a slider too).
fn bind_slider(live: &Live, drawn: &[Patch]) -> u32 {
    node_with(&crate::live::of_view(drawn, index_of(live, "tune")), "type", "range")
}

/// What the page draws for the panel once it has sized and measured (the slider has no text to measure).
fn tuned(live: &mut Live) -> Vec<Patch> {
    let mut out = live.show(index_of(live, "tune"));
    out.extend(live.resize(300.0, 100.0));
    while let Some(wb_abi::Request::Measure { bytes, .. }) = live.take_request() {
        let job = wb_abi::MeasureJob::decode(&bytes).expect("a job");
        let answer = wb_abi::MeasureAnswer {
            job: job.job,
            widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 6.0).collect(),
        };
        out.extend(live.measured(&answer.encode()).expect("readable"));
    }
    out
}

#[test]
fn a_bind_slider_takes_its_range_and_value_from_its_target() {
    let mut live = open();
    let drawn = tuned(&mut live);
    let range = bind_slider(&live, &drawn);
    let attr = |name: &str| {
        drawn.iter().rev().find_map(|p| match p {
            Patch::Attr { id, name: n, value } if *id == range && n == name => Some(value.clone()),
            _ => None,
        })
    };
    assert_eq!(attr("min").as_deref(), Some("-2"), "{drawn:?}");
    assert_eq!(attr("max").as_deref(), Some("4"), "n is f64 in -2...4");
    let value = drawn.iter().rev().find_map(|p| match p {
        Patch::Prop { id, name, value } if *id == range && name == "value" => Some(value.as_str()),
        _ => None,
    });
    assert_eq!(value, Some("0.5"), "the literal the text holds");
}

#[test]
fn a_view_change_takes_a_bind_preview_back_through_the_log() {
    let mut live = open();
    let drawn = tuned(&mut live);
    let range = bind_slider(&live, &drawn);
    let before = live.in_force();
    live.event(&ev(range, event::INPUT, "3.5"));
    assert_ne!(live.in_force(), before, "the preview is in force");
    // the person picks another entry before the commit
    let back = live.show(index_of(&live, "readout"));
    assert_eq!(
        live.in_force(),
        before,
        "the preview is taken back, not left in the run"
    );
    assert!(
        has_text(&back, "n 0.50"),
        "the entry shows the text the person began on: {back:?}"
    );
    assert!(live.tick().commit.is_none(), "no stale preview is applied later");
}

/// The node of the button `text` names, in what a show made.
fn button(patches: &[Patch], text: &str) -> u32 {
    patches
        .iter()
        .find_map(|p| match p {
            Patch::TextNode { parent, text: t, .. } if t == text => Some(*parent),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no button {text}: {patches:?}"))
}

#[test]
fn a_button_held_when_the_view_changes_is_let_go_first_so_the_run_is_not_left_pressed() {
    let mut live = open();
    let shown = live.show(index_of(&live, "controls"));
    let fire = button(&shown, "Pads");
    live.event(&ev(fire, event::POINTER_DOWN, ""));
    // the pointer is still down when the person picks another entry: its release will never reach the view
    let back = live.show(index_of(&live, "readout"));
    assert!(
        has_text(&back, "fire false"),
        "the press was released with the view: {back:?}"
    );
}

#[test]
fn a_button_pressed_and_released_on_the_controls_view_leaves_the_run_released() {
    let mut live = open();
    let shown = live.show(index_of(&live, "controls"));
    let fire = button(&shown, "Pads");
    live.event(&ev(fire, event::POINTER_DOWN, ""));
    live.event(&ev(fire, event::POINTER_UP, ""));
    let back = live.show(index_of(&live, "readout"));
    assert!(has_text(&back, "fire false"), "{back:?}");
}

#[test]
fn a_bind_slider_given_a_value_past_its_range_never_writes_one_past_the_param_range() {
    for given in ["99", "-99", "4", "-2", "4.0001", "nan", "inf"] {
        let mut live = open();
        let drawn = tuned(&mut live);
        let range = bind_slider(&live, &drawn);
        live.event(&ev(range, event::INPUT, given));
        live.tick();
        let text = live.in_force();
        let n: f64 = text
            .split(".n(")
            .nth(1)
            .and_then(|t| t.split(')').next())
            .and_then(|t| t.trim().parse().ok())
            .unwrap_or_else(|| panic!("no n in {text}"));
        assert!((-2.0..=4.0).contains(&n), "{given} wrote {n}");
    }
}

#[test]
fn a_declared_view_named_like_the_generated_form_keeps_its_name_and_the_form_takes_one_no_declaration_can() {
    let src = SOURCE.replace("fn readout(", "fn controls(");
    let live = Live::open("dev.bench", &src).expect("opens").expect("has views");
    let names: Vec<&str> = live.views().iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names.iter().filter(|n| **n == "controls").count(), 1, "{names:?}");
    let generated = live.views().iter().find(|v| v.generated).expect("the form");
    assert_ne!(generated.name, "controls");
    assert!(
        !generated.name.chars().all(|c| c.is_alphanumeric() || c == '_'),
        "not an identifier: {}",
        generated.name
    );
}

/// A view's range input played by a Control takes its range from the Control's record, as the generated form's
/// slider and a panel's play slider do (`[gesture.range]`, `[control.record]`): a range starting below zero must
/// not fall back to the browser's 0 to 100, which draws its thumb at the left for a value of 0.
const PLAYED_SOURCE: &str = r#"bench 1
use view { Node, View, el, play }

record Bright { value: int in -100...100 = 0 }
record State { bright: int = 0 }
pub builder Photo {}
pub language Photo {
  fn clock(p: Photo) -> Clock { return .demand }
  fn init(p: Photo) -> State { return State(bright: 0) }
  fn step(st: inout State, p: Photo, brightness: [Bright last 1]) {
    for q in brightness { st.bright = q.value }
  }
}
pub let photo = Photo()

pub ui Photo {
  control brightness = .number(shows: (st) => st.bright)
  /// Studio
  fn studio(st: State, p: Photo, v: View) -> Node {
    return el(.input, .(kind: .range, on: play(brightness, st.bright)), [])
  }
}
"#;

#[test]
fn a_played_range_input_takes_its_range_and_step_from_its_control_record() {
    let mut live = Live::open("photo.bench", PLAYED_SOURCE)
        .expect("opens")
        .expect("has views");
    let drawn = live.show(index_of(&live, "studio"));
    let range = node_with(&drawn, "type", "range");
    let attr = |name: &str| {
        drawn.iter().rev().find_map(|p| match p {
            Patch::Attr { id, name: n, value } if *id == range && n == name => Some(value.clone()),
            _ => None,
        })
    };
    assert_eq!(attr("min").as_deref(), Some("-100"), "{drawn:?}");
    assert_eq!(
        attr("max").as_deref(),
        Some("100"),
        "the Control's record is int in -100...100"
    );
    assert_eq!(attr("step").as_deref(), Some("1"), "an int value steps whole");
    let value = drawn.iter().rev().find_map(|p| match p {
        Patch::Prop { id, name, value } if *id == range && name == "value" => Some(value.as_str()),
        _ => None,
    });
    assert_eq!(
        value,
        Some("0"),
        "the state's value the Control shows still rides on the input"
    );
}

#[test]
fn views_past_the_most_a_page_holds_are_cut_and_a_finding_says_so() {
    let extra: String = (0..70)
        .map(|i| format!("  /// V{i}\n  fn v{i}(st: State, p: Dev, v: View) -> Node {{ return el(.div, .(), [text(\"{i}\")]) }}\n"))
        .collect();
    let src = SOURCE.replacen("pub ui Dev {\n", &format!("pub ui Dev {{\n{extra}"), 1);
    let live = Live::open("dev.bench", &src).expect("opens").expect("has views");
    assert_eq!(live.views().len(), wb_core::page::MAX_VIEWS);
    assert!(
        live.findings().iter().any(|d| d.code == wb_core::live::TOO_MANY_VIEWS),
        "{:?}",
        live.findings().iter().map(|d| &d.code).collect::<Vec<_>>()
    );
    // a file within the limit has no such finding
    let few = Live::open("dev.bench", SOURCE).expect("opens").expect("has views");
    assert!(few.findings().iter().all(|d| d.code != wb_core::live::TOO_MANY_VIEWS));
}
