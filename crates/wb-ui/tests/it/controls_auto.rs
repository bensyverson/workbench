//! VIEWS.md `[control.auto]` (leaf vbO7WN): a Control with `to:` on an optional target reads as `auto`, and its generated
//! form draws an auto checkbox beside the field. Checking it writes `none`; unchecking writes the value shown; dragging or
//! typing while auto writes the value. While auto the form shows the Program's pick (`shows:`) when it has one. Over a
//! lens and a synth's operator, neither a founding example.

use bench_check::{Checked, check_source};
use bench_eval::{Budget, Literal, Program};
use wb_abi::Event;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_ui::control_input::{Routed, route};
use wb_ui::controls::{Control, Field, Record};
use wb_ui::controls_view::{controls_view, value_of};
use wb_ui::dom::DomNode;
use wb_ui::lower::Options;
use wb_ui::play::{Phase, literal_of};
use wb_ui::render_check::program_controls;
use wb_ui::view::View;

const SOURCE: &str = "bench 1
use view { Node, View, el, text }
record St { diag: f64, shape: Shape }
enum Shape { disc, ring }
pub builder Lens { title: String, gap: f64 in 0...5 = 1.0, diag: f64 in 5...120?, shape: Shape? }
pub language Lens {
  fn init(p: Lens) -> St { return St(diag: 43.27, shape: .disc) }
  fn text(st: St, p: Lens) -> String { return p.title }
}
pub ui Lens {
  /// Diagonal
  control diagc = .number(to: (p) => p.diag, shows: (st) => st.diag, step: 0.01)
  /// Shape
  control shapec = .choice(to: (p) => p.shape)
  /// Gap
  control gapc = .number(to: (p) => p.gap)
  fn rows(st: St, p: Lens, v: View) -> Node { return text(p.title) }
}
pub let a = Lens().title(\"s\").diag(none).shape(.ring)
";

const HOST: u32 = 7;

fn checked() -> Checked {
    let c = check_source(SOURCE);
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

fn controls(c: &Checked) -> Vec<Control> {
    let mut p = Program::build(c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    let root = p.ui_items()[0].root;
    program_controls(c, &mut p, root).expect("every Control reads")
}

fn get<'a>(cs: &'a [Control], n: &str) -> &'a Control {
    cs.iter().find(|c| c.name == n).unwrap_or_else(|| panic!("no {n}"))
}

fn render(cs: &[Control], shown: &dyn Fn(&str, Option<&str>) -> Option<Field>) -> View {
    let node = controls_view(cs, shown);
    let value = value_of(cs, shown);
    let mut view = View::new(HOST, VIEW_NODE_BASE, 100_000);
    view.render(
        &node,
        None,
        &Options {
            value_of: Some(&value),
            ..Options::default()
        },
    )
    .unwrap();
    view
}

fn find(n: &DomNode, pick: &dyn Fn(&DomNode) -> bool, out: &mut Vec<u32>) {
    if pick(n) {
        out.push(n.id);
    }
    n.kids.iter().for_each(|k| find(k, pick, out));
}

fn all(view: &View, pick: &dyn Fn(&DomNode) -> bool) -> Vec<u32> {
    let mut out = Vec::new();
    find(view.dom().unwrap(), pick, &mut out);
    out
}

fn type_is(t: &'static str) -> impl Fn(&DomNode) -> bool {
    move |n| n.tag() == Some("input") && n.attrs.get("type").map(String::as_str) == Some(t)
}

fn ev(node: u32, kind: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: value.into(),
        under: Vec::new(),
    }
}

fn routed(c: &Checked, view: &View, cs: &[Control], id: u32, kind: u32, v: &str) -> (String, Record, Phase) {
    match route(c, view, cs, &ev(id, kind, v)).unwrap() {
        Some(Routed::Control { control, record, phase }) => (control, record, phase),
        other => panic!("not a Control's record: {other:?}"),
    }
}

/// While the target is `none` the host shows the Program's pick, 28.35 here.
fn auto_shown(name: &str, _: Option<&str>) -> Option<Field> {
    match name {
        "diagc" => Some(Field::Auto(Some(Box::new(Field::Num(28.35))))),
        _ => None,
    }
}

fn set_shown(name: &str, _: Option<&str>) -> Option<Field> {
    match name {
        "diagc" => Some(Field::Num(30.0)),
        _ => None,
    }
}

#[test]
fn a_control_over_an_optional_target_is_auto_and_a_plain_one_is_not() {
    let c = checked();
    let cs = controls(&c);
    assert!(get(&cs, "diagc").auto);
    assert!(get(&cs, "shapec").auto);
    assert!(!get(&cs, "gapc").auto);
    assert_eq!(get(&cs, "diagc").to.as_deref(), Some("a.diag"));
}

#[test]
fn the_form_draws_an_auto_checkbox_checked_while_the_target_is_none_and_shows_the_pick() {
    let c = checked();
    let cs = controls(&c);
    let diag = vec![get(&cs, "diagc").clone()];
    let view = render(&diag, &auto_shown);
    let boxes = all(&view, &type_is("checkbox"));
    assert_eq!(boxes.len(), 1, "one auto checkbox");
    let b = view.node(boxes[0]).unwrap();
    assert_eq!(b.props.get("checked").map(String::as_str), Some("true"), "{:?}", b);
    let number = all(&view, &type_is("number"));
    assert_eq!(
        view.node(number[0]).unwrap().props.get("value").map(String::as_str),
        Some("28.35"),
        "the field shows the Program's pick"
    );
    assert!(view.dom().unwrap().markup().contains("auto"));
    // with a value the box is clear and the field shows the value
    let view = render(&diag, &set_shown);
    let b = view.node(all(&view, &type_is("checkbox"))[0]).unwrap();
    assert_ne!(b.props.get("checked").map(String::as_str), Some("true"));
    let number = all(&view, &type_is("number"));
    assert_eq!(
        view.node(number[0]).unwrap().props.get("value").map(String::as_str),
        Some("30")
    );
    // a plain target has no auto checkbox
    let gap = vec![get(&cs, "gapc").clone()];
    assert!(all(&render(&gap, &|_, _| None), &type_is("checkbox")).is_empty());
}

#[test]
fn checking_auto_writes_none_and_unchecking_writes_the_value_shown() {
    let c = checked();
    let cs = controls(&c);
    let diag = vec![get(&cs, "diagc").clone()];
    let view = render(&diag, &set_shown);
    let b = all(&view, &type_is("checkbox"))[0];
    let (name, record, phase) = routed(&c, &view, &diag, b, event::CHANGE_VALUE, "true");
    assert_eq!((name.as_str(), phase), ("diagc", Phase::Commit));
    assert_eq!(literal_of(&diag[0], &record), Some(Literal::None));
    assert!(diag[0].judge(&record).is_ok());
    // unchecking writes the pick the field shows
    let view = render(&diag, &auto_shown);
    let b = all(&view, &type_is("checkbox"))[0];
    let (_, record, phase) = routed(&c, &view, &diag, b, event::CHANGE_VALUE, "false");
    assert_eq!(phase, Phase::Commit);
    assert_eq!(literal_of(&diag[0], &record), Some(Literal::F64(28.35)));
}

#[test]
fn dragging_or_typing_while_auto_writes_the_value() {
    let c = checked();
    let cs = controls(&c);
    let diag = vec![get(&cs, "diagc").clone()];
    let view = render(&diag, &auto_shown);
    let slider = all(&view, &type_is("range"))[0];
    let (_, record, phase) = routed(&c, &view, &diag, slider, event::INPUT, "60");
    assert_eq!(phase, Phase::Preview);
    assert_eq!(literal_of(&diag[0], &record), Some(Literal::F64(60.0)));
    let number = all(&view, &type_is("number"))[0];
    let (_, record, _) = routed(&c, &view, &diag, number, event::CHANGE_VALUE, "33.5");
    assert_eq!(literal_of(&diag[0], &record), Some(Literal::F64(33.5)));
}

#[test]
fn a_record_of_none_is_judged_and_written_for_an_auto_control_alone() {
    let c = checked();
    let cs = controls(&c);
    let none = Record::new().with("value", Field::Auto(None));
    let empty = Record::new();
    let diag = get(&cs, "diagc");
    assert!(diag.judge(&none).is_ok());
    assert!(
        diag.judge(&empty).is_ok(),
        "a `send` of `.(value: none)` reads as no value"
    );
    assert_eq!(literal_of(diag, &none), Some(Literal::None));
    assert_eq!(literal_of(diag, &empty), Some(Literal::None));
    // a plain target refuses it, and still takes a value
    let gap = get(&cs, "gapc");
    assert_eq!(gap.judge(&none).unwrap_err().code, "N012");
    assert!(gap.judge(&empty).is_err());
    let two = Record::new().with("value", Field::Num(2.0));
    assert!(gap.judge(&two).is_ok());
    assert_eq!(literal_of(gap, &two), Some(Literal::F64(2.0)));
}
