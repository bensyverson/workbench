//! A uniform frame in a headless view (`[land.units]`): the box is the page's 2 : 1, the drawing is fitted and centered in
//! it, and a point of the frame goes to the pixel the page draws it at.

use super::addressing::{to_px, view_of};
use wb_ui::land::land;
use wb_ui::lower::Options;
use wb_ui::node::{Extent, Fit, Node, Value};

fn plan(fit: Fit) -> super::addressing::View {
    let n = Node::el(
        "svg",
        vec![],
        vec![Node::el(
            "rect",
            vec![
                ("x", Value::Num(0.0)),
                ("y", Value::Num(0.0)),
                ("width", Value::Num(100.0)),
                ("height", Value::Num(100.0)),
            ],
            vec![],
        )],
    );
    let e = Extent {
        min: [0.0, 0.0],
        max: [100.0, 100.0],
        y_up: false,
        fit,
    };
    let landed = land(&n, Some(&e), &Options::default());
    view_of("plan", &landed.dom, &[], true)
}

#[test]
fn a_uniform_square_frame_is_centered_in_the_pages_wide_box() {
    let v = plan(Fit::Uniform);
    assert_eq!(v.extent.map(|e| e.fit), Some(Fit::Uniform));
    assert_eq!(v.size, [600.0, 300.0]);
    assert_eq!(to_px(v.extent.as_ref(), v.size, [0.0, 0.0]), [150.0, 0.0]);
    assert_eq!(to_px(v.extent.as_ref(), v.size, [100.0, 100.0]), [450.0, 300.0]);
    assert_eq!(to_px(v.extent.as_ref(), v.size, [50.0, 50.0]), [300.0, 150.0]);
}

#[test]
fn a_stretched_frame_keeps_its_own_proportions_in_the_box() {
    let v = plan(Fit::Stretch);
    assert_eq!(v.size, [600.0, 600.0]);
    assert_eq!(to_px(v.extent.as_ref(), v.size, [0.0, 0.0]), [0.0, 0.0]);
}
