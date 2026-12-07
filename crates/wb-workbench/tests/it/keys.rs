//! Keys on the page's Controls (leaf 4jWnye, stage 3): two Controls claiming one key are S129 (an error) when the file's
//! answer is wanted and either is played automatically, S121 (a warning) when every claimant is written or one part's package
//! chose it; and a wire that only repeats the automatic one is S130. The packages are made for these rules (a lamp's and a
//! fan's switches), none a founding example's.

use crate::common;
use bench_check::MemorySources;
use common::*;

/// Two switches, `power` on G and `mode` on M.
const LAMP: &str = r#"bench 1
use "view" { Node, View, el, text }

record Flip { value: bool }

export builder Lamp {
  label: String = "",
}

record State { on: bool }

pub language Lamp {
  fn init(p: Lamp) -> State { return State(on: false) }
  fn step(st: inout State, p: Lamp, power: [Flip max 4], mode: [Flip max 4]) { st.on = !st.on }
  fn text(st: State, p: Lamp) -> String { return "{p.label}" }
}

pub ui Lamp {
  /// Power
  control power = .toggle(keys: [.keyG])
  /// Mode
  control mode = .toggle(keys: [.keyM])
}
"#;

/// Two switches that share the key W: the package's own choice.
const TWIN: &str = r#"bench 1
use "view" { Node, View, el, text }

record Flip { value: bool }

export builder Twin {
  label: String = "",
}

record State { on: bool }

pub language Twin {
  fn init(p: Twin) -> State { return State(on: false) }
  fn step(st: inout State, p: Twin, left: [Flip max 4], right: [Flip max 4]) { st.on = !st.on }
  fn text(st: State, p: Twin) -> String { return "{p.label}" }
}

pub ui Twin {
  /// Left
  control left = .toggle(keys: [.keyW])
  /// Right
  control right = .toggle(keys: [.keyW])
}
"#;

fn compose_with(parts: &str, steps: &str) -> wb_workbench::Composition {
    let sources = MemorySources::new()
        .with_package("lamp", LAMP)
        .with_package("twin", TWIN);
    let lets: String = [
        ("a", "let a = Lamp().label(\"a\")\n"),
        ("b", "let b = Lamp().label(\"b\")\n"),
        ("t", "let t = Twin()\n"),
    ]
    .iter()
    .filter(|(n, _)| parts.contains(&format!(".part({n})")))
    .map(|(_, l)| *l)
    .collect();
    let shown = if parts.contains(".part(a)") { "a" } else { "t" };
    let text = format!(
        "bench 1\nuse \"workbench\" {{ Workbench }}\nuse \"lamp\" {{ Lamp }}\nuse \"twin\" {{ Twin }}\n\
         {lets}pub let w = Workbench()\n{parts}{steps}\n  .show({shown})\n"
    );
    compose_in(&sources, &text, "w")
}

fn two_lamps(steps: &str) -> wb_workbench::Composition {
    compose_with("  .part(a)\n  .part(b)\n", steps)
}

#[test]
fn one_part_alone_on_the_page_has_no_clash() {
    clean(&compose_with("  .part(a)\n", ""));
}

#[test]
fn s129_two_parts_of_one_package_claim_the_same_keys_and_the_file_says_nothing() {
    let c = two_lamps("");
    assert!(codes(&c).iter().all(|c| c == "S129"), "{}", describe(&c));
    refused(&c, "S129", "KeyG");
    refused(&c, "S129", "`a.power`");
    refused(&c, "S129", ".hide(b.in.power)");
    assert!(c.record.is_none(), "an error stops the composition");
}

#[test]
fn sharing_the_clashing_controls_answers_it() {
    clean(&two_lamps(
        "  .wire(from: page.out.power, to: a.in.power)\n  .wire(from: page.out.power, to: b.in.power)\n  .hide(b.in.mode)",
    ));
}

#[test]
fn hiding_one_of_the_clashing_controls_answers_it() {
    clean(&two_lamps("  .hide(b.in.power)\n  .hide(b.in.mode)"));
}

#[test]
fn s121_writing_each_ones_own_wire_accepts_that_the_first_part_takes_the_key() {
    let c = two_lamps(
        "  .wire(from: page.out[\"a.power\"], to: a.in.power)\n  .wire(from: page.out[\"b.power\"], to: b.in.power)\n  .wire(from: page.out[\"a.mode\"], to: a.in.mode)\n  .wire(from: page.out[\"b.mode\"], to: b.in.mode)",
    );
    assert!(c.record.is_some(), "a warning does not stop it: {}", describe(&c));
    let warned: Vec<String> = codes(&c);
    assert!(warned.iter().any(|c| c == "S121"), "{}", describe(&c));
    assert!(
        warned.iter().all(|c| c == "S121"),
        "no S129 and no S130: {}",
        describe(&c)
    );
    refused(&c, "S121", "`a.power`");
}

#[test]
fn s121_alone_when_one_package_gave_two_controls_one_key() {
    let c = compose_with("  .part(t)\n", "");
    assert_eq!(codes(&c), ["S121"], "{}", describe(&c));
    refused(&c, "S121", "KeyW");
    assert!(c.record.is_some());
}

#[test]
fn s130_a_wire_that_only_repeats_the_automatic_one_is_a_warning() {
    let c = compose_with("  .part(a)\n", "  .wire(from: page.out[\"a.power\"], to: a.in.power)");
    only(&c, "S130", "a.power");
    assert!(c.record.is_some());
}

#[test]
fn s130_a_shared_name_that_reaches_one_input_and_nothing_else() {
    let c = compose_with("  .part(a)\n", "  .wire(from: page.out.power, to: a.in.power)");
    only(&c, "S130", "page.out.power");
}

#[test]
fn a_wire_with_a_second_target_says_more_than_the_automatic_one() {
    clean(&two_lamps(
        "  .wire(from: page.out.power, to: a.in.power)\n  .wire(from: page.out.power, to: b.in.power)\n  .hide(b.in.mode)",
    ));
}
