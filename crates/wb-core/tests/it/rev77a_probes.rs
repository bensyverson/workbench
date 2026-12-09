//! Probes of session 77's review (rev77a): a stacked layer that fills only part of its pane takes a press inside its own
//! box and not outside it, in either y direction, with a flipped edge, and under `.all`. The edge's scale is a to b, so
//! `scale: [2.0], offset: [-10.0]` puts a 20 by 20 layer b at 5..15 of a's frame.

use super::rev76a_probes::PAD_Y;
use wb_core::headless::Page;

/// `b` (y direction `top_y`) stacked over `a`, `b`'s 20 by 20 frame mapped by `scale` and `offset` into `a`'s.
fn stack(top_y: &str, hits: &str, edge: &str) -> Page {
    let text = format!(
        "bench 1\nuse workbench {{ Workbench }}\nuse down {{ Pad }}\nuse up {{ UpPad }}\nlet a = Pad()\nlet b = UpPad()\npub let w = Workbench()\n  .part(a)\n  .part(b)\n  .edge(from: a.frame.Plane, to: b.frame.UpPlane, {edge})\n  .show(.stack(items: [a.view.face, .over(view: b.view.half, hits: {hits})]))\n"
    );
    let doc = |label: &str, y: &str| {
        let mut t = PAD_Y.replace("{{Y}}", y);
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

/// (`b`'s 37 heard, `a`'s 36 heard) for a press at `at`.
fn heard(top_y: &str, hits: &str, edge: &str, at: &str) -> (bool, bool) {
    let mut page = stack(top_y, hits, edge);
    page.run_script(&format!("hold view=\"a.face + b.half\" at={at} for=0.2\n"));
    let mut ok = |s: &str| !page.run_script(s).failed();
    (ok("expect out=b.last value=37\n"), ok("expect out=a.last value=36\n"))
}

const HALF: &str = "scale: [2.0], offset: [-10.0, -10.0]";

#[test]
fn a_half_size_layer_hits_only_inside_its_box() {
    // b's box is bottom-frame (5..15, 5..15); its closet is the top half of it (y 0..10 of 20, down): y 5..10
    assert_eq!(
        heard(".down", ".marked", HALF, "10,7"),
        (true, false),
        "inside the closet"
    );
    assert_eq!(
        heard(".down", ".marked", HALF, "10,12"),
        (false, true),
        "inside the box, below the closet"
    );
    assert_eq!(heard(".down", ".marked", HALF, "2,7"), (false, true), "outside the box");
}

#[test]
fn a_half_size_y_up_layer_has_its_closet_in_the_lower_half_of_its_box() {
    assert_eq!(heard(".up", ".marked", HALF, "10,12"), (true, false));
    assert_eq!(heard(".up", ".marked", HALF, "10,7"), (false, true));
}

#[test]
fn an_all_layer_takes_its_own_box_and_not_the_pane() {
    assert_eq!(
        heard(".down", ".all", HALF, "10,12"),
        (false, false),
        "inside its box, bare"
    );
    assert_eq!(
        heard(".down", ".all", HALF, "2,12"),
        (false, true),
        "outside its box the floor hears"
    );
}

#[test]
fn a_flipped_edge_scale_places_the_same_box() {
    // negative scale maps b's extent to (5..-5)+offset: the box is the same min/max
    let flipped = "scale: [-2.0], offset: [30.0, 30.0]";
    assert_eq!(heard(".down", ".marked", flipped, "10,7"), (true, false));
    assert_eq!(heard(".down", ".marked", flipped, "10,12"), (false, true));
}

mod hatch {
    use super::super::headless_page::program;
    use wb_core::headless::{Page, batch_text};

    const FIXTURE: &str = include_str!("headless_hit_order.bench");

    /// A handle 100 wide under `n` plain bars of width 1 on a 1.5 pitch: each gap is 0.5 units, 3 px of the 600 px box.
    fn reachable(n: usize) -> bool {
        let bars: Vec<String> = (0..n)
            .map(|i| {
                format!(
                    "el(.rect, .(x: {}, y: 0.0, width: 1.0, height: 10.0), [])",
                    i as f64 * 1.5
                )
            })
            .collect();
        let body = format!(
            "el(.rect, .(x: 0.0, y: 0.0, width: 100.0, height: 10.0, on: hold(notes, 36)), []), {}",
            bars.join(", ")
        );
        let mut page = Page::open(program(&FIXTURE.replace("{{BODY}}", &body)));
        let text = batch_text(&page.run_script("names\n"));
        !text.contains("not reachable")
    }

    #[test]
    #[ignore = "red (5zRexY): candidates() skips the rivals' cells past MOST_RIVALS (48), so a handle seen only in thin gaps is called unreachable"]
    fn red_probe_a_handle_between_many_thin_bars_is_still_reachable() {
        assert!(reachable(10), "10 bars");
        assert!(reachable(70), "70 bars: the gaps are bare in the page");
    }
}
