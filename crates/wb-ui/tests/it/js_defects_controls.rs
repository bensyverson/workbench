//! The JS page's open Controls and panel defects (leaf gO9SUj, part 1) probed against the Rust page core:
//! a panel slider's element surviving a sibling appearing above it or it being disabled (`TtnUTI`), a press
//! not reaching another item when unkeyed items are removed under the pointer (`1R5YRm`), a Grip's range on
//! a bounded target (`aMskEQ`: Bench has no exclusively bounded argument, so the probe pins what a target's
//! range is), and a vector Control's declared range (`YJ2Yau`: the declaration carries no min or max, so
//! there is none for a sent record to break).

use bench_check::check_source;
use bench_rt::Val;
use wb_abi::schema::VIEW_NODE_BASE;
use wb_abi::{MeasureAnswer, MeasureJob, Request};
use wb_ui::controls::Control;
use wb_ui::dom::DomNode;
use wb_ui::grip_target::target_bounds;
use wb_ui::measure::Measurer;
use wb_ui::node::GestureKind;
use wb_ui::panel::{Click, Outcome, Panel};
use wb_ui::panel_draw::Meta;
use wb_ui::panel_read::{BoxReader, PanelOptions, Read, SliderState};

use crate::common;

const HOST: u32 = 7;
const CELL: (f64, f64) = (260.0, 180.0);

const SOURCE: &str = r#"bench 1
use view { Box, row, col, label, button, slider, send, bind, play }

record Pick { node: int in 0...1000 }
pub builder Cfg { size: [f64] }
pub language Cfg {
  fn init(p: Cfg) -> Pick { return Pick(node: 0) }
  fn step(st: inout Pick, p: Cfg, pick: [Pick max 4]) {}
}
pub ui Cfg {
  /// pick
  control pick = .record
}

pub let cfg = Cfg().size(1.0)

fn solo(p: Cfg) -> Box { return col(.(pad: 8.0), [slider(.(on: bind(p.size[0])))]) }
fn text_above(p: Cfg) -> Box { return col(.(pad: 8.0), [label("high", .()), slider(.(on: bind(p.size[0])))]) }
fn slider_above(p: Cfg) -> Box {
  return col(.(pad: 8.0), [slider(.(on: bind(p.size[1]))), slider(.(on: bind(p.size[0])))])
}
fn disabled(p: Cfg) -> Box { return col(.(pad: 8.0), [slider(.(disabled: true, on: bind(p.size[0])))]) }
fn ab(p: Cfg) -> Box {
  return col(.(pad: 8.0, gap: 6.0), [
    button("a", .(on: send(pick, Pick(node: 1)))),
    button("b", .(on: send(pick, Pick(node: 2)))),
  ])
}
fn b_only(p: Cfg) -> Box {
  return col(.(pad: 8.0, gap: 6.0), [button("b", .(on: send(pick, Pick(node: 2))))])
}

fn state_solo() -> Box { return solo(cfg) }
fn state_text_above() -> Box { return text_above(cfg) }
fn state_slider_above() -> Box { return slider_above(cfg) }
fn state_disabled() -> Box { return disabled(cfg) }
fn state_ab() -> Box { return ab(cfg) }
fn state_b_only() -> Box { return b_only(cfg) }
"#;

fn target_state(_: &str) -> Option<SliderState> {
    Some(SliderState {
        min: 0.0,
        max: 10.0,
        value: 4.0,
        step: Some(2.0),
    })
}

struct Rig {
    ck: bench_check::Checked,
    panel: Panel,
    m: Measurer,
    controls: Vec<Control>,
}

impl Rig {
    fn new() -> Rig {
        Rig {
            ck: common::checked(SOURCE),
            panel: Panel::new(HOST, VIEW_NODE_BASE, 100_000),
            m: Measurer::new(),
            controls: Vec::new(),
        }
    }

    fn read(&self, f: &str) -> Read {
        let opts = PanelOptions {
            controls: &self.controls,
            target_of: Some(&target_state),
        };
        BoxReader::new(&self.ck)
            .read(&common::run(&self.ck, f), &opts)
            .unwrap_or_else(|e| panic!("{e:?}"))
    }

    /// Renders `f`, answering every measure ask until it draws.
    fn show(&mut self, f: &str) {
        let read = self.read(f);
        let mut outcome = self.panel.render(read, CELL, &mut self.m);
        let mut rounds = 0;
        loop {
            match outcome {
                Outcome::Waiting => {
                    rounds += 1;
                    assert!(rounds < 20, "the panel keeps waiting");
                    let Some(Request::Measure { bytes, .. }) = self.m.request() else {
                        panic!("a waiting panel asks");
                    };
                    let job = MeasureJob::decode(&bytes).expect("a job");
                    let answer = MeasureAnswer {
                        job: job.job,
                        widths: job.asks.iter().map(|a| a.text.chars().count() as f32 * 5.5).collect(),
                    };
                    assert_eq!(self.m.answer(&answer.encode()), Ok(true));
                    outcome = self.panel.settle(&mut self.m);
                }
                Outcome::Drawn(_) => return,
                other => panic!("{other:?}"),
            }
        }
    }

    /// The single range input the panel draws.
    fn slider(&self) -> &DomNode {
        find(self.panel.view().dom().expect("shown"), &|n| n.tag() == Some("input")).expect("a range input")
    }

    /// The element whose one child is the text `t`.
    fn button_with(&self, t: &str) -> u32 {
        find(self.panel.view().dom().expect("shown"), &|n| {
            n.kids.len() == 1 && matches!(&n.kids[0].kind, wb_ui::dom::Kind::Text(x) if x == t)
        })
        .unwrap_or_else(|| panic!("no button holds {t:?}"))
        .id
    }
}

fn find<'a>(n: &'a DomNode, f: &dyn Fn(&DomNode) -> bool) -> Option<&'a DomNode> {
    if f(n) {
        return Some(n);
    }
    n.kids.iter().find_map(|k| find(k, f))
}

// ---- TtnUTI: a slider dies mid-drag when an unkeyed sibling appears above it, or it is disabled ----

/// The JS case (issue TtnUTI, reproduced in WebKit): `v > 7 ? text('high') : null` above a slider, the slider
/// dragged past 7. A panel element's identity is its kind and its place among the unkeyed of its kind, so what
/// of another kind appears above it does not take its element: the dragged slider is the same one.
#[test]
fn a_panel_slider_keeps_its_element_when_a_sibling_of_another_kind_appears_above_it() {
    let mut r = Rig::new();
    r.show("state_solo");
    let id = r.slider().id;
    r.show("state_text_above");
    assert_eq!(r.slider().id, id, "the dragged slider is a new element");
}

/// The same drag with an unkeyed sibling of the slider's own kind above it: the identity counts each kind's
/// unkeyed places, so the old slider's key moves from `slider#0…` to `slider#1…` and its element is another
/// one. What is right here (identity without place, a refusal that asks for keys, or documentation) is not
/// ruled: a red probe until it is.
#[test]
#[ignore = "red probe for gO9SUj: an unkeyed same-kind sibling above a slider takes its element, killing a drag in flight"]
fn red_probe_a_panel_slider_keeps_its_element_when_an_unkeyed_sibling_of_its_kind_appears_above_it() {
    let mut r = Rig::new();
    r.show("state_solo");
    let id = r.slider().id;
    r.show("state_slider_above");
    assert_eq!(r.slider().id, id, "the dragged slider is a new element");
}

/// A slider disabled mid-drag sends nothing after that: its box is `Meta::Off`, so the page routes no event
/// of it to a Control and a click sends nothing. (In a browser the range input itself stops a drag when it
/// is taken from the flow; what the core decides is that a disabled box plays nothing.)
#[test]
fn a_panel_slider_disabled_mid_drag_sends_nothing_afterwards() {
    let mut r = Rig::new();
    r.show("state_solo");
    let id = r.slider().id;
    r.panel.down(id);
    r.show("state_disabled");
    assert_eq!(r.slider().id, id, "the disabled slider is another element");
    assert!(matches!(r.panel.meta_of(id), Some(Meta::Off)));
    assert!(matches!(r.panel.click(id, true), Click::Nothing));
}

// ---- 1R5YRm: a press goes to another item when unkeyed items are removed under the pointer ----

/// Buttons a and b with no keys: press on a, the redraw leaves only b, and the click at b must go nowhere.
/// RED (issue 1R5YRm recurs): b's identity moves from `button#1` to `button#0`, which is a's old key, so the
/// diff keeps a's element for b — the same node id, the same `Meta::Press` — and the click that began on a's
/// padding sends b's gesture. What counts as "the element the press began on" across a re-render (a content
/// version, the send value, or asking for keys) is the decision the issue never made: a red probe until it is.
/// A press and click on b in one state still sends b's gesture, which must keep working whatever is decided.
#[test]
#[ignore = "red probe for gO9SUj: a press on a removed unkeyed box sends the box that took its element's key"]
fn red_probe_a_press_does_not_reach_another_box_when_unkeyed_boxes_are_removed_under_it() {
    let mut r = Rig::new();
    r.show("state_ab");
    let a = r.button_with("a");
    let b = r.button_with("b");
    // a press on b in this state sends b's gesture
    r.panel.down(b);
    let Click::Press(g) = r.panel.click(b, true) else {
        panic!("b sends its gesture");
    };
    assert_eq!(g.kind, GestureKind::Send);
    // a press that began on a, and a redraw that leaves only b, sends nothing at b
    r.panel.down(a);
    r.show("state_b_only");
    let b_new = r.button_with("b");
    assert!(matches!(r.panel.click(b_new, true), Click::Nothing));
    // and a fresh press on b does send
    r.panel.down(b_new);
    assert!(matches!(r.panel.click(b_new, true), Click::Press(_)));
}

// ---- aMskEQ: a Grip on a bounded argument has the target's range ----

/// The JS defect: `siteOf` on an argument bounded only by `above:`/`below:` reported no range, so a Grip
/// there dragged past the bound. Bench has no exclusively bounded number: a bound is `in <lo>...<hi>`, both
/// ends held, and `target_bounds` reports them; a target with no bound has no range by design (a Grip has
/// none of its own, `[grip.clamp]`). The half-open shape that produced the defect cannot be written.
#[test]
fn a_grips_range_is_the_targets_whole_range_and_an_unbounded_target_has_none() {
    let source = "bench 1
use view { Node, View }
record Voice { tick: int }
pub builder Fm { bounded: f64 in 0...4 = 1.0, open: f64 = 0.0 }
pub language Fm {
  fn init(p: Fm) -> Voice { return Voice(tick: 0) }
}
pub let a = Fm().bounded(1.0).open(0.0)
";
    let c = check_source(source);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let p = bench_eval::Program::build(&c, bench_eval::Budget::default())
        .expect("builds")
        .program;
    let program = p.program_value("a").cloned().expect("a");
    let Val::Record(r) = &program else {
        panic!("a record");
    };
    let b = target_bounds(&c, r.decl, "a.bounded");
    assert_eq!((b.min, b.max), (Some(0.0), Some(4.0)), "{b:?}");
    let o = target_bounds(&c, r.decl, "a.open");
    assert_eq!((o.min, o.max), (None, None), "{o:?}");
}

// ---- YJ2Yau: a vector Control's min and max on a sent record ----

/// The JS defect: a vector Control declared `min` and `max` and a sent record was not held to them. The
/// Rust kit's `ControlKind` declares no range at all — a Control's record, range and first value are its
/// target's type (`[control.record]`) — and a vector type takes no `in` bound, so there is no declared
/// range for a record to break: the declaration the defect was about cannot be written.
#[test]
fn a_vector_control_declaration_cannot_carry_min_and_max() {
    let source = "bench 1
record State { n: int }
pub builder Dev { pos: vec2 = vec2(0.0, 0.0) }
pub language Dev {
  fn init(p: Dev) -> State { return State(n: 0) }
}
pub ui Dev {
  /// Pos
  control posc = .vector(to: (p) => p.pos, min: 0.0, max: 1.0)
}
pub let dev = Dev()
";
    let c = check_source(source);
    assert!(
        !c.ok(),
        "a vector Control took min and max, which ControlKind does not declare"
    );
}
