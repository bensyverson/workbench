//! Review revC84: on Lens Bench's page, edits that keep one part and build the other (a stage literal, a design literal,
//! the undo of each, a refused edit between them) leave the page showing what a fresh open of the text in force shows.

use super::lens_bench_fixture::{WORKBENCH, run_files};
use wb_core::live_bench::LiveBench;

fn fresh_show(text: &str) -> String {
    let files = run_files();
    let mut b = LiveBench::open("lens-bench.bench", text, &files)
        .expect("composes")
        .expect("holds a workbench");
    page(&mut b)
}

/// What the page shows after two frames, which draw the views from the parts' states.
fn page(b: &mut LiveBench) -> String {
    let mut out = format!("{:?}", b.show());
    for _ in 0..2 {
        out.push_str(&format!("{:?}", b.frame(0.1)));
    }
    out
}

#[test]
fn a_page_after_edits_of_one_part_and_their_undo_shows_what_a_fresh_open_shows() {
    let files = run_files();
    let mut b = LiveBench::open("lens-bench.bench", WORKBENCH, &files)
        .expect("composes")
        .expect("holds a workbench");
    let _ = b.show();
    let stage = WORKBENCH.replacen("z: 2.4, size: 0.5", "z: 3.4, size: 0.9", 1);
    let design = stage.replacen("radius: 321.0", "radius: 322.0", 1);
    let refused = design.replacen(", stop: true", "", 1);
    // the oracle sees both edits
    assert_ne!(fresh_show(WORKBENCH), fresh_show(&stage), "the stage literal shows");
    assert_ne!(fresh_show(&stage), fresh_show(&design), "the design literal shows");
    let steps: [(&str, &str); 6] = [
        ("stage literal", &stage),
        ("design literal", &design),
        ("refused", &refused),
        ("back to the stage literal's text", &stage),
        ("back to the original", WORKBENCH),
        ("design literal again", &design),
    ];
    for (what, text) in steps {
        match b.retext(text) {
            Ok(_) => assert_eq!(b.in_force(), text, "{what}"),
            Err(_) => assert!(what == "refused", "{what}: refused"),
        }
        let want = if what == "refused" {
            b.in_force().to_owned()
        } else {
            text.to_owned()
        };
        assert_eq!(
            page(&mut b),
            fresh_show(&want),
            "{what}: the page differs from a fresh open"
        );
    }
}
