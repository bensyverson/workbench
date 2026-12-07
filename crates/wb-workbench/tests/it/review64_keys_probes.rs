//! Review probes (rev64-keys) for b60773f4: scoped `page.out["<part>.<control>"]` wires, and extents.

use crate::common;
use bench_check::MemorySources;
use common::*;

const PADS: &str = r#"bench 1
use "view" { Node, View, el, text }

record Other { k: int }
record Level { value: f64 in 0...1 }

export builder Pads {
  gain: Param<f64>,
}

record State {
  n: int,
}

pub language Pads {
  fn init(p: Pads) -> State { return State(n: 0) }
  fn step(st: inout State, p: Pads, nudge: [Level max 4], shove: [Level max 4], plain: [Other max 4]) { st.n += 1 }
  fn text(st: State, p: Pads) -> String { return "pads {st.n}" }
}

pub ui Pads {
  /// Nudge
  control nudge = .number(look: .slider)
  /// Shove
  control shove = .number(look: .knob)
}
"#;

fn file(steps: &str) -> wb_workbench::Composition {
    let s = MemorySources::new().with_package("pads", PADS);
    let text = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"pads\" {{ Pads }}\n\
         let p = Pads().gain(param(0.5, in: 0.0...1.0))\nlet q = Pads().gain(param(0.5, in: 0.0...1.0))\n\
         pub let w = Workbench()\n  .part(p)\n  .part(q)\n{steps}\n  .show(p)\n"
    );
    compose_in(&s, &text, "w")
}

/// The unscoped wire into `plain` (another record type) is S202; the scoped one must not feed it either.
#[test]
fn a_scoped_wire_into_another_record_type_is_refused() {
    let c = file("  .wire(from: page.out[\"p.nudge\"], to: q.in.plain)");
    refused(&c, "S202", "plain");
}

/// An input a shared page wire feeds is not also played by a part's own scoped Control.
#[test]
fn a_scoped_control_does_not_also_play_an_input_another_page_wire_feeds() {
    let c = file("  .wire(from: page.out.shove, to: p.in.nudge)\n  .wire(from: page.out[\"p.nudge\"], to: q.in.shove)");
    let recs = c.record.as_ref().expect("a record").page_controls.clone();
    let mut fed: Vec<String> = recs.iter().flat_map(|r| r.targets.clone()).collect();
    fed.sort();
    let n = fed.len();
    fed.dedup();
    assert_eq!(n, fed.len(), "an input played by two Controls: {recs:?}");
}

/// A scoped wire to a part that does not exist.
#[test]
fn probe_scoped_nonexistent_part_refused() {
    let c = file("  .wire(from: page.out[\"zz.nudge\"], to: q.in.shove)");
    refused(&c, "S111", "zz.nudge");
}

const LAMP: &str = r#"bench 1
use "view" { Node, View, el, text }

record Flip { value: bool }

export builder Lamp {
  label: String = "",
}

record State { on: bool }

pub language Lamp {
  fn init(p: Lamp) -> State { return State(on: false) }
  fn step(st: inout State, p: Lamp, power: [Flip max 4], flips: inout [Flip max 4]) { st.on = !st.on }
  fn text(st: State, p: Lamp) -> String { return "{p.label}" }
}

pub ui Lamp {
  /// Power
  control power = .toggle(keys: [.keyG])
}
"#;

/// An input a part's output feeds has no Control, so it holds no key: `b.power` is a's only claimant of G.
#[test]
fn a_part_fed_input_holds_no_key() {
    let sources = MemorySources::new().with_package("lamp", LAMP);
    let text = "bench 1\nuse \"workbench\" { Workbench }\nuse \"lamp\" { Lamp }\n\
         let a = Lamp()\nlet b = Lamp()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .wire(from: a.out.flips, to: b.in.power)\n  .show(a)\n";
    let c = compose_in(&sources, text, "w");
    println!("{}", describe(&c));
    clean(&c);
}

/// A page wire with an option says more than the automatic one: S130 must not call it redundant.
#[test]
fn s130_not_for_a_page_wire_with_an_option() {
    let sources = MemorySources::new().with_package("lamp", LAMP);
    let text = "bench 1\nuse \"workbench\" { Workbench }\nuse \"lamp\" { Lamp }\n\
         let a = Lamp()\npub let w = Workbench()\n  .part(a)\n  .wire(from: page.out.power, to: a.in.power, delay: true)\n  .show(a)\n";
    let c = compose_in(&sources, text, "w");
    assert!(!codes(&c).contains(&"S130".to_owned()), "{}", describe(&c));
}

/// A page plays an input directly, so there is no producer to delay or to overflow a queue: the option is refused, not dropped.
#[test]
fn a_page_wire_option_is_refused() {
    let sources = MemorySources::new().with_package("lamp", LAMP);
    for (option, what) in [("delay: true", "delay"), ("overflow: .keepLast", "overflow")] {
        let text = format!(
            "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"lamp\" {{ Lamp }}\n\
             let a = Lamp()\npub let w = Workbench()\n  .part(a)\n  .wire(from: page.out.power, to: a.in.power, {option})\n  .show(a)\n"
        );
        let c = compose_in(&sources, &text, "w");
        refused(&c, "S102", what);
        assert!(!codes(&c).contains(&"S130".to_owned()), "{}", describe(&c));
    }
}

/// With no option the same wire is still redundant.
#[test]
fn a_plain_page_wire_is_still_s130() {
    let sources = MemorySources::new().with_package("lamp", LAMP);
    let text = "bench 1\nuse \"workbench\" { Workbench }\nuse \"lamp\" { Lamp }\n\
         let a = Lamp()\npub let w = Workbench()\n  .part(a)\n  .wire(from: page.out.power, to: a.in.power)\n  .show(a)\n";
    let c = compose_in(&sources, text, "w");
    assert!(codes(&c).contains(&"S130".to_owned()), "{}", describe(&c));
}

const SHEET: &str = r#"bench 1
use "view" { Node, View, Extent, el, text }

frame Page: 2

export builder Sheet {
  width: f64 = 10.0,
}

record State { n: int }

pub language Sheet {
  fn init(p: Sheet) -> State { return State(n: 0) }
  fn step(st: inout State, p: Sheet) { st.n += 1 }
  fn text(st: State, p: Sheet) -> String { return "sheet" }
}

pub ui Sheet {
  frame Page(st: State, p: Sheet) -> Extent { return Extent(min: vec2(0.0, 0.0), max: vec2(p.width / 0.0, 10.0)) }
  /// Ink
  fn ink(st: State, p: Sheet, v: View) -> Node @ Page { return el(.svg, .(), []) }
}
"#;

/// An infinite extent has no size to fit to: a scale of NaN or zero reaches the placement.
#[test]
fn an_infinite_extent_is_refused() {
    let sources = MemorySources::new().with_package("sheet", SHEET);
    let text = "bench 1\nuse \"workbench\" { Workbench }\nuse \"sheet\" { Sheet }\n\
         let a = Sheet()\nlet b = Sheet()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .edge(from: a.frame.Page, to: b.frame.Page, word: .fit)\n  .show(a)\n";
    let c = compose_in(&sources, text, "w");
    println!("{}", describe(&c));
    refused(&c, "S256", "extent");
}
