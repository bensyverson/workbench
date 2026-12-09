//! A top-level param is a slider on a single Program's page, as on a workbench's (`[param.slider]`, leaf 9qVy8A): a
//! generated `params` view beside the others, one row for each `let <name> = param(...)`, whose drag writes the literal
//! into the text and whose release is the one edit. A fixture of its own: a counter-less Program with two params (one
//! a log slider with a unit and a doc), and one with none.

use wb_abi::schema::event;
use wb_abi::{Event, Patch};
use wb_core::live::Live;

const SOURCE: &str = r#"bench 1
use view { Node, View, el, text }

record State { v: f64 }
pub builder Dev { n: f64 in -2...4 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev) { st.v = gain.value }
}

/// Gain
/// How loud.
let gain = param(0.5, in: 0.0...2.0, unit: "x")
let cutoff = param(1000.0, in: 20.0...20000.0, curve: .log)
pub let dev = Dev().n(0.5)

pub ui Dev {
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("gain {gain.value:.2} cutoff {cutoff.value:.0}")]) }
}
"#;

const NO_PARAMS: &str = r#"bench 1
use view { Node, View, el, text }

record State { v: f64 }
pub builder Dev { n: f64 in -2...4 = 0.5 }
pub language Dev {
  fn clock(p: Dev) -> Clock { return .demand }
  fn init(p: Dev) -> State { return State(v: 0.0) }
  fn step(st: inout State, p: Dev) { st.v = 1.0 }
}
pub let dev = Dev().n(0.5)

pub ui Dev {
  fn readout(st: State, p: Dev, v: View) -> Node { return el(.div, .(), [text("v {st.v:.1}")]) }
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

fn params_view(live: &Live) -> usize {
    live.views().iter().position(|v| v.params).expect("a params view")
}

/// The ids of the elements made with `attr` set to `value`, in order.
fn nodes_with(patches: &[Patch], attr: &str, value: &str) -> Vec<u32> {
    patches
        .iter()
        .filter_map(|p| match p {
            Patch::Attr { id, name, value: v } if name == attr && v == value => Some(*id),
            _ => None,
        })
        .collect()
}

fn has_text(patches: &[Patch], what: &str) -> bool {
    patches
        .iter()
        .any(|p| matches!(p, Patch::Text { text, .. } | Patch::TextNode { text, .. } if text.contains(what)))
}

#[test]
fn a_program_with_top_level_params_offers_a_params_view_drawn_as_one_slider_each() {
    let mut live = open(SOURCE);
    let view = &live.views()[params_view(&live)];
    assert_eq!(view.label, "Params");
    assert!(!view.generated, "the controls view alone is `generated`");
    let drawn = live.show(params_view(&live));
    let sliders = nodes_with(&drawn, "type", "range");
    assert_eq!(sliders.len(), 2, "{drawn:?}");
    assert_eq!(nodes_with(&drawn, "data-slider", "gain").len(), 1);
    assert_eq!(nodes_with(&drawn, "data-slider", "cutoff").len(), 1);
    assert!(has_text(&drawn, "Gain"), "the doc's first line titles it: {drawn:?}");
    assert!(has_text(&drawn, "x"), "the unit: {drawn:?}");
    // a log param's input travels 0 to 1000 along the curve
    assert_eq!(nodes_with(&drawn, "max", "1000").len(), 1, "{drawn:?}");
    assert_eq!(
        nodes_with(&drawn, "max", "2").len(),
        2,
        "gain's input and field: {drawn:?}"
    );
}

#[test]
fn a_program_with_no_param_has_no_params_view() {
    let live = open(NO_PARAMS);
    assert!(live.views().iter().all(|v| !v.params), "{:?}", live.views());
}

#[test]
fn a_drag_writes_the_literal_into_the_text_the_run_takes_it_and_the_release_is_one_edit() {
    let mut live = open(SOURCE);
    let drawn = live.show(params_view(&live));
    let gain = nodes_with(&drawn, "data-slider", "gain")[0];
    let before = live.in_force();
    live.event(&ev(gain, event::INPUT, "1.5"));
    assert!(
        live.in_force().contains("param(1.5, in: 0.0...2.0"),
        "{}",
        live.in_force()
    );
    let r = live.event(&ev(gain, event::CHANGE_VALUE, "1.5"));
    let commit = r.commit.expect("the release is one edit");
    assert_eq!(commit.file, None);
    assert_eq!(
        commit.base_hash,
        wb_abi::text_hash(before.encode_utf16()),
        "described against the text it began on"
    );
    let units: Vec<u16> = before.encode_utf16().collect();
    let (s, d) = (commit.start as usize, commit.del as usize);
    let mut after = units[..s].to_vec();
    after.extend(&commit.text);
    after.extend(&units[s + d..]);
    assert_eq!(
        String::from_utf16(&after).unwrap(),
        live.in_force(),
        "the edit is the whole change"
    );
    // the readout shows the run read the new value
    let readout = live.show(live.views().iter().position(|v| v.name == "readout").unwrap());
    assert!(has_text(&readout, "gain 1.50"), "{readout:?}");
}

#[test]
fn the_number_field_beside_a_slider_settles_a_typed_value() {
    let mut live = open(SOURCE);
    let drawn = live.show(params_view(&live));
    let fields = nodes_with(&drawn, "type", "number");
    assert_eq!(fields.len(), 2, "{drawn:?}");
    live.event(&ev(fields[0], event::CHANGE_VALUE, "0.25"));
    assert!(
        live.in_force().contains("param(0.25, in: 0.0...2.0"),
        "{}",
        live.in_force()
    );
}

#[test]
fn a_view_change_takes_a_slider_preview_back_through_the_log() {
    let mut live = open(SOURCE);
    let drawn = live.show(params_view(&live));
    let gain = nodes_with(&drawn, "data-slider", "gain")[0];
    let before = live.in_force();
    live.event(&ev(gain, event::INPUT, "1.25"));
    assert_ne!(live.in_force(), before, "the preview is in force");
    live.show(0);
    assert_eq!(
        live.in_force(),
        before,
        "the preview is taken back, not left in the run"
    );
}

#[test]
fn a_slider_drag_of_many_previews_is_one_input_and_the_editor_taking_its_commit_adds_none() {
    let mut live = open(SOURCE);
    let drawn = live.show(params_view(&live));
    let gain = nodes_with(&drawn, "data-slider", "gain")[0];
    let count = |l: &Live| format!("{:?}", l.status());
    assert!(count(&live).contains("count: 0"), "{}", count(&live));
    for v in ["0.6", "0.9", "1.2", "1.5"] {
        live.event(&ev(gain, event::INPUT, v));
        live.tick();
    }
    assert!(
        count(&live).contains("count: 0"),
        "previews are no input: {}",
        count(&live)
    );
    live.event(&ev(gain, event::CHANGE_VALUE, "1.5"));
    assert!(
        count(&live).contains("count: 1"),
        "the release is the one input: {}",
        count(&live)
    );
    let text = live.in_force().to_owned();
    live.retext(&text).expect("lands");
    assert!(
        count(&live).contains("count: 1"),
        "the landing adds none: {}",
        count(&live)
    );
}
