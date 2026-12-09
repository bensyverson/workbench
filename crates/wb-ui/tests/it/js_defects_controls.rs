//! The JS page's open Controls and panel defects (leaf gO9SUj) probed against the Rust page core:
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
fn twins(p: Cfg) -> Box {
  return col(.(pad: 8.0, gap: 6.0), [
    button("x", .(on: send(pick, Pick(node: 1)))),
    button("x", .(on: send(pick, Pick(node: 1)))),
  ])
}
fn twin(p: Cfg) -> Box {
  return col(.(pad: 8.0, gap: 6.0), [button("x", .(on: send(pick, Pick(node: 1))))])
}
fn nested(p: Cfg) -> Box {
  return col(.(pad: 8.0, gap: 6.0), [
    col(.(), [button("a", .(on: send(pick, Pick(node: 1))))]),
    col(.(), [button("b", .(on: send(pick, Pick(node: 2))))]),
  ])
}
fn nested_b(p: Cfg) -> Box {
  return col(.(pad: 8.0, gap: 6.0), [col(.(), [button("b", .(on: send(pick, Pick(node: 2))))])])
}
fn retargeted(p: Cfg) -> Box { return col(.(pad: 8.0), [slider(.(on: bind(p.size[1])))]) }
fn keyed(p: Cfg) -> Box { return col(.(pad: 8.0), [slider(.(key: "s", on: bind(p.size[0])))]) }
fn keyed_above(p: Cfg) -> Box {
  return col(.(pad: 8.0), [slider(.(on: bind(p.size[0]))), slider(.(key: "s", on: bind(p.size[0])))])
}

fn state_solo() -> Box { return solo(cfg) }
fn state_text_above() -> Box { return text_above(cfg) }
fn state_slider_above() -> Box { return slider_above(cfg) }
fn state_disabled() -> Box { return disabled(cfg) }
fn state_ab() -> Box { return ab(cfg) }
fn state_b_only() -> Box { return b_only(cfg) }
fn state_twins() -> Box { return twins(cfg) }
fn state_twin() -> Box { return twin(cfg) }
fn state_nested() -> Box { return nested(cfg) }
fn state_nested_b() -> Box { return nested_b(cfg) }
fn state_go1() -> Box { return col(.(pad: 8.0, gap: 6.0), [button("go", .(on: send(pick, Pick(node: 1))))]) }
fn state_go2() -> Box { return col(.(pad: 8.0, gap: 6.0), [button("go", .(on: send(pick, Pick(node: 2))))]) }
fn state_go3() -> Box { return col(.(pad: 8.0, gap: 6.0), [button("go", .(on: send(pick, Pick(node: 3))))]) }
fn state_go4_like_above() -> Box { return col(.(pad: 8.0, gap: 6.0), [button("go", .(on: send(pick, Pick(node: 9)))), button("go", .(on: send(pick, Pick(node: 4))))]) }
fn state_go3_like_above() -> Box { return col(.(pad: 8.0, gap: 6.0), [button("go", .(on: send(pick, Pick(node: 9)))), button("go", .(on: send(pick, Pick(node: 3))))]) }
fn state_pair_same() -> Box { return col(.(pad: 8.0, gap: 6.0), [button("go", .(on: send(pick, Pick(node: 1)))), button("go", .(on: send(pick, Pick(node: 1))))]) }
fn state_pair_first_changed() -> Box { return col(.(pad: 8.0, gap: 6.0), [button("go", .(on: send(pick, Pick(node: 2)))), button("go", .(on: send(pick, Pick(node: 1))))]) }
fn state_retargeted() -> Box { return retargeted(cfg) }
fn state_ba() -> Box {
  return col(.(pad: 8.0, gap: 6.0), [
    button("b", .(on: send(pick, Pick(node: 2)))),
    button("a", .(on: send(pick, Pick(node: 1)))),
  ])
}
fn twin_sliders(p: Cfg) -> Box {
  return col(.(pad: 8.0), [slider(.(on: bind(p.size[0]))), slider(.(on: bind(p.size[0])))])
}
fn state_twin_sliders() -> Box { return twin_sliders(cfg) }
fn state_keyed() -> Box { return keyed(cfg) }
fn state_keyed_above() -> Box { return keyed_above(cfg) }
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

fn collect(n: &DomNode, out: &mut Vec<u32>, f: &dyn Fn(&DomNode) -> bool) {
    if f(n) {
        out.push(n.id);
    }
    for k in &n.kids {
        collect(k, out, f);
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

/// The same drag with an unkeyed sibling of the slider's own kind above it. Outside a gesture the identity counts
/// each kind's unkeyed places, so the old slider's key would move from `slider#0…` to `slider#1…`; while its drag
/// is in flight, the slider is found again by its signature (its kind and what it sends to), and keeps its element
/// (gO9SUj's ruling, session 78). The drag goes on: its next input and its release play.
#[test]
fn a_panel_slider_keeps_its_element_when_an_unkeyed_sibling_of_its_kind_appears_above_it() {
    let mut r = Rig::new();
    r.show("state_solo");
    let id = r.slider().id;
    assert!(r.panel.slide(id, false), "the drag's first input plays");
    r.show("state_slider_above");
    let dragged = find(r.panel.view().dom().expect("shown"), &|n| {
        n.tag() == Some("input") && n.key.as_deref().is_some_and(|k| k.ends_with("size[0]\""))
    })
    .expect("the dragged slider");
    assert_eq!(dragged.id, id, "the dragged slider is a new element");
    assert!(r.panel.slide(id, false), "the drag's next input plays");
    assert!(r.panel.slide(id, true), "the drag's release plays");
    assert!(!r.panel.take_lost_drag());
}

/// A slider whose signature is lost mid-drag (here what it sends to changes: a slider has no label) ends its drag:
/// the panel says so once, for the page to take the preview back as a release with no commit does, and the input
/// and change still to come from the old element play nothing.
#[test]
fn a_panel_slider_whose_signature_changes_mid_drag_ends_its_drag_and_commits_nothing() {
    let mut r = Rig::new();
    r.show("state_solo");
    let id = r.slider().id;
    assert!(r.panel.slide(id, false));
    r.show("state_retargeted");
    assert!(r.panel.take_lost_drag(), "the drag in flight was lost");
    assert!(!r.panel.take_lost_drag(), "and is said once");
    assert!(!r.panel.slide(id, false), "an input of the lost drag plays");
    assert!(!r.panel.slide(id, true), "the lost drag's release commits");
    // a new drag on the slider now shown plays
    let now = r.slider().id;
    assert!(r.panel.slide(now, false));
    assert!(r.panel.slide(now, true));
}

/// A keyed slider's key is its identity: an unkeyed slider of the same target appearing above it leaves its
/// element and its drag as they were.
#[test]
fn a_keyed_panel_slider_keeps_its_element_and_its_drag_when_a_sibling_appears_above_it() {
    let mut r = Rig::new();
    r.show("state_keyed");
    let id = r.slider().id;
    assert!(r.panel.slide(id, false));
    r.show("state_keyed_above");
    let keyed = find(r.panel.view().dom().expect("shown"), &|n| {
        n.tag() == Some("input") && n.key.as_deref().is_some_and(|k| k.starts_with("slider:"))
    })
    .expect("the keyed slider");
    assert_eq!(keyed.id, id);
    assert!(r.panel.slide(id, true), "the keyed slider's release plays");
    assert!(!r.panel.take_lost_drag());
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

/// Buttons a and b with no keys: press on a, the redraw leaves only b, and the click at b must go nowhere. b's
/// identity moves from `button#1` to `button#0`, a's old key, so the diff keeps a's element for b; the press
/// recorded a's signature (its kind, label and record) and finds it no more, so it ends and sends nothing
/// (gO9SUj's ruling, session 78). A press and click on b in one state still sends b's gesture.
#[test]
fn a_press_does_not_reach_another_box_when_unkeyed_boxes_are_removed_under_it() {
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

/// The other direction: a press on b while a, above it, is removed goes on on b, whatever its place now, and
/// sends b's record.
#[test]
fn a_press_goes_on_when_an_unkeyed_box_above_it_is_removed() {
    let mut r = Rig::new();
    r.show("state_ab");
    let b = r.button_with("b");
    r.panel.down(b);
    r.show("state_b_only");
    assert_eq!(r.button_with("b"), b, "b keeps its element while it is pressed");
    let Click::Press(g) = r.panel.click(b, true) else {
        panic!("b's press goes on");
    };
    assert!(g.val.show().contains("{2}"), "b's record: {}", g.val.show());
}

/// Two boxes alike (one label, one record) cannot be told apart: a press on the lower one, and the upper one
/// removed, ends the press, though one box like it is left.
#[test]
fn a_press_on_one_of_two_like_boxes_ends_when_one_is_removed() {
    let mut r = Rig::new();
    r.show("state_twins");
    let dom = r.panel.view().dom().expect("shown");
    let mut twins = Vec::new();
    collect(dom, &mut twins, &|n| n.tag() == Some("button"));
    assert_eq!(twins.len(), 2);
    r.panel.down(twins[1]);
    r.show("state_twin");
    let left = r.button_with("x");
    assert!(matches!(r.panel.click(left, true), Click::Nothing));
    // the box left takes a fresh press
    r.panel.down(left);
    assert!(matches!(r.panel.click(left, true), Click::Press(_)));
    // a press on the upper one, the lower one removed: which is left cannot be told, so the press ends too
    let mut r = Rig::new();
    r.show("state_twins");
    let mut twins = Vec::new();
    collect(r.panel.view().dom().expect("shown"), &mut twins, &|n| {
        n.tag() == Some("button")
    });
    r.panel.down(twins[0]);
    r.show("state_twin");
    let left = r.button_with("x");
    assert_eq!(
        r.panel.actor(left),
        Some(twins[0]),
        "the upper box's element is the one left"
    );
    assert!(matches!(r.panel.click(left, true), Click::Nothing));
}

/// The element a press began on can be taken by another box through a box around it: a's column removed, b's
/// column takes its key and b takes a's button. The press finds a's signature no more and sends nothing; a press
/// on b with a's column removed goes on and sends b's record.
#[test]
fn a_press_does_not_reach_another_box_when_a_box_around_it_is_removed() {
    let mut r = Rig::new();
    r.show("state_nested");
    let a = r.button_with("a");
    r.panel.down(a);
    r.show("state_nested_b");
    let b = r.button_with("b");
    assert!(matches!(r.panel.click(b, true), Click::Nothing));

    let mut r = Rig::new();
    r.show("state_nested");
    let b = r.button_with("b");
    r.panel.down(b);
    r.show("state_nested_b");
    assert_eq!(r.button_with("b"), b, "b keeps its element while it is pressed");
    let Click::Press(g) = r.panel.click(b, true) else {
        panic!("b's press goes on");
    };
    assert!(g.val.show().contains("{2}"), "b's record: {}", g.val.show());
}

/// A box whose record carries run state (a count that moves every frame) changes its signature at every redraw. With
/// nothing appearing or vanishing around it no identity moved, so the press goes on by place, as before the ruling,
/// and fires on release with the record it holds then.
#[test]
fn a_press_on_a_box_whose_record_moves_every_frame_fires_with_its_record_now() {
    let mut r = Rig::new();
    r.show("state_go1");
    let go = r.button_with("go");
    r.panel.down(go);
    r.show("state_go2");
    r.show("state_go3");
    assert_eq!(r.button_with("go"), go, "the pressed box keeps its element");
    let Click::Press(g) = r.panel.click(go, true) else {
        panic!("the press fires");
    };
    assert!(g.val.show().contains("{3}"), "the record now: {}", g.val.show());
}

/// The same box with a box like it (its label, another record) appearing above it during the press: identities on
/// its path moved, so it is found again by the signature it had at the last redraw. Its record moved in that same
/// redraw, so it is found no more and the press ends; had its record stayed, it is found alone and the press goes on.
#[test]
fn a_press_on_a_box_whose_record_moves_ends_when_a_like_box_appears_above_it_in_the_same_redraw() {
    let mut r = Rig::new();
    r.show("state_go1");
    let go = r.button_with("go");
    r.panel.down(go);
    r.show("state_go2");
    r.show("state_go3");
    r.show("state_go4_like_above");
    let mut boxes = Vec::new();
    collect(r.panel.view().dom().expect("shown"), &mut boxes, &|n| {
        n.tag() == Some("button")
    });
    assert!(matches!(r.panel.click(boxes[1], true), Click::Nothing));

    let mut r = Rig::new();
    r.show("state_go2");
    r.show("state_go3");
    let go = r.button_with("go");
    r.panel.down(go);
    r.show("state_go3_like_above");
    let mut boxes = Vec::new();
    collect(r.panel.view().dom().expect("shown"), &mut boxes, &|n| {
        n.tag() == Some("button")
    });
    assert_eq!(
        r.panel.actor(go),
        Some(boxes[1]),
        "the pressed box keeps its element, below the one that appeared"
    );
    let Click::Press(g) = r.panel.click(go, true) else {
        panic!("the press goes on");
    };
    assert!(g.val.show().contains("{3}"), "{}", g.val.show());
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

// ---- review78b probes ----

/// Two unkeyed boxes of one kind that trade places in a redraw change no sibling list's shape, so by_place alone
/// would follow the wrong box. The signature comparison catches it: the press finds "a" by signature and sends a's
/// record, not b's.
#[test]
fn a_press_does_not_reach_another_box_when_unkeyed_boxes_trade_places() {
    let mut r = Rig::new();
    r.show("state_ab");
    let a = r.button_with("a");
    r.panel.down(a);
    r.show("state_ba");
    // The press found "a" by signature (not by place, which would have found "b"): it sends a's record.
    let Click::Press(g) = r.panel.click(a, true) else {
        panic!("a's press goes on after a reorder");
    };
    assert_eq!(g.kind, GestureKind::Send);
    assert!(g.val.show().contains("{1}"), "a's record (node: 1): {}", g.val.show());
}

/// A slider drag a redraw lost, whose release never comes (a browser fires no change when the value is back where the
/// drag began), must not swallow the next drag on the same element.
#[test]
fn the_next_drag_after_a_lost_drag_with_no_change_plays() {
    let mut r = Rig::new();
    r.show("state_solo");
    let id = r.slider().id;
    assert!(r.panel.slide(id, false));
    r.show("state_twin_sliders");
    assert!(r.panel.take_lost_drag(), "a twin appeared: the drag is lost");
    assert!(!r.panel.slide(id, false), "an input of the lost drag plays nothing");
    // no change event comes; the pointer goes down on the slider again, a new gesture
    r.panel.down(id);
    assert!(r.panel.slide(id, false), "the new drag's first input plays");
}

// ---- revB81 probes ----

/// Two like boxes with one record; the pressed first one's record changes (run state) while the second's stays what
/// the first's was: the stored signature is found once, at the second, and the press follows the wrong box.
#[test]
fn revb81_a_press_stays_on_its_box_when_its_record_changes_beside_a_twin() {
    let mut r = Rig::new();
    r.show("state_pair_same");
    let first = r.button_with("go");
    r.panel.down(first);
    r.show("state_pair_first_changed");
    let Click::Press(g) = r.panel.click(first, true) else {
        panic!("the press goes on")
    };
    assert!(
        g.val.show().contains("{2}"),
        "the press sent another box's record: {}",
        g.val.show()
    );
}
