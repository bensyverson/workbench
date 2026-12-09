//! An integer `.number` Control (`[control.kinds]`, Ben 2026-12-06): `{ value: int in <lo>...<hi> }`
//! is an integer knob or slider. Its step is whole (1 when left out) and every record it sends is
//! whole: keys nudge by the step, MIDI and a gamepad axis round, the generated view draws a step-1
//! input, and the literal written is an `int`. Over an FM synth's voice count and a sequencer's step
//! count, not a founding example.

use bench_check::{Checked, UiEntryKind, check_source};
use bench_eval::{Budget, Program};
use wb_abi::Event;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_ui::control_input::{Routed, route};
use wb_ui::controls::{Control, Field, Kind, Record};
use wb_ui::controls_view::{controls_view, options_of, value_of};
use wb_ui::devices::{Pad, gamepad_records, midi_records};
use wb_ui::dom::DomNode;
use wb_ui::keys::{KeyState, Pressed, key_map};
use wb_ui::lower::Options;
use wb_ui::play::{Literal, literal_of};
use wb_ui::view::View;

/// A range input's id, min, max and step.
type Range = (u32, Option<String>, Option<String>, Option<String>);

const SOURCE: &str = "bench 1
use view { Node, View, el }
record Voices { value: int in 1...16 = 4 }
record Steps { value: int in 2...64 = 16 }
record Ratio { value: f64 in 0.5...8.0 = 1.0 }
record St { n: int }
pub builder Synth { title: String, voices: int in 1...16 = 4 }
pub language Synth {
  fn init(p: Synth) -> St { return St(n: 0) }
  fn step(st: inout St, p: Synth, voices: [Voices max 4], steps: [Steps max 4], ratio: [Ratio max 4]) {}
  fn text(st: St, p: Synth) -> String { return p.title }
}
pub ui Synth {
  control voices = .number(keys: .(down: [.minus], up: [.equal]), midi: .(cc: 20))
  control steps = .number(step: 4.0, look: .knob, keys: .(down: [.bracketLeft], up: [.bracketRight]), axis: 1)
  control ratio = .number(step: 0.25)
}
pub let a = Synth().title(\"s\").voices(4)
";

fn checked() -> Checked {
    let c = check_source(SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

fn controls(c: &Checked) -> Vec<Control> {
    let mut p = Program::build(c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    let names: Vec<String> = p
        .ui_items()
        .iter()
        .filter(|i| i.entry.kind == UiEntryKind::Control)
        .map(|i| i.entry.name.clone())
        .collect();
    names
        .iter()
        .map(|n| {
            let d = p.control_decl(p.ui_items()[0].root, n).unwrap().unwrap();
            Control::read(c, &d).unwrap_or_else(|| panic!("{n} reads"))
        })
        .collect()
}

fn get<'a>(cs: &'a [Control], n: &str) -> &'a Control {
    cs.iter().find(|c| c.name == n).unwrap()
}

fn rec(v: Field) -> Record {
    Record::new().with("value", v)
}

#[test]
fn an_int_number_reads_with_its_whole_range_and_first_value() {
    let cs = controls(&checked());
    assert!(matches!(get(&cs, "voices").kind, Kind::Number { .. }));
    assert_eq!(get(&cs, "voices").value_range(), Some((1.0, 16.0)));
    assert_eq!(get(&cs, "voices").first_value(), Some(Field::Int(4)));
    assert!(get(&cs, "voices").judge(&rec(Field::Int(9))).is_ok());
    assert!(get(&cs, "voices").judge(&rec(Field::Int(17))).is_err());
    assert!(get(&cs, "voices").judge(&rec(Field::Num(2.5))).is_err());
}

#[test]
fn check_keys_nudge_an_int_by_one_or_by_its_whole_step() {
    let cs = controls(&checked());
    let map = key_map(&cs, &[]).unwrap();
    let mut k = KeyState::new(&cs, map);
    k.unlock();
    let mut sent = Vec::new();
    for (code, down) in [
        ("Equal", true),
        ("Equal", true),
        ("Minus", true),
        ("BracketRight", true),
        ("BracketRight", true),
    ] {
        if let Pressed::Record { control, record } = k.press(code, down) {
            sent.push((cs[control].name.clone(), record.json()));
        }
    }
    let want: Vec<(String, String)> = [
        ("voices", r#"{"value":5}"#),
        ("voices", r#"{"value":6}"#),
        ("voices", r#"{"value":5}"#),
        ("steps", r#"{"value":20}"#),
        ("steps", r#"{"value":24}"#),
    ]
    .iter()
    .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
    .collect();
    assert_eq!(
        sent, want,
        "from each Control's first value (4 and 16): a left-out step is 1, a declared one whole"
    );
}

#[test]
fn a_key_nudge_with_no_step_on_a_wide_int_range_is_still_one() {
    let cs = controls(&checked());
    let steps = get(&cs, "steps").clone();
    let mut wide = Control::new(
        "w",
        Kind::Number {
            step: None,
            curve: Default::default(),
            look: Default::default(),
            down: vec!["Minus".into()],
            up: vec!["Equal".into()],
            axis: None,
            midi: None,
        },
        steps.schema.clone(),
    )
    .with_first(Field::Int(10));
    wide.label = "w".into();
    let cs = vec![wide];
    let mut k = KeyState::new(&cs, key_map(&cs, &[]).unwrap());
    k.unlock();
    let Pressed::Record { record, .. } = k.press("Equal", true) else {
        panic!()
    };
    assert_eq!(
        record.json(),
        r#"{"value":11}"#,
        "(hi - lo) / 100 would be 0.62: a whole step is 1"
    );
}

#[test]
fn midi_and_a_gamepad_axis_send_whole_values_inside_the_range() {
    let cs = controls(&checked());
    let voices = get(&cs, "voices");
    for v in 0..=127u8 {
        let r = &midi_records(voices, &[0xb0, 20, v])[0];
        assert!(matches!(r.get("value"), Some(Field::Int(_))), "cc {v}: {r:?}");
        voices.judge(r).unwrap_or_else(|e| panic!("cc {v}: {e:?}"));
    }
    assert_eq!(
        midi_records(voices, &[0xb0, 20, 0])[0].get("value"),
        Some(&Field::Int(1))
    );
    assert_eq!(
        midi_records(voices, &[0xb0, 20, 127])[0].get("value"),
        Some(&Field::Int(16))
    );
    let steps = get(&cs, "steps");
    let pad = Pad {
        buttons: vec![],
        axes: vec![0.0, 1.0],
    };
    let r = gamepad_records(steps, &pad, None);
    assert_eq!(r[0].get("value"), Some(&Field::Int(64)));
}

#[test]
fn the_literal_written_is_a_whole_number_on_the_step_grid() {
    let cs = controls(&checked());
    assert_eq!(
        literal_of(get(&cs, "voices"), &rec(Field::Int(7))),
        Some(Literal::Int(7))
    );
    assert_eq!(
        literal_of(get(&cs, "voices"), &rec(Field::Num(6.6))),
        Some(Literal::Int(7)),
        "a left-out step is 1"
    );
    // a step of 4 from the range's start of 2: 2, 6, 10, ...
    assert_eq!(
        literal_of(get(&cs, "steps"), &rec(Field::Int(9))),
        Some(Literal::Int(10))
    );
    // a step of 0.25 on a whole place is not a whole step: the whole step is 1
    let Kind::Number { step, .. } = &get(&cs, "ratio").kind else {
        panic!()
    };
    assert_eq!(*step, Some(0.25));
}

fn drawn(cs: &[Control]) -> View {
    let shown = |_: &str, _: Option<&str>| None;
    let node = controls_view(cs, &shown);
    let value = value_of(cs, &shown);
    let options = options_of(cs, &shown);
    let mut view = View::new(7, VIEW_NODE_BASE, 100_000);
    view.render(
        &node,
        None,
        &Options {
            value_of: Some(&value),
            options_of: Some(&options),
            ..Options::default()
        },
    )
    .unwrap();
    view
}

#[test]
fn the_generated_view_draws_an_int_number_as_a_step_one_input_and_sends_a_whole_record() {
    let c = checked();
    let cs = controls(&c);
    let view = drawn(&cs);
    let mut ranges = Vec::new();
    fn walk(n: &DomNode, out: &mut Vec<Range>) {
        if n.attrs.get("type").map(String::as_str) == Some("range") {
            out.push((
                n.id,
                n.attrs.get("min").cloned(),
                n.attrs.get("max").cloned(),
                n.attrs.get("step").cloned(),
            ));
        }
        n.kids.iter().for_each(|k| walk(k, out));
    }
    walk(view.dom().unwrap(), &mut ranges);
    let steps_of: Vec<_> = ranges
        .iter()
        .map(|(_, a, b, s)| (a.clone(), b.clone(), s.clone()))
        .collect();
    let s = |x: &str| Some(x.to_owned());
    assert_eq!(
        steps_of,
        vec![
            (s("1"), s("16"), s("1")),
            (s("2"), s("64"), s("4")),
            (s("0.5"), s("8"), s("0.25")),
        ],
        "an int with no step gets 1, a step of 4 stays 4, a float keeps its own"
    );
    let ev = Event {
        node: ranges[0].0,
        target: ranges[0].0,
        kind: event::CHANGE_VALUE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: "9".into(),
        under: Vec::new(),
    };
    let Some(Routed::Control { record, .. }) = route(&c, &view, &cs, &ev).unwrap() else {
        panic!()
    };
    assert_eq!(record.json(), r#"{"value":9}"#);
}

/// Only a `.number` int Control rounds what a native input sends (JT8iIh): a view's own record Control with an `int`
/// field has the typed 2.5 refused by its judge, not turned into 3. A tie goes up, as `round_number`'s does.
#[test]
fn only_a_number_int_control_rounds_an_input_and_a_tie_goes_up() {
    use wb_ui::control_input::fit;
    let cs = controls(&checked());
    let number = get(&cs, "voices");
    assert_eq!(fit(number, Field::Num(2.5)), Field::Int(3));
    assert_eq!(
        fit(number, Field::Num(-2.5)),
        Field::Int(-2),
        "a tie goes up, as round_number's does"
    );
    assert_eq!(fit(number, Field::Num(2.4)), Field::Int(2));
    let mut record = number.clone();
    record.kind = Kind::Record;
    assert_eq!(
        fit(&record, Field::Num(2.5)),
        Field::Num(2.5),
        "left for the judge to refuse"
    );
}
