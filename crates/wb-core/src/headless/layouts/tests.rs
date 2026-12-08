use super::*;

fn frame_of(view_box: &str, geometry: Vec<DomNode>, lifted: Vec<DomNode>) -> DomNode {
    let layer = DomNode::element("svg", true)
        .with_attr("wb-layer", "frame")
        .with_attr("viewBox", view_box)
        .with_kids(geometry);
    let mut kids = vec![layer];
    kids.extend(lifted);
    DomNode::element("svg", true).with_kids(kids)
}

fn rows_of(dom: &DomNode) -> Vec<Row> {
    let mut rows = Vec::new();
    framed("lens", dom, &mut rows);
    rows
}

fn circle(cx: &str, cy: &str) -> DomNode {
    DomNode::element("circle", true).with_attr("cx", cx).with_attr("cy", cy)
}

#[test]
fn a_circle_past_the_frame_is_listed_and_one_inside_is_not() {
    let ok = rows_of(&frame_of("0 0 100 50", vec![circle("50", "25")], Vec::new()));
    assert!(
        matches!(&ok[0], Row::Layout(l) if l.contains("every element inside")),
        "{ok:?}"
    );
    assert_eq!(ok.len(), 1, "no note for a frame that holds everything");
    let bad = rows_of(&frame_of(
        "0 0 100 50",
        vec![circle("50", "25"), circle("140", "25")],
        Vec::new(),
    ));
    assert!(
        matches!(&bad[0], Row::Layout(l) if l.contains("1 element(s) outside")),
        "{bad:?}"
    );
    assert!(matches!(&bad[1], Row::Note(n) if n.contains("(140, 25)")), "{bad:?}");
}

#[test]
fn a_lifted_element_placed_off_the_box_is_listed() {
    let off = DomNode::element("svg", true)
        .with_attr("wb-layer", "at")
        .with_attr("x", "120%")
        .with_attr("y", "40%");
    let r = rows_of(&frame_of("0 0 100 50", Vec::new(), vec![off]));
    assert!(
        matches!(&r[1], Row::Note(n) if n.contains("lifted element at 120%")),
        "{r:?}"
    );
}

#[test]
fn a_y_up_frame_is_checked_in_frame_units_under_its_flipped_group() {
    // y runs up: frame y 0..50 is the viewBox's -50..0, the geometry stays in frame units under scale(1 -1)
    let flipped = |cy: &str| {
        DomNode::element("g", true)
            .with_attr("transform", "scale(1 -1)")
            .with_kids(vec![circle("10", cy)])
    };
    let inside = rows_of(&frame_of("0 -50 100 50", vec![flipped("20")], Vec::new()));
    assert!(
        matches!(&inside[0], Row::Layout(l) if l.contains("every element inside")),
        "{inside:?}"
    );
    let above = rows_of(&frame_of("0 -50 100 50", vec![flipped("80")], Vec::new()));
    assert!(
        matches!(&above[0], Row::Layout(l) if l.contains("1 element(s) outside")),
        "{above:?}"
    );
}
