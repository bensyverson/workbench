//! `hold(<input>, <index>)` (VIEWS.md `[gesture.hold]`): a view's element is a held trigger or button of a `.triggers` or
//! `.buttons` Control. The tests carry one invariant, every down has exactly one up, over each way a hold can end, plus the
//! slide from one element to another, a chord, and the `data-held` mark of a place that is down.

use crate::common;
use crate::common::page::Page;
use bench_eval::{Budget, Program};
use std::collections::BTreeSet;
use wb_abi::Event;
use wb_abi::schema::{VIEW_NODE_BASE, event, hold_mark};
use wb_ui::control_input::Routed;
use wb_ui::controls::{Control, Field, Kind, Record};
use wb_ui::controls_hold::Held;
use wb_ui::devices::{Pad, gamepad_records};
use wb_ui::dom::DomNode;
use wb_ui::findings::misplaced;
use wb_ui::hold_marks::{Downs, Source};
use wb_ui::keys::{KeyState, Pressed, declared_key_map};
use wb_ui::lower::{Options, lower};
use wb_ui::node::{GestureKind, Node};
use wb_ui::play::Phase;
use wb_ui::read::Reader;
use wb_ui::view::View;

const SOURCE: &str = r#"bench 1
use view { Node, el, text, hold, send, drag, play }

record Note { index: int, on: bool, velocity: f64 in 0...1 }
record Pads { latch: bool, tap: bool }
record Pick { node: int in 0...9 }
record St { n: int }
pub builder Cfg { title: String = "a" }
pub language Cfg {
  fn init(p: Cfg) -> St { return St(n: 0) }
  fn step(st: inout St, p: Cfg, keys: [Note max 8], pads: [Pads max 4], pick: [Pick max 4]) {}
}
pub ui Cfg {
  /// keys
  control keys = .triggers(count: 4, first: 60)
  /// pads
  control pads = .buttons(keys: [[.keyA], [.keyB]])
  /// pick
  control pick = .record
}
pub let cfg = Cfg()

fn board() -> Node {
  return el(.div, .(), [
    el(.div, .(key: "c", on: hold(keys, 60)), [text("c")]),
    el(.div, .(key: "d", on: hold(keys, 61)), [text("d")]),
    el(.div, .(key: "e", on: hold(keys, 62)), [text("e")]),
    el(.div, .(key: "latch", on: hold(pads, 0)), [text("latch")]),
    el(.div, .(key: "tap", on: hold(pads, 1)), [text("tap")]),
    el(.div, .(key: "plain"), [text("plain")]),
  ])
}
fn after() -> Node {
  return el(.div, .(), [el(.div, .(key: "plain"), [text("plain")])])
}
fn at(i: int) -> Node { return el(.div, .(key: "x", on: hold(keys, i)), []) }
fn far() -> Node { return at(99) }
fn nested() -> Node {
  return el(.div, .(key: "outer", on: hold(keys, 63)), [el(.div, .(key: "inner"), [text("i")])])
}
fn onInput() -> Node { return el(.input, .(kind: .text, on: hold(keys, 60)), []) }
fn onButton() -> Node { return el(.button, .(on: hold(keys, 60)), [text("b")]) }
fn withDrag() -> Node {
  return el(.div, .(on: hold(keys, 60), drag: drag(pick, Pick(node: 1))), [])
}
"#;

struct Rig {
    ck: bench_check::Checked,
    controls: Vec<Control>,
    view: View,
    page: Page,
    held: Held,
}

fn controls_of(ck: &bench_check::Checked) -> Vec<Control> {
    let mut program = Program::build(ck, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    ["keys", "pads", "pick"]
        .iter()
        .map(|n| {
            let decl = program.control_decl(program.ui_items()[0].root, n).unwrap().unwrap();
            Control::read(ck, &decl).expect("reads")
        })
        .collect()
}

fn node_of(ck: &bench_check::Checked, name: &str) -> Node {
    Reader::new(ck).node(&common::run(ck, name)).expect("node")
}

impl Rig {
    fn new(name: &str) -> Rig {
        let ck = common::checked(SOURCE);
        let controls = controls_of(&ck);
        let mut r = Rig {
            view: View::new(7, VIEW_NODE_BASE, 1000),
            page: Page::new(7),
            held: Held::new(),
            controls,
            ck,
        };
        r.show(name);
        r
    }

    fn show(&mut self, name: &str) {
        let node = node_of(&self.ck, name);
        let patches = self
            .view
            .render(&node, None, &Options::default())
            .expect("renders")
            .patches;
        self.page.apply(&patches);
    }

    /// The id of the node whose own text is `text`, and the element that holds it when it is a hold element.
    fn at(&self, text: &str) -> u32 {
        fn find(n: &DomNode, text: &str) -> Option<u32> {
            if n.kids
                .iter()
                .any(|k| matches!(&k.kind, wb_ui::dom::Kind::Text(t) if t == text))
            {
                return Some(n.id);
            }
            n.kids.iter().find_map(|k| find(k, text))
        }
        find(self.view.dom().expect("shown"), text).unwrap_or_else(|| panic!("no node shows {text:?}"))
    }

    fn ev(&self, kind: u32, target: u32, pointer: u32, under: &[u32]) -> Event {
        Event {
            node: target,
            target,
            kind,
            mods: 0,
            pointer,
            x: 0.0,
            y: 0.0,
            box_w: 0.0,
            box_h: 0.0,
            value: String::new(),
            under: under.to_vec(),
        }
    }

    fn send(&mut self, kind: u32, target: u32, pointer: u32, under: &[u32]) -> Vec<String> {
        let e = self.ev(kind, target, pointer, under);
        self.held
            .route(&self.controls, &self.view, &e)
            .into_iter()
            .map(|r| match r {
                Routed::Control { control, record, phase } => {
                    assert_eq!(phase, Phase::Commit, "a hold is never a preview");
                    format!("{control} {}", record.json())
                }
                other => panic!("a hold sends a Control's record: {other:?}"),
            })
            .collect()
    }

    fn down(&mut self, text: &str, pointer: u32) -> Vec<String> {
        let id = self.at(text);
        self.send(event::POINTER_DOWN, id, pointer, &[id])
    }

    fn up(&mut self, pointer: u32) -> Vec<String> {
        self.send(event::POINTER_UP, 0, pointer, &[])
    }

    fn slide(&mut self, to: &str, pointer: u32) -> Vec<String> {
        let id = self.at(to);
        self.send(event::POINTER_MOVE, id, pointer, &[id])
    }
}

const C_ON: &str = r#"keys {"index":60,"on":true,"velocity":1}"#;
const C_OFF: &str = r#"keys {"index":60,"on":false,"velocity":1}"#;
const D_ON: &str = r#"keys {"index":61,"on":true,"velocity":1}"#;
const D_OFF: &str = r#"keys {"index":61,"on":false,"velocity":1}"#;
const E_ON: &str = r#"keys {"index":62,"on":true,"velocity":1}"#;
const E_OFF: &str = r#"keys {"index":62,"on":false,"velocity":1}"#;

#[test]
fn a_hold_case_reads_as_a_hold_and_its_element_hears_the_press_the_slide_and_the_release() {
    let ck = common::checked(SOURCE);
    let node = node_of(&ck, "board");
    let d = lower(&node, &Options::default());
    let key = &d.kids[0];
    assert_eq!(
        key.listens,
        vec![
            event::POINTER_DOWN,
            event::POINTER_MOVE,
            event::POINTER_UP,
            event::POINTER_CANCEL
        ]
    );
    assert_eq!(key.attrs.get(hold_mark::ATTR).map(String::as_str), Some(""));
    assert_eq!(
        key.gestures.as_ref().unwrap().on.as_ref().unwrap().kind,
        GestureKind::Hold
    );
    assert!(
        !d.kids[5].attrs.contains_key(hold_mark::ATTR),
        "an element that holds nothing is not marked"
    );
    assert_eq!(misplaced(&node), vec![]);
}

#[test]
fn a_press_sends_the_trigger_on_and_the_release_sends_it_off() {
    let mut r = Rig::new("board");
    assert_eq!(r.down("c", 1), vec![C_ON]);
    assert_eq!(r.up(1), vec![C_OFF]);
}

#[test]
fn a_hold_of_a_button_sends_the_whole_record_with_that_place_on() {
    let mut r = Rig::new("board");
    assert_eq!(r.down("tap", 1), vec![r#"pads {"latch":false,"tap":true}"#]);
    assert_eq!(r.up(1), vec![r#"pads {"latch":false,"tap":false}"#]);
}

#[test]
fn the_up_is_sent_wherever_the_pointer_is_let_go() {
    for (kind, target) in [
        (event::POINTER_UP, 0),
        (event::POINTER_UP, 1),
        (event::POINTER_CANCEL, 0),
    ] {
        let mut r = Rig::new("board");
        r.down("c", 1);
        assert_eq!(
            r.send(kind, target, 1, &[]),
            vec![C_OFF],
            "kind {kind} on node {target}"
        );
        assert_eq!(
            r.send(event::POINTER_UP, 0, 1, &[]),
            Vec::<String>::new(),
            "no second up"
        );
    }
}

#[test]
fn a_release_the_pointer_never_held_sends_nothing() {
    let mut r = Rig::new("board");
    assert_eq!(r.up(4), Vec::<String>::new());
    assert_eq!(r.send(event::POINTER_CANCEL, 0, 4, &[]), Vec::<String>::new());
}

#[test]
fn a_press_on_a_node_with_no_hold_sends_nothing_and_holds_nothing() {
    let mut r = Rig::new("board");
    assert_eq!(r.down("plain", 1), Vec::<String>::new());
    assert_eq!(r.up(1), Vec::<String>::new());
    assert!(!r.held.is_held());
}

#[test]
fn a_press_inside_a_hold_element_is_the_element_s() {
    let mut r = Rig::new("nested");
    assert_eq!(r.down("i", 1), vec![r#"keys {"index":63,"on":true,"velocity":1}"#]);
}

#[test]
fn two_pointers_hold_two_places_and_each_up_is_its_own() {
    let mut r = Rig::new("board");
    assert_eq!(r.down("c", 1), vec![C_ON]);
    assert_eq!(r.down("e", 2), vec![E_ON]);
    assert_eq!(r.up(1), vec![C_OFF]);
    assert_eq!(r.up(2), vec![E_OFF]);
}

#[test]
fn two_pointers_on_one_place_send_one_down_and_one_up() {
    let mut r = Rig::new("board");
    assert_eq!(r.down("c", 1), vec![C_ON]);
    assert_eq!(r.down("c", 2), Vec::<String>::new(), "already down");
    assert_eq!(r.up(1), Vec::<String>::new(), "the other pointer still holds it");
    assert_eq!(r.up(2), vec![C_OFF]);
}

#[test]
fn a_pointer_pressed_again_without_a_release_lets_the_old_place_go_first() {
    let mut r = Rig::new("board");
    r.down("c", 1);
    assert_eq!(r.down("e", 1), vec![C_OFF, E_ON]);
    assert_eq!(r.up(1), vec![E_OFF]);
}

#[test]
fn sliding_onto_another_element_of_the_control_moves_the_hold() {
    let mut r = Rig::new("board");
    r.down("c", 1);
    assert_eq!(r.slide("d", 1), vec![C_OFF, D_ON]);
    assert_eq!(r.slide("e", 1), vec![D_OFF, E_ON]);
    assert_eq!(r.slide("e", 1), Vec::<String>::new(), "still on it");
    assert_eq!(r.up(1), vec![E_OFF]);
}

#[test]
fn sliding_reads_the_topmost_hold_element_under_the_pointer() {
    let mut r = Rig::new("board");
    let (c, d, e) = (r.at("c"), r.at("d"), r.at("e"));
    r.down("c", 1);
    // d is painted over e; a node with no hold (0) between them is not the end of the list
    let m = r.send(event::POINTER_MOVE, d, 1, &[0, d, e]);
    assert_eq!(m, vec![C_OFF, D_ON]);
    let _ = c;
}

#[test]
fn sliding_off_every_hold_element_sends_the_up_and_the_pointer_holds_nothing_after() {
    let mut r = Rig::new("board");
    r.down("c", 1);
    assert_eq!(r.send(event::POINTER_MOVE, 0, 1, &[]), vec![C_OFF]);
    assert!(!r.held.is_held());
    // over a hold element again, with no new press: nothing is held, nothing is sent
    assert_eq!(r.slide("d", 1), Vec::<String>::new());
    assert_eq!(r.up(1), Vec::<String>::new(), "one up only");
}

#[test]
fn sliding_onto_a_hold_element_of_another_control_sends_the_up_only() {
    let mut r = Rig::new("board");
    r.down("c", 1);
    assert_eq!(r.slide("tap", 1), vec![C_OFF]);
    assert!(!r.held.is_held());
}

#[test]
fn the_generated_form_s_buttons_slide_the_same_way() {
    let mut r = Rig::new("board");
    r.down("latch", 1);
    assert_eq!(
        r.slide("tap", 1),
        vec![
            r#"pads {"latch":false,"tap":false}"#,
            r#"pads {"latch":false,"tap":true}"#
        ]
    );
}

#[test]
fn a_move_by_a_pointer_that_holds_nothing_sends_nothing() {
    let mut r = Rig::new("board");
    assert_eq!(r.slide("c", 3), Vec::<String>::new());
}

#[test]
fn the_up_is_sent_when_the_element_is_removed_under_the_pointer() {
    let mut r = Rig::new("board");
    r.down("c", 1);
    r.down("e", 2);
    r.show("after");
    assert_eq!(r.up(1), vec![C_OFF], "the element is gone; its release still arrives");
    assert_eq!(r.send(event::POINTER_CANCEL, 0, 2, &[]), vec![E_OFF]);
}

#[test]
fn a_view_that_goes_lets_go_of_everything_held_once() {
    let mut r = Rig::new("board");
    r.down("c", 1);
    r.down("e", 2);
    let sent: Vec<String> = r
        .held
        .release_all(&r.controls)
        .into_iter()
        .map(|s| match s {
            Routed::Control { control, record, .. } => format!("{control} {}", record.json()),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(sent, vec![C_OFF, E_OFF]);
    assert!(r.held.release_all(&r.controls).is_empty());
    assert_eq!(r.up(1), Vec::<String>::new());
}

#[test]
fn each_trigger_goes_on_and_off_in_pairs_over_a_scramble() {
    let mut r = Rig::new("board");
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let keys = ["c", "d", "e"];
    let mut on: BTreeSet<i64> = BTreeSet::new();
    let log = |sent: Vec<String>, on: &mut BTreeSet<i64>| {
        for s in sent {
            let rec = s.strip_prefix("keys ").unwrap_or_else(|| panic!("{s}"));
            let index: i64 = rec
                .split("\"index\":")
                .nth(1)
                .unwrap()
                .split(',')
                .next()
                .unwrap()
                .parse()
                .unwrap();
            if rec.contains(r#""on":true"#) {
                assert!(on.insert(index), "{index} went on twice with no up between: {s}");
            } else {
                assert!(on.remove(&index), "{index} went off with no down before: {s}");
            }
        }
    };
    // every 500 steps the view is drawn again, and every other time the keys are gone from it: a pointer may be let go
    // after that, never pressed or slid onto a key that is not there
    let mut keys_shown = true;
    for step in 0..6000 {
        let pointer = 1 + next(3) as u32;
        let sent = match next(5) {
            0 | 1 if keys_shown => r.down(keys[next(3) as usize], pointer),
            2 if keys_shown => r.slide(keys[next(3) as usize], pointer),
            3 => r.up(pointer),
            _ => r.send(event::POINTER_CANCEL, 0, pointer, &[]),
        };
        log(sent, &mut on);
        if step % 500 == 499 {
            keys_shown = !keys_shown;
            r.show(if keys_shown { "board" } else { "after" });
        }
    }
    let controls = r.controls.clone();
    let rest: Vec<String> = r
        .held
        .release_all(&controls)
        .into_iter()
        .map(|s| match s {
            Routed::Control { control, record, .. } => format!("{control} {}", record.json()),
            other => panic!("{other:?}"),
        })
        .collect();
    log(rest, &mut on);
    assert!(on.is_empty(), "every down had its up: {on:?}");
}

#[test]
fn an_index_outside_the_control_sends_nothing() {
    let mut r = Rig::new("far");
    let id = r.view.dom().unwrap().id;
    assert_eq!(r.send(event::POINTER_DOWN, id, 1, &[id]), Vec::<String>::new());
    assert_eq!(r.up(1), Vec::<String>::new());
}

#[test]
fn a_hold_on_an_input_and_a_hold_with_a_drag_are_findings_and_a_button_may_hold() {
    let ck = common::checked(SOURCE);
    for name in ["onInput", "withDrag"] {
        let found = misplaced(&node_of(&ck, name));
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        assert_eq!(found[0].code, "W007", "{name}");
        assert!(found[0].message.contains("`hold`"), "{name}: {}", found[0].message);
    }
    assert_eq!(misplaced(&node_of(&ck, "onButton")), vec![]);
}

#[test]
fn the_render_check_names_a_computed_index_outside_the_control() {
    let ck = common::checked(SOURCE);
    let controls = controls_of(&ck);
    let mut view = View::new(7, VIEW_NODE_BASE, 1000);
    view.render(&node_of(&ck, "far"), None, &Options::default()).unwrap();
    let found = wb_ui::check_hold::check_holds(&view, &controls);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, "W009");
    assert!(
        found[0].message.contains("60") && found[0].message.contains("63"),
        "{}",
        found[0].message
    );
    let mut ok = View::new(7, VIEW_NODE_BASE, 1000);
    ok.render(&node_of(&ck, "board"), None, &Options::default()).unwrap();
    assert_eq!(wb_ui::check_hold::check_holds(&ok, &controls), vec![]);
}

// ---- data-held: a place that is down is drawn held, whoever holds it ----

fn marks(r: &mut Rig, downs: &Downs) -> Vec<wb_abi::Patch> {
    let p = r
        .view
        .set_held(downs.marker(r.controls.clone(), |name| Some(name.to_owned())));
    r.page.apply(&p);
    p
}

fn held_ids(r: &Rig) -> Vec<u32> {
    fn walk(n: &DomNode, out: &mut Vec<u32>) {
        if n.attrs.contains_key(hold_mark::HELD) {
            out.push(n.id);
        }
        n.kids.iter().for_each(|k| walk(k, out));
    }
    let mut out = Vec::new();
    walk(r.view.dom().unwrap(), &mut out);
    out
}

fn note(index: i64, on: bool) -> Record {
    Record::new()
        .with("index", Field::Int(index))
        .with("on", Field::Bool(on))
        .with("velocity", Field::Num(1.0))
}

#[test]
fn a_down_place_is_marked_held_and_the_mark_goes_with_the_up() {
    let mut r = Rig::new("board");
    let mut downs = Downs::default();
    let c = r.controls[0].clone();
    downs.observe(&c, &note(60, true), Source::Other);
    let p = marks(&mut r, &downs);
    assert_eq!(p.len(), 1, "one patch: {p:?}");
    assert_eq!(held_ids(&r), vec![r.at("c")]);
    downs.observe(&c, &note(60, false), Source::Other);
    marks(&mut r, &downs);
    assert_eq!(held_ids(&r), Vec::<u32>::new());
}

#[test]
fn a_mark_does_not_churn_when_nothing_changed_and_survives_a_new_render() {
    let mut r = Rig::new("board");
    let mut downs = Downs::default();
    let c = r.controls[0].clone();
    downs.observe(&c, &note(61, true), Source::Other);
    marks(&mut r, &downs);
    assert_eq!(marks(&mut r, &downs), vec![], "the same marks patch nothing");
    // the next render of an equal tree patches nothing either: the mark is part of what the page holds
    let node = node_of(&r.ck, "board");
    let again = r.view.render(&node, None, &Options::default()).unwrap().patches;
    assert_eq!(again, vec![], "a render over a marked tree is not undone by the diff");
    assert_eq!(held_ids(&r), vec![r.at("d")]);
}

#[test]
fn a_view_drawn_while_a_place_is_down_is_drawn_marked() {
    let mut r = Rig::new("after");
    let mut downs = Downs::default();
    let c = r.controls[0].clone();
    downs.observe(&c, &note(60, true), Source::Other);
    marks(&mut r, &downs);
    r.show("board");
    assert_eq!(held_ids(&r), vec![r.at("c")]);
}

#[test]
fn a_button_place_is_marked_by_its_field_and_a_record_that_leaves_it_off_clears_it() {
    let mut r = Rig::new("board");
    let mut downs = Downs::default();
    let pads = r.controls[1].clone();
    downs.observe(
        &pads,
        &Record::new()
            .with("latch", Field::Bool(false))
            .with("tap", Field::Bool(true)),
        Source::Other,
    );
    marks(&mut r, &downs);
    assert_eq!(held_ids(&r), vec![r.at("tap")]);
    downs.observe(
        &pads,
        &Record::new()
            .with("latch", Field::Bool(true))
            .with("tap", Field::Bool(false)),
        Source::Other,
    );
    marks(&mut r, &downs);
    assert_eq!(held_ids(&r), vec![r.at("latch")]);
}

#[test]
fn a_mark_follows_a_control_renamed_for_the_page() {
    let mut r = Rig::new("board");
    let mut downs = Downs::default();
    let mut c = r.controls[0].clone();
    c.name = "fm.keys".into();
    downs.observe(&c, &note(62, true), Source::Other);
    let p = r
        .view
        .set_held(downs.marker(r.controls.clone(), |local| Some(format!("fm.{local}"))));
    r.page.apply(&p);
    assert_eq!(held_ids(&r), vec![r.at("e")]);
}

/// `Downs::holds` says whether a place is on, by the Control's name, its instance's key and the place as `trigger:<n>`
/// (from `first`) or `button:<name>`: a trigger stays held while any holder remains, a button by its last record, and
/// another key or Control is another place.
#[test]
fn holds_says_whether_a_place_is_on_whoever_holds_it() {
    let r = Rig::new("board");
    let mut downs = Downs::default();
    let (keys, pads) = (r.controls[0].clone(), r.controls[1].clone());
    assert!(!downs.holds("keys", None, "trigger:0"), "nothing is down yet");
    downs.observe(&keys, &note(60, true), Source::Other);
    downs.observe(&keys, &note(60, true), Source::Other);
    assert!(downs.holds("keys", None, "trigger:0"));
    assert!(!downs.holds("keys", None, "trigger:1"), "another place");
    assert!(!downs.holds("keys", Some("k"), "trigger:0"), "another instance");
    assert!(!downs.holds("pads", None, "trigger:0"), "another Control");
    downs.observe(&keys, &note(60, false), Source::Other);
    assert!(downs.holds("keys", None, "trigger:0"), "a second holder remains");
    downs.observe(&keys, &note(60, false), Source::Other);
    assert!(!downs.holds("keys", None, "trigger:0"), "the last holder let go");
    downs.observe(
        &pads,
        &Record::new()
            .with("latch", Field::Bool(true))
            .with("tap", Field::Bool(false)),
        Source::Other,
    );
    assert!(downs.holds("pads", None, "button:latch"));
    assert!(!downs.holds("pads", None, "button:tap"));
}

/// The Rig's `pads` Control with each button also on the gamepad: `latch` on keyA and pad button 0, `tap` on keyB and pad
/// button 1, so one button can be held by a key and a pad at once.
fn both_ways_pads(base: &Control) -> Control {
    let mut c = base.clone();
    let Kind::Buttons { buttons, keys, .. } = &c.kind else {
        panic!("the Rig's second Control is a buttons Control")
    };
    c.kind = Kind::Buttons {
        buttons: buttons.clone(),
        keys: keys.clone(),
        gamepad: (0..buttons.len() as i64).collect(),
    };
    c
}

fn pad(buttons: &[bool]) -> Pad {
    Pad {
        buttons: buttons.to_vec(),
        axes: vec![],
    }
}

/// A button held by a key and a pad together is one hold, as a trigger place held by several sources is: the first holder's
/// down is the run's, a second holder adds nothing it is told, and only the last up is the release (leaf 1D6wCS).
#[test]
fn a_button_held_by_a_key_and_a_pad_is_released_by_its_last_holder() {
    let r = Rig::new("board");
    let mut downs = Downs::default();
    let pads = both_ways_pads(&r.controls[1]);
    let mut keys = KeyState::owned(vec![pads.clone()], declared_key_map(std::slice::from_ref(&pads)));
    keys.unlock();
    let Pressed::Record { record: held, .. } = keys.press("KeyB", true) else {
        panic!("the key plays the button")
    };
    assert!(
        downs.observe(&pads, &held, Source::Key),
        "the first holder's down is the run's"
    );
    let on = pad(&[false, true]);
    let reading = gamepad_records(&pads, &on, None);
    assert_eq!(reading.len(), 1, "the pad's press makes a record: {reading:?}");
    assert!(
        !downs.observe(&pads, &reading[0], Source::Device),
        "another holder of a button held tells the run nothing"
    );
    assert!(downs.holds("pads", None, "button:tap"));
    // the pad lets go: the key still holds the button, so nothing is released
    let off = pad(&[false, false]);
    let reading = gamepad_records(&pads, &off, Some(&on));
    assert_eq!(reading.len(), 1, "the pad's release makes a record: {reading:?}");
    let said = downs.observe(&pads, &reading[0], Source::Device);
    assert!(downs.holds("pads", None, "button:tap"), "the key still holds it");
    assert!(
        !said,
        "the pad's up cuts nothing while the key holds it: the run is not told of a release"
    );
    // the key lets go: the last holder's up is the release
    let Pressed::Record { record: let_go, .. } = keys.press("KeyB", false) else {
        panic!("the key's up plays the button")
    };
    assert!(
        downs.observe(&pads, &let_go, Source::Key),
        "the last holder's up is the release"
    );
    assert!(!downs.holds("pads", None, "button:tap"), "no holder remains");
}

/// A holder that presses twice is one holder, the way a trigger place is kept from counting one press twice: a key repeat
/// and a pad reading that repeats a button down send no record at all, so one up from each holder is the release.
#[test]
fn a_button_pressed_twice_by_one_holder_is_released_by_one_up() {
    let r = Rig::new("board");
    let mut downs = Downs::default();
    let pads = both_ways_pads(&r.controls[1]);
    let mut keys = KeyState::owned(vec![pads.clone()], declared_key_map(std::slice::from_ref(&pads)));
    keys.unlock();
    let Pressed::Record { record: held, .. } = keys.press("KeyB", true) else {
        panic!("the key plays the button")
    };
    assert!(downs.observe(&pads, &held, Source::Key));
    assert_eq!(keys.press("KeyB", true), Pressed::Nothing, "a key repeat sends nothing");
    let on = pad(&[false, true]);
    let first = gamepad_records(&pads, &on, None);
    assert_eq!(first.len(), 1, "the pad's press makes a record: {first:?}");
    assert!(!downs.observe(&pads, &first[0], Source::Device));
    let same = pad(&[false, true]);
    assert_eq!(
        gamepad_records(&pads, &same, Some(&on)),
        Vec::<Record>::new(),
        "a pad reading that repeats a button down sends nothing"
    );
    // one up from each holder is the release: the pad's, then the key's
    let off = pad(&[false, false]);
    let reading = gamepad_records(&pads, &off, Some(&same));
    assert_eq!(reading.len(), 1, "the pad's release makes a record: {reading:?}");
    assert!(
        !downs.observe(&pads, &reading[0], Source::Device),
        "the key still holds it"
    );
    assert!(downs.holds("pads", None, "button:tap"));
    let Pressed::Record { record: let_go, .. } = keys.press("KeyB", false) else {
        panic!("the key's up plays the button")
    };
    assert!(downs.observe(&pads, &let_go, Source::Key));
    assert!(!downs.holds("pads", None, "button:tap"), "one holder, one up");
}

/// One source that sends a button down twice holds it once (leaf 1D6wCS): a button's holder is a source, not a record, so the
/// source's up is the release however many times its record said the button was down.
#[test]
fn a_source_that_sends_a_button_down_twice_holds_it_once() {
    let r = Rig::new("board");
    let mut downs = Downs::default();
    let pads = both_ways_pads(&r.controls[1]);
    let held = Record::new()
        .with("latch", Field::Bool(false))
        .with("tap", Field::Bool(true));
    assert!(downs.observe(&pads, &held, Source::Key), "the down is the run's");
    assert!(
        !downs.observe(&pads, &held, Source::Key),
        "a source's own second down tells the run nothing"
    );
    let up = Record::new()
        .with("latch", Field::Bool(false))
        .with("tap", Field::Bool(false));
    assert!(downs.observe(&pads, &up, Source::Key), "the source's up is the release");
    assert!(!downs.holds("pads", None, "button:tap"), "the source let go");
}
