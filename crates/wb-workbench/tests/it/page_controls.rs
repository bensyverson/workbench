//! `[wb.page-controls]` (leaf 4jWnye, stage 3): the page plays every Control a part's `ui` block declares; `page.out.<control>`
//! shares one between parts, `.hide` takes one away. S111 (a Control no part declares), S119 (one Control declared two ways
//! by the parts it plays), S102 (a hide that hides nothing, hides twice, or hides what a page wire feeds; a page wire into a
//! slider). The parts are two packages of Controls made for these rules, none a founding example's.

use crate::common;
use bench_check::MemorySources;
use common::*;
use wb_workbench::PageControlRec;

const PADS: &str = r#"bench 1
use "view" { Node, View, el, text }

record Level { value: f64 in 0...1 }

export builder Pads {
  gain: Param<f64>,
}

record State {
  out total: f64,
  n: int,
}

pub language Pads {
  fn init(p: Pads) -> State { return State(total: 0.0, n: 0) }
  fn step(st: inout State, p: Pads, nudge: [Level max 4], shove: [Level max 4], plain: [Level max 4]) { st.n += 1 }
  fn text(st: State, p: Pads) -> String { return "pads {st.n}" }
}

pub ui Pads {
  /// Nudge
  control nudge = .number(look: .slider)
  /// Shove
  control shove = .number(look: .knob)
}
"#;

/// Declares `nudge` another way than `Pads` does.
const FIELDS: &str = r#"bench 1
use "view" { Node, View, el, text }

record Level { value: f64 in 0...1 }

export builder Fields {
  gain: Param<f64>,
}

record State {
  n: int,
}

pub language Fields {
  fn init(p: Fields) -> State { return State(n: 0) }
  fn step(st: inout State, p: Fields, nudge: [Level max 4]) { st.n += 1 }
  fn text(st: State, p: Fields) -> String { return "fields {st.n}" }
}

pub ui Fields {
  /// Nudge
  control nudge = .number(look: .field)
}
"#;

fn sources() -> MemorySources {
    MemorySources::new()
        .with_package("pads", PADS)
        .with_package("fields", FIELDS)
}

fn file(steps: &str) -> wb_workbench::Composition {
    let text = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"pads\" {{ Pads }}\nuse \"fields\" {{ Fields }}\n\
         let slider = param(0.5, in: 0.0...1.0)\n\
         let p = Pads().gain(slider)\nlet q = Pads().gain(param(0.5, in: 0.0...1.0))\nlet r = Fields().gain(param(0.5, in: 0.0...1.0))\n\
         pub let w = Workbench()\n  .part(p)\n  .part(q)\n  .part(r)\n{steps}\n  .show(p)\n"
    );
    compose_in(&sources(), &text, "w")
}

fn rec(c: &wb_workbench::Composition) -> Vec<PageControlRec> {
    c.record.as_ref().expect("a record").page_controls.clone()
}

#[test]
fn a_part_with_no_wire_keeps_its_own_controls_and_the_record_says_none_are_shared() {
    let c = file("");
    clean(&c);
    assert!(rec(&c).is_empty());
    assert!(c.record.as_ref().unwrap().hidden.is_empty());
}

#[test]
fn page_out_shares_one_control_between_the_parts_it_names() {
    let c = file("  .wire(from: page.out.nudge, to: p.in.nudge)\n  .wire(from: page.out.nudge, to: q.in.nudge)");
    clean(&c);
    assert_eq!(
        rec(&c),
        vec![PageControlRec {
            name: "nudge".into(),
            control: "nudge".into(),
            owner: "p".into(),
            targets: vec!["p.nudge".into(), "q.nudge".into()],
        }]
    );
}

#[test]
fn a_shared_control_may_have_a_name_of_its_own_and_play_another_input() {
    let c = file("  .wire(from: page.out.nudge, to: p.in.shove)");
    clean(&c);
    assert_eq!(rec(&c)[0].targets, vec!["p.shove".to_owned()]);
}

#[test]
fn s111_a_page_control_no_part_declares() {
    only(
        &file("  .wire(from: page.out.zap, to: p.in.nudge)"),
        "S111",
        "nudge, shove",
    );
}

#[test]
fn s119_one_shared_control_declared_two_ways() {
    only(
        &file("  .wire(from: page.out.nudge, to: p.in.nudge)\n  .wire(from: page.out.nudge, to: r.in.nudge)"),
        "S119",
        "`p` and `r`",
    );
}

#[test]
fn hide_takes_a_control_away() {
    let c = file("  .hide(p.in.nudge)");
    clean(&c);
    assert_eq!(c.record.as_ref().unwrap().hidden, vec!["p.nudge".to_owned()]);
}

#[test]
fn s102_hiding_an_input_no_control_plays() {
    only(&file("  .hide(p.in.plain)"), "S102", "plain");
}

#[test]
fn s102_hiding_one_input_twice() {
    only(&file("  .hide(p.in.nudge)\n  .hide(p.in.nudge)"), "S102", "twice");
}

#[test]
fn s102_hiding_an_input_a_page_wire_feeds() {
    // the wire also only repeats the automatic one (S130, a warning, since S130 is built)
    let c = file("  .wire(from: page.out.nudge, to: p.in.nudge)\n  .hide(p.in.nudge)");
    assert_eq!(codes(&c), ["S102", "S130"], "{}", describe(&c));
    refused(&c, "S102", "feeds");
}

#[test]
fn s102_a_page_wire_into_a_slider() {
    only(&file("  .wire(from: page.out.nudge, to: slider)"), "S102", "slider");
}

#[test]
fn s112_an_input_a_page_wire_and_a_part_wire_both_feed() {
    refused(
        &file("  .wire(from: page.out.nudge, to: p.in.plain)\n  .wire(from: q.out.total, to: p.in.plain)"),
        "S112",
        "plain",
    );
}

/// A Control plays records of the input it is declared for (`Level`); an input of another record (`Other`) refuses them.
#[test]
fn a_page_wire_into_an_input_of_another_record_type_is_refused() {
    let pads2 = PADS
        .replace("plain: [Level max 4]", "plain: [Other max 4]")
        .replace("record Level", "record Other { k: int }\nrecord Level");
    let s = MemorySources::new()
        .with_package("pads", &pads2)
        .with_package("fields", FIELDS);
    let text = "bench 1\nuse \"workbench\" { Workbench }\nuse \"pads\" { Pads }\nuse \"fields\" { Fields }\n\
         let p = Pads().gain(param(0.5, in: 0.0...1.0))\npub let w = Workbench()\n  .part(p)\n  .wire(from: page.out.nudge, to: p.in.plain)\n  .show(p)\n";
    let c = compose_in(&s, text, "w");
    refused(&c, "S202", "plain");
}

#[test]
fn a_parts_own_control_feeds_another_part_by_its_page_name() {
    let c = file("  .wire(from: page.out[\"p.nudge\"], to: q.in.shove)");
    clean(&c);
    assert_eq!(
        rec(&c),
        vec![PageControlRec {
            name: "p.nudge".into(),
            control: "nudge".into(),
            owner: "p".into(),
            targets: vec!["p.nudge".into(), "q.shove".into()],
        }]
    );
}

#[test]
fn a_scoped_wire_into_the_owners_own_input_adds_no_second_target() {
    // it says only what the automatic Control does (S130, a warning)
    let c = file("  .wire(from: page.out[\"p.nudge\"], to: p.in.nudge)");
    only(&c, "S130", "p.in.nudge");
    assert_eq!(rec(&c)[0].targets, vec!["p.nudge".to_owned()]);
}

#[test]
fn hiding_the_owners_input_keeps_the_control_for_the_wire() {
    let c = file("  .hide(p.in.nudge)\n  .wire(from: page.out[\"p.nudge\"], to: q.in.shove)");
    clean(&c);
    assert_eq!(rec(&c)[0].targets, vec!["q.shove".to_owned()]);
    assert_eq!(c.record.as_ref().unwrap().hidden, vec!["p.nudge".to_owned()]);
}

#[test]
fn s111_a_scoped_name_no_part_declares_lists_the_ones_there_are() {
    only(
        &file("  .wire(from: page.out[\"p.zap\"], to: q.in.shove)"),
        "S111",
        "page.out[\"p.nudge\"]",
    );
}
