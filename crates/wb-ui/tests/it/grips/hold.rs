//! The hold (the retired JS page module's host's view-hold.js): a view keeps the geometry the pointer went down on until
//! the pointer is let go, whichever way it goes.

use wb_ui::hold::{ExtentHold, PointerHold, PointerType};
use wb_ui::node::Extent;

const VIEW: u32 = 1;
const OTHER: u32 = 2;

fn held() -> PointerHold<u32> {
    let mut h = PointerHold::new();
    h.press(1, PointerType::Mouse, VIEW);
    h
}

#[test]
fn a_press_holds_its_box_until_the_up_is_settled() {
    let mut h = held();
    assert!(h.holds(VIEW) && !h.holds(OTHER));
    h.up(1);
    // not at once: the view has still to read where the pointer was let go
    assert!(h.holds(VIEW));
    assert_eq!(h.settle(), vec![VIEW]);
    assert!(!h.holds(VIEW));
    assert_eq!(h.settle(), Vec::<u32>::new(), "a box is released once");
}

#[test]
fn each_way_a_pointer_goes_with_no_up_of_its_own_releases_the_box() {
    type Way = (&'static str, fn(&mut PointerHold<u32>));
    let ways: [Way; 4] = [
        ("a pointercancel", |h| h.up(1)),
        ("a lost capture nobody takes over", |h| h.lost_capture(1)),
        ("a move with no button down", |h| h.moved(1, 0)),
        ("a new press of the same kind of pointer", |h| {
            h.pressed_elsewhere(PointerType::Mouse, true)
        }),
    ];
    for (what, go) in ways {
        let mut h = held();
        go(&mut h);
        assert_eq!(h.settle(), vec![VIEW], "{what}");
    }
}

#[test]
fn what_is_not_a_release_leaves_the_box_held() {
    let mut h = held();
    h.moved(1, 1);
    h.pressed_elsewhere(PointerType::Touch, true);
    h.pressed_elsewhere(PointerType::Mouse, false);
    h.up(2);
    assert_eq!(h.settle(), Vec::<u32>::new());
    // a touch's capture passes from the handle to the view: lost, then taken over
    h.lost_capture(1);
    h.got_capture(1);
    assert_eq!(h.settle(), Vec::<u32>::new());
    assert!(h.holds(VIEW));
}

#[test]
fn a_box_is_held_while_any_pointer_is_on_it() {
    let mut h = held();
    h.press(2, PointerType::Touch, VIEW);
    h.press(3, PointerType::Pen, OTHER);
    h.up(1);
    assert_eq!(h.settle(), Vec::<u32>::new(), "the touch still holds the view");
    h.up(2);
    h.up(3);
    assert_eq!(h.settle(), vec![VIEW, OTHER]);
}

#[test]
fn a_lost_capture_of_a_pointer_not_held_says_nothing() {
    let mut h = held();
    h.lost_capture(9);
    assert_eq!(h.settle(), Vec::<u32>::new());
}

#[test]
fn the_view_is_shown_in_the_extent_it_was_pressed_in() {
    let at_press = Extent {
        min: [0.0, 0.0],
        max: [200.0, 100.0],
        y_up: false,
        fit: Default::default(),
    };
    let grown = Extent {
        min: [0.0, 0.0],
        max: [230.0, 100.0],
        y_up: false,
        fit: Default::default(),
    };
    let mut hold = ExtentHold::default();
    assert_eq!(hold.extent(Some(grown)), Some(grown), "nothing held: the extent now");
    hold.press(Some(at_press));
    assert!(hold.is_held());
    assert_eq!(hold.extent(Some(grown)), Some(at_press));
    hold.press(Some(grown));
    assert_eq!(
        hold.extent(Some(grown)),
        Some(at_press),
        "a second press keeps the first"
    );
    hold.release();
    assert_eq!(hold.extent(Some(grown)), Some(grown), "fitted again at the release");
    let mut none = ExtentHold::default();
    none.press(None);
    assert_eq!(
        none.extent(Some(grown)),
        None,
        "a view with no frame at the press keeps having none"
    );
}
