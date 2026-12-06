//! `web/test/fixtures/view-frames.json` is what the diff makes of the fixture views now, so the page's
//! test applies the frames the core really writes.

#[test]
fn the_committed_frames_are_the_diffs_output() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/test/fixtures/view-frames.json");
    let committed = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        committed == common::golden::json(),
        "web/test/fixtures/view-frames.json is stale. Regenerate it: cargo run -p wb-ui --example gen_view_frames > web/test/fixtures/view-frames.json"
    );
}

use crate::common;
