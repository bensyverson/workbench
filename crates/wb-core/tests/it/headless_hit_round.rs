//! What a person's pointer presses on a round shape (leaf ZQsRhN), against the browsers' table: the `round` fixture of
//! scripts/host-conformance/hit — the same scene, the same ids — asked where the core and the browsers used to disagree
//! and where they agreed. The browsers are the oracle (WebKit and Brave answer the same at every point of the fixture);
//! the core's 12 px aim is kept clear of by the points, and the stroke-only outline, which the core models no stroke for
//! and known.js records, is named where it is asked.

use super::headless_page::program;
use wb_core::headless::{Page, batch_text};

const FIXTURE: &str = include_str!("headless_hit_round.bench");

/// A page whose `board` view draws `body` in an unframed 600 by 300 svg, pixels from its top left.
fn board(body: &str) -> Page {
    Page::open(program(&FIXTURE.replace("{{BODY}}", body)))
}

/// The `round` fixture's scene: circles and ellipses that are controls, and ones drawn over controls.
const ROUND: &str = "\
  el(.circle, .(cx: 90.0, cy: 90.0, r: 60.0, title: \"e0\", on: send(pick, Pick(id: 0))), []),
  el(.g, .(transform: [.translate(x: 290.0, y: 90.0)]), [el(.ellipse, .(rx: 80.0, ry: 40.0, title: \"e1\", on: send(pick, Pick(id: 1))), [])]),
  el(.rect, .(x: 420.0, y: 40.0, width: 140.0, height: 100.0, title: \"e2\", on: send(pick, Pick(id: 2))), []),
  el(.circle, .(cx: 490.0, cy: 90.0, r: 40.0, fill: .noPaint, stroke: .ink(of: .bad), strokeWidth: 10.0), []),
  el(.rect, .(x: 40.0, y: 190.0, width: 140.0, height: 90.0, title: \"e3\", on: send(pick, Pick(id: 3))), []),
  el(.circle, .(cx: 110.0, cy: 235.0, r: 30.0), []),
  el(.circle, .(cx: 300.0, cy: 230.0, r: 6.0, title: \"e4\", on: send(pick, Pick(id: 4))), []),
  el(.rect, .(x: 380.0, y: 210.0, width: 100.0, height: 60.0, title: \"e5\", on: send(pick, Pick(id: 5))), []),
  el(.circle, .(cx: 410.0, cy: 235.0, r: 36.0, title: \"e6\", on: send(pick, Pick(id: 6))), [])";

/// What `wb run` presses at a point of the board, as the readout says it: the control reached (`e3`), or `none`
/// where the press is refused (WB030, nothing listens — what a point the browser finds no control at answers).
fn presses(page: &mut Page, x: f64, y: f64) -> String {
    let b = page.run_script(&format!("press view=board at={x},{y}\nprint pane=readout\n"));
    let text = batch_text(&b);
    if text.contains("WB030") {
        assert!(b.failed(), "a press nothing takes is refused: {text}");
        return "none".to_owned();
    }
    let id: String = text
        .split_once("last=")
        .unwrap_or_else(|| panic!("the readout is not printed: {text}"))
        .1
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    format!("e{id}")
}

#[test]
fn a_circle_control_is_pressed_by_its_disc_and_not_its_box() {
    // the circle at cx 90, cy 90, r 60; the browsers find nothing in the corners of its box
    let mut page = board(ROUND);
    assert_eq!(presses(&mut page, 90.0, 90.0), "e0", "its center");
    assert_eq!(presses(&mut page, 140.0, 90.0), "e0", "50 of its 60");
    assert_eq!(
        presses(&mut page, 40.0, 40.0),
        "none",
        "a corner of its box, 70 from its center"
    );
    assert_eq!(presses(&mut page, 35.0, 145.0), "none", "the other side of its box");
}

#[test]
fn an_ellipse_placed_by_a_translate_is_aimed_at_and_pressed_by_its_disc() {
    // VIEWS.md gives an ellipse rx and ry only, placed by a translate: the core must find it where the translate puts it
    let mut page = board(ROUND);
    assert_eq!(presses(&mut page, 290.0, 90.0), "e1", "its center");
    assert_eq!(presses(&mut page, 250.0, 90.0), "e1", "40 of its 80");
    assert_eq!(presses(&mut page, 360.0, 90.0), "e1", "70 of its 80");
    assert_eq!(presses(&mut page, 290.0, 120.0), "e1", "30 of its 40");
    assert_eq!(
        presses(&mut page, 190.0, 90.0),
        "none",
        "100 from its center, beyond its 80"
    );
    assert_eq!(
        presses(&mut page, 290.0, 140.0),
        "none",
        "50 below its center, beyond its 40"
    );
    // `names` offers it with a point: it has geometry where the translate puts it
    let b = page.run_script("names\n");
    let text = batch_text(&b);
    assert!(!b.failed(), "{text}");
    assert!(
        text.contains("at 290,90"),
        "names offers the ellipse at its center: {text}"
    );
    assert!(text.contains("e1"), "and names it: {text}");
}

#[test]
fn a_circle_over_a_rect_presses_where_its_disc_is_and_yields_its_box_corners() {
    // the circle at cx 410, cy 235, r 36 over the rect at 380, 210, 100 wide, 60 high
    let mut page = board(ROUND);
    assert_eq!(presses(&mut page, 410.0, 235.0), "e6", "the circle's center");
    assert_eq!(
        presses(&mut page, 382.0, 212.0),
        "e5",
        "a corner of the circle's box, outside its disc: the rect below shows"
    );
    assert_eq!(presses(&mut page, 470.0, 260.0), "e5", "beyond the circle, in the rect");
}

#[test]
fn a_small_dot_is_pressed_at_its_center() {
    // the 6 px dot, as it is today: the aim or the shape, both reach its center
    let mut page = board(ROUND);
    assert_eq!(presses(&mut page, 300.0, 230.0), "e4");
}

#[test]
fn a_plain_circle_cover_blocks_only_its_disc() {
    // the cover at cx 110, cy 235, r 30 over the rect at 40, 190: the disc stops the pointer, the box corners do not
    let mut page = board(ROUND);
    assert_eq!(
        presses(&mut page, 110.0, 235.0),
        "none",
        "the disc cover stops the pointer"
    );
    assert_eq!(
        presses(&mut page, 145.0, 235.0),
        "e3",
        "35 from the cover's center, outside its 30"
    );
    assert_eq!(
        presses(&mut page, 45.0, 195.0),
        "e3",
        "a corner of the cover's box, outside the disc"
    );
}

#[test]
fn a_stroke_only_outline_covers_nothing_the_core_models() {
    // known.js records the disagreement (the page's pointer hits the line; the core models no stroke); the core's side
    let mut page = board(ROUND);
    assert_eq!(
        presses(&mut page, 530.0, 90.0),
        "e2",
        "on the ring, the core presses the rect under"
    );
    assert_eq!(
        presses(&mut page, 490.0, 90.0),
        "e2",
        "inside the ring's hole, both reach the rect"
    );
}
