//! A stacked layer over a uniform letterboxed bottom lies in the bottom's DRAWN rectangle, not the whole pane
//! (`[land.units]`): the edge's `scale: [4.0], offset: [-20.0, -20.0]` puts b's 20 by 20 frame at 5..10 of a's
//! frame, a quarter of it, and the 600 by 300 pane holds the 20 by 20 drawing as a centered 300 by 300 square, so
//! b's box is at pixels 225..300 by 75..150 — inside the fitted drawing, not at fractions of the pane.

use super::rev76a_probes::PAD_Y;
use wb_core::headless::Page;

/// `b` (y direction `top_y`) stacked over `a` on uniform mm frames, `b`'s 20 by 20 frame mapped into a quarter of
/// `a`'s by `edge`.
fn stack(top_y: &str, hits: &str, edge: &str) -> Page {
    let text = format!(
        "bench 1\nuse workbench {{ Workbench }}\nuse down {{ Pad }}\nuse up {{ UpPad }}\nlet a = Pad()\nlet b = UpPad()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .edge(from: a.frame.Plane, to: b.frame.UpPlane, {edge})\n  .show(.stack(items: [a.view.face, .over(view: b.view.half, hits: {hits})]))\n"
    );
    let doc = |label: &str, y: &str| {
        let mut t = PAD_Y.replace("{{Y}}", y);
        t = t
            .replace("frame Plane: 2\n", "frame Plane: 2 in mm\n")
            .replace("use view {", "use units { mm }\nuse view {");
        t = if label == "up" {
            t.replace("Pad", "UpPad")
                .replace("Plane", "UpPlane")
                .replace("fn face", "fn upface")
        } else {
            t.replace("fn half", "fn lowhalf")
                .replace("fn outline", "fn lowoutline")
        };
        wb_core::texts::PackageDoc {
            label: label.into(),
            files: vec![wb_core::texts::Doc {
                path: format!("{label}.bench"),
                bytes: t.into_bytes(),
            }],
        }
    };
    Page::open(wb_core::texts::Open {
        program: Some(("w.bench".into(), text)),
        packages: vec![doc("down", ".down"), doc("up", top_y)],
        book: Vec::new(),
    })
}

/// (`b`'s 37 heard, `a`'s 36 heard) for a press at `at`, a point of the bottom's frame.
fn heard(top_y: &str, hits: &str, edge: &str, at: &str) -> (bool, bool) {
    let mut page = stack(top_y, hits, edge);
    page.run_script(&format!("hold view=\"a.face + b.half\" at={at} for=0.2\n"));
    let mut ok = |s: &str| !page.run_script(s).failed();
    (ok("expect out=b.last value=37\n"), ok("expect out=a.last value=36\n"))
}

/// b's frame at 5..10 of a's, on both axes.
const QUARTER: &str = "scale: [4.0], offset: [-20.0, -20.0]";

#[test]
fn a_partial_layer_over_a_uniform_bottom_hits_only_inside_its_drawn_box() {
    // b's closet is the top-left of its frame (x 0..20, y 0..10, y down), drawn at pixels 225..300 by 75..112.5
    // inside the closet: bottom frame 9.5, 6.25
    assert_eq!(
        heard(".down", ".marked", QUARTER, "9.5,6.25"),
        (true, false),
        "inside the closet"
    );
    // inside the box, below the closet: bottom frame 9.5, 8.75 (y 10..20 of b's frame is bare floor's picture)
    assert_eq!(
        heard(".down", ".marked", QUARTER, "9.5,8.75"),
        (false, true),
        "inside the box, below the closet"
    );
    // outside the box (a's frame x 3.33 is left of its 5..10): the floor hears, and only in the fitted drawing
    // does b's picture stop at pixel 225: a point at pixel 200 is bare here but over b's closet at fractions of the pane
    assert_eq!(
        heard(".down", ".marked", QUARTER, "3.333,6"),
        (false, true),
        "outside the box"
    );
}

#[test]
fn a_partial_y_up_layer_over_a_uniform_bottom_has_its_closet_in_the_lower_half_of_its_box() {
    // y up: b's closet (its y 0..10) is the lower half of the box, at pixels 225..300 by 131.25..150
    assert_eq!(
        heard(".up", ".marked", QUARTER, "9.5,8.75"),
        (true, false),
        "inside the closet"
    );
    assert_eq!(
        heard(".up", ".marked", QUARTER, "9.5,6.25"),
        (false, true),
        "inside the box, above the closet"
    );
}

#[test]
fn an_all_partial_layer_takes_only_its_drawn_box() {
    // a point left of the fitted drawing's box (pixel 200): the floor hears; at fractions of the pane the box would
    // start at pixel 150 and take the press with nothing under it
    assert_eq!(
        heard(".down", ".all", QUARTER, "3.333,6"),
        (false, true),
        "outside the box the floor hears"
    );
}
