//! The generated controls view's forms for the kinds that are more than one input: a vector's
//! components, a point list, a pick from rows, and a choice as a select (`[gesture.options]`: its
//! options are the kit's, one per member). Built by hand over a lens bench, not a founding example:
//! a Control is a typed name, so none of this needs a checked program but the router's.

use bench_check::{Checked, check_source};
use wb_abi::Event;
use wb_abi::schema::{VIEW_NODE_BASE, event};
use wb_ui::control_input::{Routed, route};
use wb_ui::controls::{Control, Field, FieldDecl, FieldTy, Kind, PickRow, PointsLook, Record, Schema};
use wb_ui::controls_view::{controls_view, options_of, value_of};
use wb_ui::dom::DomNode;
use wb_ui::lower::Options;
use wb_ui::play::Phase;
use wb_ui::view::View;

const HOST: u32 = 7;

fn checked() -> Checked {
    let c = check_source("bench 1\nrecord St { n: int }\n");
    assert!(c.ok(), "{:?}", c.diagnostics);
    c
}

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

fn lens() -> Vec<Control> {
    let mut offset = Control::new("offset", Kind::Vector, schema(FieldTy::Vec(3)));
    offset.label = "Offset".into();
    let curve = Control::new(
        "curve",
        Kind::Points { look: PointsLook::List },
        schema(FieldTy::Points { max: Some(3) }),
    );
    let glass = Control::new(
        "glass",
        Kind::Choice {
            look: wb_ui::controls::ChoiceLook::Menu,
            prev: vec![],
            next: vec![],
        },
        schema(FieldTy::Member(vec!["crown".into(), "flint".into(), "fluorite".into()])),
    );
    let part = Control::new("part", Kind::Pick, schema(FieldTy::Str)).with_rows(vec![
        PickRow {
            key: "a1".into(),
            text: "a1  Doublet".into(),
        },
        PickRow {
            key: "b2".into(),
            text: "b2  Triplet".into(),
        },
    ]);
    vec![offset, curve, glass, part]
}

fn shown(name: &str, _: Option<&str>) -> Option<Field> {
    match name {
        "offset" => Some(Field::Vec(vec![0.1, 0.2, 0.3])),
        "curve" => Some(Field::Points(vec![[0.0, 0.25], [1.0, 0.75]])),
        "glass" => Some(Field::Member("flint".into())),
        "part" => Some(Field::Str("b2".into())),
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

fn ev(node: u32, pointer_kind: u32, value: &str) -> Event {
    Event {
        node,
        target: node,
        kind: pointer_kind,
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

fn routed(view: &View, cs: &[Control], id: u32, kind: u32, v: &str) -> Option<(String, String, Phase)> {
    match route(&checked(), view, cs, &ev(id, kind, v)).unwrap() {
        Some(Routed::Control { control, record, phase }) => Some((control, record.json(), phase)),
        _ => None,
    }
}

fn type_is(t: &'static str) -> impl Fn(&DomNode) -> bool {
    move |n| n.tag() == Some("input") && n.attrs.get("type").map(String::as_str) == Some(t)
}

#[test]
fn a_choice_is_a_select_with_one_option_for_each_member_and_the_shown_one_selected() {
    let cs = lens();
    let view = render(&cs);
    let selects = all(&view, &|n| {
        n.tag() == Some("select") && n.kids.iter().any(|k| k.tag() == Some("option"))
    });
    assert_eq!(selects.len(), 2, "the choice and the pick");
    let markup = view.dom().unwrap().markup();
    assert!(
        // the text is the member's readable form (VIEWS.md `[gesture.options]`); the value stays the member's name
        markup.contains(r#"<option value="crown">Crown</option><option value="flint">Flint</option><option value="fluorite">Fluorite</option>"#),
        "{markup}"
    );
    let selected = all(&view, &|n| {
        n.tag() == Some("option") && n.props.get("selected").map(String::as_str) == Some("true")
    });
    assert_eq!(selected.len(), 2, "flint and b2");
    // a change of the select is the member, committed
    let r = routed(&view, &cs, selects[0], event::CHANGE_VALUE, "fluorite").unwrap();
    assert_eq!(
        r,
        ("glass".to_owned(), r#"{"value":"fluorite"}"#.to_owned(), Phase::Commit)
    );
    let r = routed(&view, &cs, selects[0], event::INPUT, "crown").unwrap();
    assert_eq!(r.2, Phase::Preview);
}

#[test]
fn a_vector_is_a_slider_and_a_number_for_each_component_and_each_edit_sends_the_whole_vector() {
    let cs = lens();
    let view = render(&cs[..1]);
    let sliders = all(&view, &type_is("range"));
    assert_eq!(sliders.len(), 3, "one for x, y and z");
    let boxes = all(&view, &type_is("number"));
    assert!(boxes.len() >= 3);
    let at = view.node(sliders[1]).unwrap();
    assert_eq!(
        at.props.get("value").map(String::as_str),
        Some("0.2"),
        "its component, shown"
    );
    assert_eq!(at.attrs.get("min").map(String::as_str), Some("0"));
    assert_eq!(at.attrs.get("max").map(String::as_str), Some("1"));
    let r = routed(&view, &cs, sliders[1], event::INPUT, "0.75").unwrap();
    assert_eq!(
        r,
        (
            "offset".to_owned(),
            r#"{"value":[0.1,0.75,0.3]}"#.to_owned(),
            Phase::Preview
        )
    );
    let r = routed(&view, &cs, sliders[1], event::CHANGE_VALUE, "0.75").unwrap();
    assert_eq!(r.2, Phase::Commit);
    // an edit is held to the input's own range, as any range input holds its own
    let r = routed(&view, &cs, sliders[2], event::CHANGE_VALUE, "7").unwrap();
    assert_eq!(r.1, r#"{"value":[0.1,0.2,1]}"#);
    // a vec2 is two
    let two = vec![Control::new("pan", Kind::Vector, schema(FieldTy::Vec(2)))];
    let v2 = render(&two);
    assert_eq!(all(&v2, &type_is("range")).len(), 2);
}

#[test]
fn a_point_list_has_a_row_for_each_point_a_remove_button_and_an_add_button_until_its_max() {
    let cs = lens();
    let view = render(&cs[1..2]);
    let markup = view.dom().unwrap().markup();
    assert!(markup.contains(">Add point<") && markup.contains(">x<"), "{markup}");
    let buttons = all(&view, &|n| {
        n.tag() == Some("button")
            && n.kids
                .iter()
                .any(|k| matches!(&k.kind, wb_ui::dom::Kind::Text(t) if t == "x" || t == "Add point"))
    });
    assert_eq!(buttons.len(), 3, "two removes and one add");
    // a click sends the whole list
    let add = routed(&view, &cs, buttons[2], event::ACTIVATE, "").unwrap();
    assert_eq!(
        add,
        (
            "curve".to_owned(),
            r#"{"value":[[0,0.25],[1,0.75],[0.5,0.5]]}"#.to_owned(),
            Phase::Commit
        )
    );
    let del = routed(&view, &cs, buttons[0], event::ACTIVATE, "").unwrap();
    assert_eq!(del.1, r#"{"value":[[1,0.75]]}"#);
    // a coordinate previews while it moves and commits at its change
    let sliders = all(&view, &type_is("range"));
    assert_eq!(sliders.len(), 4);
    let r = routed(&view, &cs, sliders[3], event::INPUT, "0.5").unwrap();
    assert_eq!((r.1.as_str(), r.2), (r#"{"value":[[0,0.25],[1,0.5]]}"#, Phase::Preview));
    // at its max the add button is disabled and sends nothing
    let full = vec![Control::new(
        "curve",
        Kind::Points { look: PointsLook::List },
        schema(FieldTy::Points { max: Some(2) }),
    )];
    let view = render(&full);
    let add = all(&view, &|n| {
        n.tag() == Some("button") && n.attrs.contains_key("disabled")
    });
    assert_eq!(add.len(), 1, "the add button");
    assert_eq!(routed(&view, &full, add[0], event::ACTIVATE, ""), None);
}

#[test]
fn a_pick_lists_its_rows_and_sends_the_key_chosen_and_with_no_rows_says_so() {
    let cs = lens();
    let view = render(&cs);
    let markup = view.dom().unwrap().markup();
    assert!(
        markup.contains(r#"<option value="a1">a1  Doublet</option>"#),
        "{markup}"
    );
    let select = all(&view, &|n| n.tag() == Some("select"))[1];
    let r = routed(&view, &cs, select, event::CHANGE_VALUE, "a1").unwrap();
    assert_eq!(r, ("part".to_owned(), r#"{"value":"a1"}"#.to_owned(), Phase::Commit));
    let bare = vec![Control::new("part", Kind::Pick, schema(FieldTy::Str))];
    let view = render(&bare);
    assert!(
        view.dom().unwrap().markup().contains("no data"),
        "{}",
        view.dom().unwrap().markup()
    );
}

#[test]
fn a_keyed_vector_instance_sends_its_key_and_its_own_shown_value() {
    let one = vec![
        Control::new("offset", Kind::Vector, schema(FieldTy::Vec(2))).with_instances(vec![wb_ui::controls::Instance {
            key: String::new(),
            ..Default::default()
        }]),
    ];
    let view = render(&one);
    let sliders = all(&view, &type_is("range"));
    let r = routed(&view, &one, sliders[0], event::INPUT, "0.5").unwrap();
    assert_eq!(r.1, r#"{"value":[0.5,0.2],"key":""}"#);
    let _ = Record::new();
}
