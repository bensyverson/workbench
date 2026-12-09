//! Probes of the params view of a Program's page (review of 82a8d4f8, rev71).

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use view { Node, View, el, text }

record State { v: f64 }
pub builder Dev { n: f64 in 0...4 = 1.0 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev) { st.v = gain.value }
}

let gain = param(0.5, in: 0.0...2.0)
let cutoff = param(1000.0, in: 20.0...20000.0, curve: .log)
let count = param(3, in: 1...9)
pub let dev = Dev().n(1.0)

pub ui Dev {
  /// Level
  control level = .number(to: (p) => p.n, step: 0.25)
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("st {st.v:.2} gain {gain.value:.2} cutoff {cutoff.value:.0} count {count.value}")]) }
}
"#;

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

fn open(text: &str) -> Live {
    Live::open("dev.bench", text).expect("opens").expect("has views")
}

fn index_of(live: &Live, name: &str) -> usize {
    live.views().iter().position(|v| v.name == name).expect(name)
}

fn nodes_with(patches: &[Patch], attr: &str, value: &str) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value: v } if name == attr && v == value => Some(*id),
            _ => None,
        })
        .collect()
}

fn attr_of(patches: &[Patch], id: u32, name: &str) -> Option<String> {
    patches.iter().rev().find_map(|p| match p {
        Patch::Attr { id: i, name: n, value } if *i == id && n == name => Some(value.clone()),
        _ => None,
    })
}

fn apply(text: &str, c: &wb_abi::Commit) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (s, d) = (c.start as usize, c.del as usize);
    let mut after = units[..s].to_vec();
    after.extend(&c.text);
    after.extend(&units[s + d..]);
    String::from_utf16(&after).unwrap()
}

/// A number field typed "NaN" must not write a literal into the text.
#[test]
fn a_typed_nan_writes_nothing() {
    let mut live = open(SOURCE);
    let drawn = live.show(index_of(&live, "params"));
    let field = nodes_with(&drawn, "aria-label", "Gain")[1];
    let before = live.in_force();
    let r = live.event(&ev(field, event::CHANGE_VALUE, "NaN"));
    assert_eq!(live.in_force(), before);
    assert!(r.commit.is_none(), "{:?}", r.commit);
}

/// A log slider's ends land on the range's ends, and the integer slider writes an integer literal.
#[test]
fn log_ends_and_int_round_trip() {
    let mut live = open(SOURCE);
    let drawn = live.show(index_of(&live, "params"));
    let cutoff = nodes_with(&drawn, "data-slider", "cutoff")[0];
    let max = attr_of(&drawn, cutoff, "max").unwrap();
    let min = attr_of(&drawn, cutoff, "min").unwrap();
    live.event(&ev(cutoff, event::INPUT, &max));
    assert!(
        live.in_force().contains("param(20000.0, in: 20.0...20000.0"),
        "{}",
        live.in_force()
    );
    live.event(&ev(cutoff, event::INPUT, &min));
    assert!(
        live.in_force().contains("param(20.0, in: 20.0...20000.0"),
        "{}",
        live.in_force()
    );
    let count = nodes_with(&drawn, "data-slider", "count")[0];
    live.event(&ev(count, event::INPUT, "9"));
    assert!(live.in_force().contains("param(9, in: 1...9"), "{}", live.in_force());
    live.event(&ev(count, event::INPUT, "12"));
    assert!(live.in_force().contains("param(9, in: 1...9"), "{}", live.in_force());
}

/// One gesture owns the text at a time. A params release in the middle of a Control's gesture ends the Control's first:
/// the one commit the event makes carries both edits, described against the text the editor holds, and the Control's own
/// release after it is no second edit.
#[test]
fn a_params_release_in_the_middle_of_a_control_gesture_keeps_the_controls_base() {
    let mut live = open(SOURCE);
    let controls = live.show(index_of(&live, "controls"));
    let level = nodes_with(&controls, "type", "range")[0];
    let editor = live.in_force();
    // the Control's drag begins
    live.event(&ev(level, event::INPUT, "2"));
    live.tick();
    assert_ne!(live.in_force(), editor);
    // a number field's change lands mid-drag
    let fields = nodes_with(&controls, "aria-label", "Gain");
    let r = live.event(&ev(fields[1], event::CHANGE_VALUE, "1.25"));
    let c = r.commit.expect("the params release commits");
    assert_eq!(c.base_hash, wb_abi::text_hash(editor.encode_utf16()));
    let held = apply(&editor, &c);
    assert_eq!(held, live.in_force());
    assert!(held.contains("1.25") && held.contains(".n(2"), "{held}");
    // the Control's release: its value is in the text already
    let r = live.event(&ev(level, event::CHANGE_VALUE, "2"));
    assert!(r.commit.is_none(), "{:?}", r.commit);
    assert_eq!(live.in_force(), held);
}

/// The Control's gesture ends first when a param slider moves mid-drag (not a release): its preview is committed as its
/// own edit, against the editor's text; then the slider's release is described against the text that edit left.
#[test]
fn a_slider_drag_in_the_middle_of_a_control_gesture_ends_the_controls_first() {
    let mut live = open(SOURCE);
    let controls = live.show(index_of(&live, "controls"));
    let level = nodes_with(&controls, "type", "range")[0];
    let gain = nodes_with(&controls, "data-slider", "gain")[0];
    let editor = live.in_force();
    live.event(&ev(level, event::INPUT, "2"));
    live.tick();
    let with_control = live.in_force();
    let r = live.event(&ev(gain, event::INPUT, "1.5"));
    let c = r.commit.expect("the Control's gesture ends with its own edit");
    assert_eq!(c.base_hash, wb_abi::text_hash(editor.encode_utf16()));
    assert_eq!(apply(&editor, &c), with_control);
    let r = live.event(&ev(gain, event::CHANGE_VALUE, "1.5"));
    let c = r.commit.expect("the slider's release commits");
    assert_eq!(c.base_hash, wb_abi::text_hash(with_control.encode_utf16()));
    assert_eq!(apply(&with_control, &c), live.in_force());
}

/// The reverse order: a Control that begins while a slider drags ends the slider's gesture first.
#[test]
fn a_control_gesture_in_the_middle_of_a_slider_drag_ends_the_sliders_first() {
    let mut live = open(SOURCE);
    let controls = live.show(index_of(&live, "controls"));
    let level = nodes_with(&controls, "type", "range")[0];
    let gain = nodes_with(&controls, "data-slider", "gain")[0];
    let editor = live.in_force();
    let r = live.event(&ev(gain, event::INPUT, "1.5"));
    assert!(r.commit.is_none());
    let with_slider = live.in_force();
    assert_ne!(with_slider, editor);
    live.event(&ev(level, event::INPUT, "2"));
    let r = live.tick();
    let c = r.commit.expect("the slider's gesture ends with its own edit");
    assert_eq!(c.base_hash, wb_abi::text_hash(editor.encode_utf16()));
    assert_eq!(apply(&editor, &c), with_slider);
    let before_release = live.in_force();
    let r = live.event(&ev(level, event::CHANGE_VALUE, "2"));
    let c = r.commit.expect("the Control's release commits");
    assert_eq!(c.base_hash, wb_abi::text_hash(with_slider.encode_utf16()));
    assert_eq!(apply(&with_slider, &c), live.in_force());
    assert_ne!(before_release, with_slider);
}

/// A Control released on the value the text already holds is no edit (no empty undo step).
#[test]
fn a_control_released_on_the_held_value_commits_nothing() {
    let mut live = open(SOURCE);
    let controls = live.show(index_of(&live, "controls"));
    let level = nodes_with(&controls, "type", "range")[0];
    let r = live.event(&ev(level, event::CHANGE_VALUE, "1"));
    assert!(r.commit.is_none(), "{:?}", r.commit);
    live.event(&ev(level, event::INPUT, "2"));
    live.tick();
    live.event(&ev(level, event::INPUT, "1"));
    live.tick();
    let r = live.event(&ev(level, event::CHANGE_VALUE, "1"));
    assert!(r.commit.is_none(), "{:?}", r.commit);
}

/// A param whose default is not a literal cannot be written: its slider plays into the run, and a release commits nothing.
#[test]
fn a_param_with_an_unwritable_literal_plays_and_commits_nothing() {
    let text = SOURCE.replace("param(0.5, in: 0.0...2.0)", "param(0.25 + 0.25, in: 0.0...2.0)");
    let mut live = open(&text);
    let drawn = live.show(index_of(&live, "params"));
    let gain = nodes_with(&drawn, "data-slider", "gain")[0];
    let before = live.in_force();
    live.event(&ev(gain, event::INPUT, "1.5"));
    let r = live.event(&ev(gain, event::CHANGE_VALUE, "1.5"));
    assert_eq!(live.in_force(), before);
    assert!(r.commit.is_none());
    let readout = live.show(index_of(&live, "readout"));
    let shown = readout
        .iter()
        .any(|p| matches!(p, Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains("st 1.50")));
    assert!(shown, "the run took the played value: {readout:?}");
}

/// A retext that moves a range brings the row's elements and the drag's clamp to it; one that changes a name or doc is
/// refused (the session then starts a new run), never leaving stale rows.
#[test]
fn a_retext_follows_a_range_and_refuses_other_changes() {
    let mut live = open(SOURCE);
    let drawn = live.show(index_of(&live, "params"));
    let gain = nodes_with(&drawn, "data-slider", "gain")[0];
    let text = SOURCE.replace("in: 0.0...2.0", "in: 0.0...3.0");
    let patches = live.retext(&text).expect("a range edit is taken in place");
    assert_eq!(attr_of(&patches, gain, "max").as_deref(), Some("3"), "{patches:?}");
    live.event(&ev(gain, event::INPUT, "2.5"));
    assert!(
        live.in_force().contains("param(2.5, in: 0.0...3.0"),
        "{}",
        live.in_force()
    );
    let mut live = open(SOURCE);
    live.show(index_of(&live, "params"));
    for changed in [
        SOURCE.replace("let gain = param", "/// Loud\nlet gain = param"),
        SOURCE.replace("curve: .log", "curve: .linear"),
        SOURCE.replace(
            "let count = param(3, in: 1...9)",
            "let count = param(3.0, in: 1.0...9.0)",
        ),
    ] {
        assert!(live.retext(&changed).is_err(), "{changed}");
    }
}

/// A param whose bounds are not number literals has no range the page can read: its row is the number field alone (no
/// range input to clamp a drag to an invented 0...1), the tooltip says why, and a typed value is written as it is.
#[test]
fn a_param_with_non_literal_bounds_draws_the_field_alone_and_is_not_clamped() {
    let text = SOURCE.replace("in: 0.0...2.0", "in: 0.0...(1.0 + 1.0)");
    let mut live = open(&text);
    let drawn = live.show(index_of(&live, "params"));
    assert!(nodes_with(&drawn, "data-slider", "gain").is_empty(), "no range input");
    let fields = nodes_with(&drawn, "aria-label", "Gain");
    assert_eq!(fields.len(), 1, "the number field alone");
    let tip = attr_of(&drawn, fields[0], "title").expect("the field says why there is no slider");
    assert!(tip.contains("range"), "{tip}");
    assert_eq!(attr_of(&drawn, fields[0], "max"), None);
    live.event(&ev(fields[0], event::CHANGE_VALUE, "7.5"));
    assert!(live.in_force().contains("param(7.5,"), "{}", live.in_force());
    // the params with a readable range still draw both
    let mut live = open(SOURCE);
    let drawn = live.show(index_of(&live, "params"));
    assert_eq!(nodes_with(&drawn, "data-slider", "gain").len(), 1);
    assert_eq!(nodes_with(&drawn, "aria-label", "Gain").len(), 2);
}

/// A retext that makes a range readable or unreadable changes the row's shape, so it is refused (a new run draws it).
#[test]
fn a_retext_that_changes_whether_a_range_is_readable_is_refused() {
    let mut live = open(SOURCE);
    live.show(index_of(&live, "params"));
    assert!(
        live.retext(&SOURCE.replace("in: 0.0...2.0", "in: 0.0...(1.0 + 1.0)"))
            .is_err()
    );
}

/// A played param (one whose literal cannot be written) reaches the run and the Program's own views: the views read the
/// run's set params, so they show the played value, not the build's (`[param.slider]`).
#[test]
fn a_played_param_reaches_the_run_and_the_views() {
    let text = SOURCE.replace("param(0.5, in: 0.0...2.0)", "param(0.25 + 0.25, in: 0.0...2.0)");
    let mut live = open(&text);
    let drawn = live.show(index_of(&live, "params"));
    let gain = nodes_with(&drawn, "data-slider", "gain")[0];
    live.event(&ev(gain, event::INPUT, "1.5"));
    let readout = live.show(index_of(&live, "readout"));
    let says = |want: &str| {
        readout
            .iter()
            .any(|p| matches!(p, Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains(want)))
    };
    assert!(says("st 1.50"), "the run took the played value: {readout:?}");
    assert!(says("gain 1.50"), "the views read what the run reads: {readout:?}");
}

/// A view that reads a played param and no state is drawn again when the param is played (the key of a draw holds the
/// params set), and is not when nothing moved since.
#[test]
fn a_view_reading_only_a_played_param_is_drawn_again_when_it_is_played_and_not_when_it_is_not() {
    let text = SOURCE
        .replace("param(0.5, in: 0.0...2.0)", "param(0.25 + 0.25, in: 0.0...2.0)")
        .replace(
            "  fn readout",
            "  fn face(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text(\"only {gain.value:.2}\")]) }\n  fn readout",
        );
    let mut live = open(&text);
    let params = live.show(index_of(&live, "params"));
    let face = index_of(&live, "face");
    let gain = nodes_with(&params, "data-slider", "gain")[0];
    let first = live.event(&ev(gain, event::INPUT, "1.0")).patches;
    assert!(says(&first, "only 1.00"), "the played value is drawn: {first:?}");
    let drawn = live.draws()[face];
    let again = live.event(&ev(gain, event::INPUT, "1.0")).patches;
    assert!(!says(&again, "only"), "the same set again: skipped {again:?}");
    assert_eq!(live.draws()[face], drawn);
    let moved = live.event(&ev(gain, event::INPUT, "1.5")).patches;
    assert!(says(&moved, "only 1.50"), "the new value is drawn: {moved:?}");
    assert_eq!(live.draws()[face], drawn + 1);
}

fn says(patches: &[Patch], want: &str) -> bool {
    patches
        .iter()
        .any(|p| matches!(p, Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains(want)))
}

/// A drag whose rebuild is refused after an earlier preview was put in force: the release commits that last good preview
/// (as the workbench page's does), so the editor holds what the run is on.
#[test]
fn a_release_whose_rebuild_is_refused_after_earlier_previews_commits_the_last_good_one() {
    let text = SOURCE.replace(
        "pub let dev",
        "let ratio: int = 10 / (count.value - 5)
pub let dev",
    );
    let mut live = open(&text);
    let drawn = live.show(index_of(&live, "params"));
    let count = nodes_with(&drawn, "data-slider", "count")[0];
    let editor = live.in_force();
    live.event(&ev(count, event::INPUT, "4"));
    assert_ne!(live.in_force(), editor, "the first preview is in force");
    live.event(&ev(count, event::INPUT, "5"));
    let r = live.event(&ev(count, event::CHANGE_VALUE, "5"));
    let c = r.commit.expect("the last good preview is committed");
    assert_eq!(apply(&editor, &c), live.in_force());
    assert!(live.in_force().contains("param(4,"));
}

/// Typing the value a param already holds changes no text: it must not commit an empty edit (an empty undo step).
#[test]
fn typing_the_held_value_commits_nothing() {
    let mut live = open(SOURCE);
    let drawn = live.show(index_of(&live, "params"));
    let field = nodes_with(&drawn, "aria-label", "Gain")[1];
    let r = live.event(&ev(field, event::CHANGE_VALUE, "0.5"));
    assert!(r.commit.is_none(), "{:?}", r.commit);
}
