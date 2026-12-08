//! The generated controls view as one designed form: a grid of rows (label, control, value), a number's value an
//! editable field beside its slider, a choice of more than three members a menu unless its author chose a look, and a
//! button with its full name. Built by hand over a lens bench, not a founding example.

use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_ui::control_input::{Routed, route};
use wb_ui::controls::{ChoiceLook, Control, Field, FieldDecl, FieldTy, Kind, Schema};
use wb_ui::controls_view::{controls_view, options_of, value_of};
use wb_ui::dom::DomNode;
use wb_ui::lower::Options;
use wb_ui::view::View;

const HOST: u32 = 7;

fn schema(ty: FieldTy) -> Schema {
    Schema {
        fields: vec![FieldDecl {
            name: "value".into(),
            ty,
            has_default: false,
            default: None,
        }],
    }
}

fn number(name: &str, label: &str) -> Control {
    let mut c = Control::new(
        name,
        Kind::Number {
            step: Some(0.25),
            curve: Default::default(),
            look: Default::default(),
            down: vec![],
            up: vec![],
            axis: None,
            midi: None,
        },
        schema(FieldTy::F64 { lo: -5.0, hi: 5.0 }),
    );
    c.label = label.into();
    c
}

fn choice(name: &str, look: ChoiceLook, members: &[&str]) -> Control {
    Control::new(
        name,
        Kind::Choice {
            look,
            prev: vec![],
            next: vec![],
        },
        schema(FieldTy::Member(members.iter().map(|m| (*m).to_owned()).collect())),
    )
}

fn shown(name: &str, _: Option<&str>) -> Option<Field> {
    match name {
        "plane" => Some(Field::Num(1.5)),
        _ => None,
    }
}

fn render(cs: &[Control]) -> View {
    let node = controls_view(cs, &shown);
    let value = value_of(cs, &shown);
    let options = options_of(cs, &shown);
    let mut view = View::new(HOST, VIEW_NODE_BASE, 100_000);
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

fn walk<'a>(n: &'a DomNode, out: &mut Vec<&'a DomNode>) {
    out.push(n);
    n.kids.iter().for_each(|k| walk(k, out));
}

fn nodes(view: &View) -> Vec<&DomNode> {
    let mut out = Vec::new();
    walk(view.dom().unwrap(), &mut out);
    out
}

fn class_of(n: &DomNode) -> &str {
    n.attrs.get("class").map_or("", String::as_str)
}

fn has_class(n: &DomNode, c: &str) -> bool {
    class_of(n).split(' ').any(|w| w == c)
}

fn text_of(n: &DomNode) -> String {
    let mut all = Vec::new();
    walk(n, &mut all);
    all.iter()
        .filter_map(|k| match &k.kind {
            wb_ui::dom::Kind::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

fn inputs<'a>(row: &'a DomNode, ty: &str) -> Vec<&'a DomNode> {
    let mut all = Vec::new();
    walk(row, &mut all);
    all.into_iter()
        .filter(|n| n.tag() == Some("input") && n.attrs.get("type").map(String::as_str) == Some(ty))
        .collect()
}

#[test]
fn the_form_is_one_grid_of_rows_each_a_label_then_its_control() {
    let cs = vec![
        number("plane", "Image plane"),
        choice("pick", ChoiceLook::Auto, &["a", "b"]),
    ];
    let view = render(&cs);
    let all = nodes(&view);
    let grids: Vec<_> = all.iter().filter(|n| has_class(n, "wb-form")).collect();
    assert_eq!(grids.len(), 1, "one grid");
    let rows: Vec<_> = grids[0].kids.iter().collect();
    assert_eq!(rows.len(), 2);
    for row in &rows {
        assert!(has_class(row, "wb-row"), "{}", row.markup());
        assert!(has_class(&row.kids[0], "wb-label"), "the label first: {}", row.markup());
        assert!(has_class(&row.kids[1], "wb-ctl"), "then the control: {}", row.markup());
    }
    assert_eq!(text_of(&rows[0].kids[0]), "Image plane");
}

#[test]
fn a_number_shows_its_value_in_an_editable_field_with_its_sliders_range() {
    let cs = vec![number("plane", "Image plane")];
    let view = render(&cs);
    let all = nodes(&view);
    let row = all.iter().find(|n| has_class(n, "wb-row")).unwrap();
    assert_eq!(row.kids.len(), 3, "label, control, value: {}", row.markup());
    assert!(has_class(&row.kids[2], "wb-val"));
    let ranges = inputs(row, "range");
    let fields = inputs(&row.kids[2], "number");
    assert_eq!((ranges.len(), fields.len()), (1, 1), "{}", row.markup());
    for a in ["min", "max", "step"] {
        assert_eq!(ranges[0].attrs.get(a), fields[0].attrs.get(a), "{a}");
        assert!(fields[0].attrs.contains_key(a), "{a}");
    }
    assert_eq!(fields[0].props.get("value").map(String::as_str), Some("1.5"));
    assert_eq!(ranges[0].props.get("value").map(String::as_str), Some("1.5"));
    // typing commits through the route the slider's release uses
    let ev = wb_abi::Event {
        node: fields[0].id,
        target: fields[0].id,
        kind: event::CHANGE_VALUE,
        mods: 0,
        pointer: 0,
        x: 0.0,
        y: 0.0,
        box_w: 0.0,
        box_h: 0.0,
        value: "2.5".into(),
        under: vec![],
    };
    let ck = bench_check::check_source("bench 1\nrecord St { n: int }\n");
    match route(&ck, &view, &cs, &ev).unwrap() {
        Some(Routed::Control { control, record, .. }) => {
            assert_eq!(
                (control.as_str(), record.json().as_str()),
                ("plane", r#"{"value":2.5}"#)
            );
        }
        _ => panic!("the field's change is the Control's commit"),
    }
}

#[test]
fn a_controls_note_is_its_rows_tooltip() {
    let mut c = number("plane", "Image plane");
    c.note = Some("How far past the focus.".into());
    let view = render(&[c]);
    let all = nodes(&view);
    let row = all.iter().find(|n| has_class(n, "wb-row")).unwrap();
    assert_eq!(
        row.kids[0].attrs.get("title").map(String::as_str),
        Some("How far past the focus.")
    );
}

#[test]
fn a_choice_is_a_menu_past_three_members_unless_its_author_chose_a_look() {
    let four = ["a", "b", "c", "d"];
    let kinds = |c: Control| {
        let view = render(&[c]);
        let all = nodes(&view);
        (
            all.iter().filter(|n| n.tag() == Some("select")).count(),
            all.iter()
                .filter(|n| n.tag() == Some("input") && n.attrs.get("type").map(String::as_str) == Some("radio"))
                .count(),
        )
    };
    assert_eq!(
        kinds(choice("p", ChoiceLook::Auto, &four)),
        (1, 0),
        "four members, no look"
    );
    assert_eq!(
        kinds(choice("p", ChoiceLook::Auto, &four[..3])),
        (0, 3),
        "three members"
    );
    assert_eq!(kinds(choice("p", ChoiceLook::Auto, &four[..2])), (0, 2), "two members");
    assert_eq!(kinds(choice("p", ChoiceLook::Tabs, &four)), (0, 4), "tabs chosen");
    assert_eq!(kinds(choice("p", ChoiceLook::Radio, &four)), (0, 4), "radios chosen");
    assert_eq!(
        kinds(choice("p", ChoiceLook::Menu, &four[..2])),
        (1, 0),
        "a menu chosen"
    );
}

#[test]
fn a_button_is_named_in_full() {
    let one = Control::new(
        "bestFocus",
        Kind::Buttons {
            buttons: vec!["best".into()],
            keys: vec![vec![]],
            gamepad: vec![],
        },
        Schema {
            fields: vec![FieldDecl {
                name: "best".into(),
                ty: FieldTy::Bool,
                has_default: true,
                default: None,
            }],
        },
    );
    let mut one = one;
    one.label = "Best focus".into();
    let view = render(&[one]);
    let all = nodes(&view);
    let buttons: Vec<_> = all.iter().filter(|n| n.tag() == Some("button")).collect();
    assert_eq!(buttons.len(), 1);
    assert_eq!(text_of(buttons[0]), "Best focus");
}

#[test]
fn a_numbers_unit_follows_its_value_field_and_a_row_with_none_keeps_the_slot() {
    let mut with = number("plane", "Image plane");
    with.unit = Some("mm".into());
    let without = number("gain", "Gain");
    let view = render(&[with, without]);
    let all = nodes(&view);
    let rows: Vec<_> = all.iter().filter(|n| has_class(n, "wb-row")).collect();
    let unit = |row: &DomNode| {
        let val = &row.kids[2];
        assert!(has_class(val, "wb-val"));
        let u = val.kids.last().unwrap();
        assert!(has_class(u, "wb-unit"), "{}", row.markup());
        text_of(u)
    };
    assert_eq!(unit(rows[0]), "mm");
    assert_eq!(unit(rows[1]), "");
}

#[test]
fn a_choices_label_function_names_its_options_in_radios_and_in_the_menu() {
    let mut radios = choice("fmt", ChoiceLook::Radio, &["apsC", "oneInch"]);
    radios.labels = vec![("apsC".into(), "APS-C".into()), ("oneInch".into(), "1 inch".into())];
    let view = render(&[radios.clone()]);
    let all = nodes(&view);
    let words: Vec<String> = all
        .iter()
        .filter(|n| n.tag() == Some("label"))
        .map(|n| text_of(n))
        .collect();
    assert_eq!(words, ["APS-C", "1 inch"]);
    // the menu's options carry the same text; the value stays the member's name
    let mut menu = choice("fmt", ChoiceLook::Menu, &["apsC", "oneInch", "other"]);
    menu.labels = vec![("apsC".into(), "APS-C".into())];
    let cs = [menu];
    let node = controls_view(&cs, &shown);
    let options = options_of(&cs, &shown);
    let mut view = View::new(HOST, VIEW_NODE_BASE, 100_000);
    let value = value_of(&cs, &shown);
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
    let markup = view.dom().unwrap().markup();
    assert!(
        markup.contains(r#"<option value="apsC">APS-C</option><option value="oneInch">One inch</option>"#),
        "a member with no label keeps its readable name: {markup}"
    );
}
