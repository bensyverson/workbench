//! The `.file` Control's generated row and what the page needs on an element that takes files (bench/HOST.md
//! `[host.file-control]`, `[host.gestures]`): a browser opens a picker only inside the person's own click, so the
//! element itself carries the Control's name, `accept` and `multiple`. Built by hand over a CSV explorer's and a
//! photo filter's Controls, not a founding example.

use wb_abi::schema::VIEW_NODE_BASE;
use wb_ui::controls::{Control, Field, Kind, Schema};
use wb_ui::controls_view::{controls_view_noted, value_of};
use wb_ui::lower::Options;
use wb_ui::node::{Element, Node, Value};
use wb_ui::view::View;

fn control(name: &str, accept: &[&str], multiple: bool) -> Control {
    Control::new(
        name,
        Kind::File {
            accept: accept.iter().map(|s| s.to_string()).collect(),
            multiple,
        },
        Schema { fields: vec![] },
    )
}

fn files() -> Vec<Control> {
    let mut sheet = control("sheet", &[".csv", "text/tab-separated-values"], false);
    sheet.label = "Sheet".into();
    vec![sheet, control("photos", &[], true)]
}

fn markup(node: &Node, controls: &[Control]) -> String {
    let mut view = View::new(7, VIEW_NODE_BASE, 100_000);
    let value = value_of(controls, &|_, _| None);
    let opts = Options {
        value_of: Some(&value),
        files: Some(controls),
        ..Options::default()
    };
    view.render(node, None, &opts).unwrap();
    view.dom().unwrap().markup()
}

#[test]
fn the_form_draws_a_button_that_opens_the_picker_and_a_row_that_takes_a_drop() {
    let cs = files();
    let node = controls_view_noted(&cs, &|_, _| None, &|_| None);
    let html = markup(&node, &cs);
    assert!(html.contains("data-wb-pick=\"sheet\""), "{html}");
    assert!(
        html.contains("data-wb-accept=\".csv,text/tab-separated-values\""),
        "{html}"
    );
    assert!(html.contains("data-wb-drop=\"sheet\""), "{html}");
    assert!(
        html.contains("data-wb-pick=\"photos\"") && html.contains("data-wb-multiple"),
        "{html}"
    );
    assert_eq!(
        html.matches("data-wb-multiple").count(),
        1,
        "only `photos` takes several"
    );
    assert_eq!(
        html.matches("data-wb-accept").count(),
        1,
        "an empty accept filters nothing"
    );
    assert!(html.contains("Choose file") && html.contains("Sheet"), "{html}");
}

#[test]
fn the_row_names_the_last_file_and_says_why_one_was_refused() {
    let cs = files();
    let node = controls_view_noted(
        &cs,
        &|c, _| (c == "sheet").then(|| Field::Str("sales.csv".into())),
        &|c| (c == "sheet").then(|| "`a.png` is not a file `sheet` takes".to_string()),
    );
    let html = markup(&node, &cs);
    assert!(html.contains("sales.csv"), "{html}");
    assert!(html.contains("wb-refused") && html.contains("is not a file"), "{html}");
}

fn el(tag: &str, attrs: Vec<(&'static str, Value)>, kids: Vec<Node>) -> Node {
    Node::el(tag, attrs, kids)
}

fn gesture(name: &str, control: &str) -> (&'static str, Value) {
    let v = wb_ui::controls_view::file_gesture(control);
    match name {
        "on" => ("on", v),
        _ => ("drop", wb_ui::controls_view::file_drop(control)),
    }
}

#[test]
fn an_element_with_pick_or_drop_carries_the_controls_name_and_a_senders_child_is_not_a_picker() {
    let cs = files();
    let node = el(
        "div",
        vec![gesture("on", "sheet"), gesture("drop", "sheet")],
        vec![
            el("span", vec![], vec![Node::text("open")]),
            el(
                "button",
                vec![("on", wb_ui::controls_view::file_gesture("photos"))],
                vec![],
            ),
            el(
                "button",
                vec![(
                    "on",
                    Value::Gesture(wb_ui::node::Gesture {
                        kind: wb_ui::node::GestureKind::Send,
                        val: bench_rt::Val::Unit,
                    }),
                )],
                vec![Node::text("other")],
            ),
        ],
    );
    let html = markup(&node, &cs);
    assert!(html.contains("data-wb-drop=\"sheet\""), "{html}");
    assert!(html.contains("data-wb-pick=\"photos\""), "{html}");
    assert!(
        html.contains("data-wb-pick=\"\""),
        "the sender inside a picker blocks it: {html}"
    );
    let _: Option<Element> = None;
}

/// MLKTpS: inside a picker element, an element with a gesture of its own (a drag-only child counts)
/// or a native form control is the sender of its clicks, so a click on it must not open the
/// surrounding picker: each carries the empty name. A plain child does not: a click there opens it.
#[test]
fn drag_only_children_and_form_controls_inside_a_picker_block_it() {
    let cs = files();
    let node = el(
        "div",
        vec![gesture("on", "sheet"), gesture("drop", "sheet")],
        vec![
            el("span", vec![], vec![Node::text("open")]),
            el("div", vec![("drag", Value::Opaque(bench_rt::Val::Unit))], vec![]),
            el("select", vec![], vec![el("option", vec![], vec![Node::text("a")])]),
            el("input", vec![], vec![]),
            el("textarea", vec![], vec![]),
            el("button", vec![], vec![]),
        ],
    );
    let html = markup(&node, &cs);
    assert!(html.contains("data-wb-pick=\"sheet\""), "{html}");
    assert_eq!(
        html.matches("data-wb-pick=\"\"").count(),
        6,
        "the drag-only child and each form control (the option included) is its clicks' sender, the plain span is not: {html}"
    );
}

/// A hover or a drop takes no click, so such a child leaves no dead spot in the picker around it.
#[test]
fn a_child_that_only_hovers_or_takes_drops_does_not_block_the_picker() {
    let node = el(
        "div",
        vec![gesture("on", "sheet")],
        vec![
            el("div", vec![("over", Value::Opaque(bench_rt::Val::Unit))], vec![]),
            el("div", vec![gesture("drop", "sheet")], vec![]),
        ],
    );
    let html = markup(&node, &files());
    assert_eq!(html.matches("data-wb-pick=\"\"").count(), 0, "{html}");
}
