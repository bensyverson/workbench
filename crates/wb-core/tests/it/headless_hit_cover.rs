//! What covers a handle under a headless pointer, as the page's does (leaf `NqZHDg`): a plain shape takes the pointer where
//! the page's CSS gives it `pointer-events` (an ordinary view, a `hits: .all` layer; not a `.marked` or `.none` layer, not a
//! `fill: .noPaint` shape), at the shape's true outline (a turned square, a circle); and what each layer of a stack draws
//! in its own y direction, also in a uniform frame letterboxed in the box (leaf `ETWdR9`).

use super::headless_page::program;
use super::rev76a_probes::{PAD_Y, mixed_of};
use wb_core::headless::{Page, batch_text};

const FIXTURE: &str = include_str!("headless_hit_order.bench");

fn board(body: &str) -> Page {
    Page::open(program(&FIXTURE.replace("{{BODY}}", body)))
}

fn run(page: &mut Page, script: &str) -> (bool, String) {
    let b = page.run_script(script);
    (b.failed(), batch_text(&b))
}

fn handle(x: u32, y: u32, w: u32, h: u32) -> String {
    format!("el(.rect, .(x: {x}.0, y: {y}.0, width: {w}.0, height: {h}.0, on: hold(notes, 36)), [])")
}

/// Whether the press at `at` of the board's one handle was heard.
fn heard(page: &mut Page, at: &str) -> bool {
    run(page, &format!("hold view=board at={at} for=0.2\n"));
    !run(page, "expect out=last value=36\n").0
}

#[test]
fn a_shape_with_no_paint_takes_no_pointer_and_covers_nothing() {
    let veil = "el(.rect, .(x: 0.0, y: 0.0, width: 100.0, height: 100.0, fill: .noPaint), [])";
    let mut page = board(&format!("{}, {veil}", handle(0, 0, 10, 10)));
    assert!(heard(&mut page, "5,5"));
}

#[test]
fn a_plain_circle_covers_the_round_part_of_a_handle_only() {
    let disc = "el(.circle, .(cx: 0.0, cy: 0.0, r: 6.0), [])";
    let mut page = board(&format!("{}, {disc}", handle(0, 0, 10, 10)));
    assert!(!heard(&mut page, "1,1"), "the disc is over (1,1)");
    let mut page = board(&format!("{}, {disc}", handle(0, 0, 10, 10)));
    assert!(heard(&mut page, "9,9"), "the disc's box is over (5,5) but not (9,9)");
}

#[test]
fn a_turned_plain_square_covers_its_diamond_and_not_its_box() {
    let turned = "el(.g, .(transform: [.rotate(degrees: 45.0)]), [el(.rect, .(x: -50.0, y: -50.0, width: 100.0, height: 100.0), [])])";
    // the diamond reaches |x| + |y| = 70.7: (60,60) is in its box (-70.7..70.7) and outside it
    let mut page = board(&format!("{}, {turned}", handle(55, 55, 10, 10)));
    assert!(heard(&mut page, "60,60"));
    let mut page = board(&format!("{}, {turned}", handle(30, 30, 10, 10)));
    assert!(!heard(&mut page, "33,33"), "(33,33) is inside the diamond");
}

#[test]
fn a_visible_sliver_of_a_handle_is_still_reached() {
    // two handles over it leave x 29 to 31 bare: narrower than a grid step (1/8 of its width); and two plain shapes over
    // another handle likewise
    let (left, right) = (handle(0, 0, 29, 10), handle(31, 0, 69, 10));
    let mut page = board(&format!("{}, {left}, {right}", handle(0, 0, 100, 10)));
    let (_, names) = run(&mut page, "names\n");
    let line = names
        .lines()
        .find(|l| l.contains("hold el="))
        .expect("the handle is listed");
    assert!(
        !names.contains("not reachable"),
        "the handle shows in the sliver: {names}"
    );
    let at = line
        .split("at ")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .expect("a point");
    assert!(heard(&mut page, at), "{names}");
    let (left, right) = (
        "el(.rect, .(x: 0.0, y: 20.0, width: 29.0, height: 10.0), [])",
        "el(.rect, .(x: 31.0, y: 20.0, width: 69.0, height: 10.0), [])",
    );
    let mut page = board(&format!("{}, {left}, {right}", handle(0, 20, 100, 10)));
    let (_, names) = run(&mut page, "names\n");
    assert!(
        !names.contains("not reachable"),
        "the handle shows between the plain shapes: {names}"
    );
}

// ---- a stack

/// `PAD_Y` with a view `under` whose handle (trigger 37) a plain rect drawn after it covers, and a unit of mm.
fn pad(unit: bool) -> String {
    let more = "  /// Under\n  fn under(st: State, p: Pad, w: View) -> Node @ Plane {\n    return el(.svg, .(), [\n      el(.rect, .(x: 0.0, y: 0.0, width: 20.0, height: 20.0, on: hold(notes, 37)), []),\n      el(.rect, .(x: 0.0, y: 0.0, width: 20.0, height: 20.0), []),\n    ])\n  }\n}\n";
    let s = format!("{}{more}", PAD_Y.trim_end().trim_end_matches('}'));
    if unit {
        s.replace("frame Plane: 2\n", "frame Plane: 2 in mm\n")
            .replace("use view {", "use units { mm }\nuse view {")
    } else {
        s
    }
}

/// Which of the stack's two parts heard a press of `view` at `at`: (`b`'s 37, `a`'s 36).
fn heard_by(page: &mut Page, view: &str, at: &str) -> (bool, bool) {
    // a press that lands on a shape no one listens to is refused (WB030): it heard nothing
    run(page, &format!("hold view=\"a.face + b.{view}\" at={at} for=0.2\n"));
    (
        !run(page, "expect out=b.last value=37").0,
        !run(page, "expect out=a.last value=36").0,
    )
}

#[test]
fn a_marked_layers_plain_shape_covers_nothing_and_an_all_layers_covers_the_box() {
    let mut marked = mixed_of(&pad(false), ".down", ".down", "under", ".marked");
    assert_eq!(
        heard_by(&mut marked, "under", "10,10"),
        (true, false),
        "the page's `.wb-hits-marked` shapes take no pointer"
    );
    let mut all = mixed_of(&pad(false), ".down", ".down", "under", ".all");
    assert_eq!(
        heard_by(&mut all, "under", "10,10"),
        (false, false),
        "an `.all` layer's plain rect takes it"
    );
}

#[test]
fn each_layer_of_a_letterboxed_uniform_stack_draws_in_its_own_y() {
    // the frame is uniform: the 600x300 pane holds the 20x20 drawing as a centered square. `b`'s closet is y 0..10 of its
    // extent: the bottom half of its box when it runs y up, the top half when it runs down
    let cases = [
        (".down", ".up", "10,5", (false, true)),
        (".down", ".up", "10,15", (true, false)),
        (".up", ".down", "10,15", (true, false)),
        (".up", ".down", "10,5", (false, true)),
        (".down", ".down", "10,5", (true, false)),
    ];
    for (bottom, top, at, heard) in cases {
        let mut page = mixed_of(&pad(true), bottom, top, "half", ".marked");
        assert_eq!(heard_by(&mut page, "half", at), heard, "{bottom} under {top}, at {at}");
    }
}
