//! One send per gesture (kit/view/press.js) and a release outside cancels (kit/view/release.js): the
//! cases of kit/view's own tests, over node ids and the boxes the page reports.

use wb_ui::press::{Passes, Presses};
use wb_ui::release::{Rect, Visible, released_outside};

const A: u32 = 1;
const B: u32 = 2;
const BOX: u32 = 9;

fn p() -> Presses<u32, &'static str> {
    Presses::new()
}

#[test]
fn a_click_on_the_element_the_press_began_on_sends_what_it_sent_at_the_press() {
    let mut p = p();
    p.down(Some(A), Some("one"));
    assert_eq!(p.click(Some(A), Some("one"), 1, None, None), Some("one"));
    p.down(Some(A), Some("one"));
    assert_eq!(
        p.click(Some(A), Some("two"), 1, None, None),
        Some("one"),
        "the patch gave the element another item"
    );
    p.down(Some(A), Some("one"));
    assert_eq!(
        p.click(Some(A), None, 1, None, None),
        Some("one"),
        "or took its attributes away"
    );
}

#[test]
fn a_click_for_another_element_or_after_a_press_on_nothing_sends_nothing() {
    let mut p = p();
    p.down(Some(A), Some("one"));
    assert_eq!(p.click(Some(B), Some("two"), 1, None, None), None);
    p.down(None, None);
    assert_eq!(p.click(Some(B), Some("two"), 1, None, None), None);
    p.down(Some(A), Some("one"));
    assert_eq!(p.click(None, None, 1, None, None), None);
}

#[test]
fn a_click_no_pointer_made_sends_what_the_element_sends_now() {
    let mut p = p();
    assert_eq!(p.click(Some(A), Some("one"), 0, None, None), Some("one"));
    p.down(Some(B), Some("two"));
    assert_eq!(p.click(Some(A), Some("one"), 0, None, None), Some("one"));
    assert_eq!(
        p.click(Some(B), Some("one"), 1, None, None),
        Some("two"),
        "and leaves the press in flight"
    );
}

#[test]
fn a_counted_click_with_no_press_sends_what_the_element_sends_now() {
    let mut p = p();
    assert_eq!(p.click(Some(A), Some("one"), 1, None, None), Some("one"));
    p.down(Some(B), Some("two"));
    p.click(Some(B), Some("two"), 1, None, None);
    assert_eq!(
        p.click(Some(A), Some("one"), 1, None, None),
        Some("one"),
        "the press was used"
    );
    p.down(Some(B), Some("two"));
    p.cancel();
    assert_eq!(
        p.click(Some(A), Some("one"), 1, None, None),
        Some("one"),
        "the press was cancelled"
    );
}

fn label(bound: bool) -> Option<Passes<u32>> {
    Some(Passes { control: BOX, bound })
}

#[test]
fn a_label_click_that_sends_drops_the_click_made_on_the_control() {
    let mut p = p();
    p.down(Some(A), Some("one"));
    assert_eq!(p.click(Some(A), Some("one"), 1, None, label(false)), Some("one"));
    assert_eq!(p.click(Some(A), Some("one"), 0, Some(BOX), None), None);
    assert_eq!(
        p.click(Some(A), Some("one"), 0, Some(BOX), None),
        Some("one"),
        "a key on the control after it"
    );
    p.click(Some(A), Some("one"), 1, None, label(false));
    p.settle();
    assert_eq!(
        p.click(Some(A), Some("one"), 0, Some(BOX), None),
        Some("one"),
        "the browser made no such click"
    );
}

#[test]
fn a_label_click_nothing_around_the_words_sends_leaves_the_control_to_send() {
    let mut p = p();
    assert_eq!(p.click(None, None, 1, None, label(false)), None);
    assert_eq!(p.click(Some(A), Some("one"), 0, Some(BOX), None), Some("one"));
}

#[test]
fn a_label_click_held_back_by_its_press_drops_the_control_s_click_too() {
    let mut p = p();
    p.down(Some(B), Some("two"));
    assert_eq!(p.click(Some(A), Some("one"), 1, None, label(false)), None);
    assert_eq!(p.click(Some(A), Some("one"), 0, Some(BOX), None), None);
}

#[test]
fn the_words_of_a_bound_checkbox_s_label_send_nothing() {
    let mut p = p();
    p.down(Some(A), Some("one"));
    assert_eq!(p.click(Some(A), Some("one"), 1, None, label(true)), None);
    assert_eq!(p.click(Some(A), Some("one"), 0, Some(BOX), None), None);
}

fn visible(area: Option<Rect>) -> Visible {
    Visible {
        view: Rect {
            left: 0.0,
            top: 0.0,
            right: 200.0,
            bottom: 100.0,
        },
        area,
    }
}

#[test]
fn a_release_past_an_edge_of_the_view_is_outside_and_one_in_it_is_not() {
    let v = visible(None);
    let from = [100.0, 50.0];
    assert!(!released_outside(&v, from, [150.0, 90.0]));
    assert!(released_outside(&v, from, [200.0, 50.0]), "the right edge is outside");
    assert!(released_outside(&v, from, [100.0, -1.0]));
    assert!(released_outside(&v, from, [-5.0, 50.0]));
    assert!(released_outside(&v, from, [100.0, 100.0]), "the bottom edge is outside");
}

#[test]
fn a_release_in_the_area_a_host_marked_is_inside() {
    let area = Rect {
        left: -50.0,
        top: -50.0,
        right: 400.0,
        bottom: 300.0,
    };
    let v = visible(Some(area));
    assert!(
        !released_outside(&v, [100.0, 50.0], [350.0, 250.0]),
        "in the whole stack"
    );
    assert!(released_outside(&v, [100.0, 50.0], [400.0, 250.0]), "past the stack");
}

#[test]
fn a_release_within_a_click_s_travel_is_never_outside() {
    let v = visible(None);
    let at = [-3.0, 50.0];
    assert!(
        !released_outside(&v, at, [-1.0, 51.0]),
        "a handle that overhangs its view still clicks"
    );
    assert!(released_outside(&v, at, [-10.0, 50.0]));
    assert!(!released_outside(&v, [-3.0, 50.0], [-3.0, 52.9]));
    assert!(
        released_outside(&v, [-3.0, 50.0], [-3.0, 53.0]),
        "three pixels is a drag"
    );
}
