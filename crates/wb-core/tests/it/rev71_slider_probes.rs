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

/// A params release while a Control's gesture is in flight (a number field's change arrives after the next
/// pointerdown) must not take the Control's base: the Control's own release is then described against the text the
/// editor holds.
#[test]
#[ignore = "rev71 F1: a params release mid-Control gesture takes the Control's control_base"]
fn a_params_release_in_the_middle_of_a_control_gesture_keeps_the_controls_base() {
    let mut live = open(SOURCE);
    let controls = live.show(index_of(&live, "controls"));
    let shown = controls.clone();
    let level = nodes_with(&controls, "type", "range")[0];
    let gain = nodes_with(&shown, "data-slider", "gain")[0];
    let editor = live.in_force();
    // the Control's drag begins
    live.event(&ev(level, event::INPUT, "2"));
    live.tick();
    assert_ne!(live.in_force(), editor);
    // a number field's change lands mid-drag
    let fields = nodes_with(&shown, "aria-label", "Gain");
    live.event(&ev(fields[1], event::CHANGE_VALUE, "1.25"));
    let _ = gain;
    // the Control's release
    let r = live.event(&ev(level, event::CHANGE_VALUE, "2"));
    let c = r.commit.expect("the Control's release commits");
    assert_eq!(
        c.base_hash,
        wb_abi::text_hash(editor.encode_utf16()),
        "the Control's commit must be described against the text the editor holds"
    );
    assert_eq!(apply(&editor, &c), live.in_force());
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

/// A param whose bounds are not number literals has no range the page can read: the slider must not clamp a drag to an
/// invented 0...1.
#[test]
#[ignore = "rev71 F3: a param with no readable range is clamped to an invented 0...1"]
fn a_param_with_non_literal_bounds_is_not_clamped_to_zero_one() {
    let text = SOURCE.replace("in: 0.0...2.0", "in: 0.0...(1.0 + 1.0)");
    let mut live = open(&text);
    let drawn = live.show(index_of(&live, "params"));
    let Some(&gain) = nodes_with(&drawn, "data-slider", "gain").first() else {
        return;
    };
    live.event(&ev(gain, event::INPUT, "1.5"));
    assert!(live.in_force().contains("param(1.5,"), "{}", live.in_force());
}

/// A played param is what the Program's own views read too, not only `step`.
#[test]
#[ignore = "rev71 F4: a played (unwritable) param is not what the Program's views read"]
fn a_played_param_is_read_by_a_view_too() {
    let text = SOURCE.replace("param(0.5, in: 0.0...2.0)", "param(0.25 + 0.25, in: 0.0...2.0)");
    let mut live = open(&text);
    let drawn = live.show(index_of(&live, "params"));
    let gain = nodes_with(&drawn, "data-slider", "gain")[0];
    live.event(&ev(gain, event::INPUT, "1.5"));
    let readout = live.show(index_of(&live, "readout"));
    let shown = readout
        .iter()
        .any(|p| matches!(p, Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains("gain 1.50")));
    assert!(shown, "{readout:?}");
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
