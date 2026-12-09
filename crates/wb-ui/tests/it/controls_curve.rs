//! A `.number(curve: .log)` Control's on-screen slider moves on its curve (`[control.devices]`, `[param.curve]`): the
//! range input's travel is the curve's, the number field beside it holds the value itself, and each reads and writes
//! through the one mapping the param sliders use (`param_slider`). Over a filter's cutoff (20 Hz to 20 kHz) and a
//! plot's spatial-frequency limit with a step, not a founding example.

use bench_check::{Checked, UiEntryKind, check_source};
use bench_eval::{Budget, Program};
use wb_abi::Event;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_ui::control_input::{Routed, route};
use wb_ui::controls::Control;
use wb_ui::controls_view::{controls_view, options_of, value_of};
use wb_ui::dom::DomNode;
use wb_ui::lower::Options;
use wb_ui::view::View;

const SOURCE: &str = "bench 1
use view { Node, View, el }
record Cut { value: f64 in 20.0...20000.0 = 1000.0 }
record Reach { value: f64 in 10.0...400.0 = 100.0 }
record Gain { value: f64 in 0.0...10.0 = 2.0 }
record Whole { value: int in 1...1000 = 10 }
record St { n: int }
pub builder Filt { title: String }
pub language Filt {
  fn init(p: Filt) -> St { return St(n: 0) }
  fn step(st: inout St, p: Filt, cut: [Cut max 4], reach: [Reach max 4], gain: [Gain max 4], whole: [Whole max 4]) {}
  fn text(st: St, p: Filt) -> String { return p.title }
}
pub ui Filt {
  control cut = .number(curve: .log)
  control reach = .number(curve: .log, step: 5.0)
  control gain = .number(step: 0.5)
  control whole = .number(curve: .log)
}
pub let a = Filt().title(\"f\")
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
        .map(|n| Control::read(c, &p.control_decl(p.ui_items()[0].root, n).unwrap().unwrap()).unwrap())
        .collect()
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

/// What one input of the form has: its id, `min`, `max`, `step` and the `value` it shows.
#[derive(Debug, PartialEq)]
struct Input {
    id: u32,
    min: Option<String>,
    max: Option<String>,
    step: Option<String>,
    value: Option<String>,
}

/// The form's inputs of the type `ty`, in order.
fn inputs(view: &View, ty: &str) -> Vec<Input> {
    fn walk(n: &DomNode, ty: &str, out: &mut Vec<Input>) {
        if n.attrs.get("type").map(String::as_str) == Some(ty) {
            out.push(Input {
                id: n.id,
                min: n.attrs.get("min").cloned(),
                max: n.attrs.get("max").cloned(),
                step: n.attrs.get("step").cloned(),
                value: n.props.get("value").cloned(),
            });
        }
        n.kids.iter().for_each(|k| walk(k, ty, out));
    }
    let mut out = Vec::new();
    walk(view.dom().unwrap(), ty, &mut out);
    out
}

fn sent(c: &Checked, cs: &[Control], view: &View, node: u32, value: &str) -> String {
    let ev = Event {
        node,
        target: node,
        kind: event::CHANGE_VALUE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: Vec::new(),
    };
    let Some(Routed::Control { record, .. }) = route(c, view, cs, &ev).unwrap() else {
        panic!("no record for {value}")
    };
    record.json()
}

#[test]
fn a_log_controls_range_input_runs_along_the_curve_and_its_field_holds_the_value() {
    let cs = controls(&checked());
    let view = drawn(&cs);
    let ranges = inputs(&view, "range");
    let s = |x: &str| Some(x.to_owned());
    // the slider's travel is 0 to 1000 for the curve; the first value 1000 Hz of 20...20000 is 566.3 along it
    assert_eq!(
        (&ranges[0].min, &ranges[0].max, &ranges[0].step),
        (&s("0"), &s("1000"), &s("1"))
    );
    let at: f64 = ranges[0].value.as_ref().expect("a value").parse().unwrap();
    assert!((at - 566.3).abs() < 0.1, "{at}");
    // the number field keeps the value and the range itself
    let fields = inputs(&view, "number");
    assert_eq!((&fields[0].min, &fields[0].max), (&s("20"), &s("20000")));
    assert_eq!(fields[0].value, s("1000"));
}

#[test]
fn a_log_controls_slider_sends_the_value_at_its_travel_and_the_field_sends_what_was_typed() {
    let c = checked();
    let cs = controls(&c);
    let view = drawn(&cs);
    let (ranges, fields) = (inputs(&view, "range"), inputs(&view, "number"));
    // halfway along: the geometric mean of 20 and 20000, to four significant digits
    assert_eq!(sent(&c, &cs, &view, ranges[0].id, "500"), r#"{"value":632.5}"#);
    assert_eq!(sent(&c, &cs, &view, ranges[0].id, "0"), r#"{"value":20}"#);
    assert_eq!(sent(&c, &cs, &view, ranges[0].id, "1000"), r#"{"value":20000}"#);
    assert_eq!(sent(&c, &cs, &view, fields[0].id, "1234"), r#"{"value":1234}"#);
}

#[test]
fn a_log_controls_declared_step_rounds_what_the_slider_sends() {
    let c = checked();
    let cs = controls(&c);
    let view = drawn(&cs);
    let ranges = inputs(&view, "range");
    // 10...400 at half travel is 63.2, which a step of 5 rounds to 65
    assert_eq!(sent(&c, &cs, &view, ranges[1].id, "500"), r#"{"value":65}"#);
}

#[test]
fn a_linear_controls_slider_is_unchanged_and_a_whole_log_slider_sends_whole_values() {
    let c = checked();
    let cs = controls(&c);
    let view = drawn(&cs);
    let ranges = inputs(&view, "range");
    let s = |x: &str| Some(x.to_owned());
    assert_eq!(
        (&ranges[2].min, &ranges[2].max, &ranges[2].step),
        (&s("0"), &s("10"), &s("0.5"))
    );
    assert_eq!(sent(&c, &cs, &view, ranges[2].id, "3.5"), r#"{"value":3.5}"#);
    // an int over 1...1000: half travel is 31.6, a whole 32
    assert_eq!(sent(&c, &cs, &view, ranges[3].id, "500"), r#"{"value":32}"#);
}
