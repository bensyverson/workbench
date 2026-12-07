//! A pointer's point in the view's frame (`[land.extent]`, `[land.y]`): from the box the page marks
//! and the frame's extent, the same mapping `land` uses to place a lifted element.

use wb_abi::Event;
use wb_abi::schema::{event, mods};
use wb_ui::dom::DomNode;
use wb_ui::events::{Phase, PointerEvent, frame_point};
use wb_ui::land::land;
use wb_ui::lower::Options;
use wb_ui::node::{Extent, Node, Value};

fn extent(y_up: bool) -> Extent {
    Extent {
        min: [0.0, -10.0],
        max: [100.0, 10.0],
        y_up,
    }
}

#[test]
fn y_runs_down_by_default() {
    let e = Extent {
        min: [10.0, 20.0],
        max: [110.0, 70.0],
        y_up: false,
    };
    assert_eq!(frame_point([0.0, 0.0], [200.0, 100.0], &e), Some([10.0, 20.0]));
    assert_eq!(frame_point([100.0, 50.0], [200.0, 100.0], &e), Some([60.0, 45.0]));
    assert_eq!(frame_point([200.0, 100.0], [200.0, 100.0], &e), Some([110.0, 70.0]));
}

#[test]
fn an_extent_that_says_y_up_flips_y() {
    let e = extent(true);
    // the box's top is the extent's greatest y, its bottom the least
    assert_eq!(frame_point([0.0, 0.0], [200.0, 100.0], &e), Some([0.0, 10.0]));
    assert_eq!(frame_point([0.0, 100.0], [200.0, 100.0], &e), Some([0.0, -10.0]));
    assert_eq!(frame_point([100.0, 50.0], [200.0, 100.0], &e), Some([50.0, 0.0]));
}

#[test]
fn a_pointer_over_a_lifted_element_is_at_its_frame_point() {
    // land puts an element with `at` at a percent of the box; a pointer there is `at` again
    for y_up in [false, true] {
        let e = extent(y_up);
        let handle = Node::el(
            "circle",
            vec![("at", Value::Vec2([37.5, 4.0])), ("r", Value::Num(6.0))],
            vec![],
        );
        let landed = land(&Node::el("svg", vec![], vec![handle]), Some(&e), &Options::default());
        let layer = landed
            .dom
            .kids
            .iter()
            .find(|k| k.attrs.get("wb-layer").map(String::as_str) == Some("at"))
            .expect("the lifted layer");
        let pct = |n: &DomNode, name: &str| n.attrs[name].trim_end_matches('%').parse::<f64>().unwrap();
        let size = [400.0, 80.0];
        let at = [pct(layer, "x") / 100.0 * size[0], pct(layer, "y") / 100.0 * size[1]];
        let p = frame_point(at, size, &e).expect("a point");
        assert!(
            (p[0] - 37.5).abs() < 1e-6 && (p[1] - 4.0).abs() < 1e-6,
            "y_up {y_up}: {p:?}"
        );
    }
}

#[test]
fn no_frame_point_without_a_box_or_an_extent_with_area() {
    let e = extent(false);
    assert_eq!(frame_point([1.0, 1.0], [0.0, 100.0], &e), None);
    assert_eq!(frame_point([1.0, 1.0], [100.0, f64::NAN], &e), None);
    let flat = Extent {
        min: [0.0, 0.0],
        max: [0.0, 5.0],
        y_up: false,
    };
    assert_eq!(frame_point([1.0, 1.0], [100.0, 100.0], &flat), None);
}

fn abi(kind: u32, m: u32) -> Event {
    Event {
        node: 7,
        target: 9,
        kind,
        mods: m,
        pointer: 3,
        x: 50.0,
        y: 25.0,
        box_w: 200.0,
        box_h: 100.0,
        value: String::new(),
        under: Vec::new(),
    }
}

#[test]
fn the_page_s_event_is_read_with_its_phase_alt_and_box() {
    let down = PointerEvent::from_abi(&abi(event::POINTER_DOWN, mods::ALT | mods::SHIFT)).expect("pointer");
    assert_eq!(
        (down.phase, down.node, down.target, down.pointer, down.alt),
        (Phase::Down, 7, 9, 3, true)
    );
    assert_eq!(down.frame_point(&extent(true)), Some([25.0, 5.0]));
    assert!(
        !PointerEvent::from_abi(&abi(event::POINTER_UP, mods::SHIFT))
            .unwrap()
            .alt
    );
    assert_eq!(
        PointerEvent::from_abi(&abi(event::POINTER_CANCEL, 0)).unwrap().phase,
        Phase::Cancel
    );
    assert_eq!(
        PointerEvent::from_abi(&abi(event::POINTER_MOVE, 0)).unwrap().phase,
        Phase::Move
    );
    assert_eq!(PointerEvent::from_abi(&abi(event::INPUT, 0)), None);
    assert_eq!(PointerEvent::from_abi(&abi(event::RESIZE, 0)), None);
}
