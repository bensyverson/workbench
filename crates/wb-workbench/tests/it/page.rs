//! `[wb.page-text]`: before stage 3 a part's cell shows its `text` hook. A part with no `text` placed in
//! the tree, and a part or a generated view placed twice, are refused (S405); a part left out of the
//! tree is not.

use crate::common;
use common::*;

const WIRED: &str = "  .wire(from: p.out.level, to: s.in.need)\n  .wire(from: p.out.level, to: s.in.level.north)\n";
const LETS: &str = "let p = Hub()\nlet s = Strict()\n  .lane(north)\n";

fn page(show: &str) -> wb_workbench::Composition {
    file(LETS, &["p", "s"], &format!("{WIRED}{show}"))
}

#[test]
fn s405_a_part_with_no_text_placed_in_the_tree() {
    only(&page("  .show(.row(items: [(1, p), (1, s)]))"), "S405", "`s`");
}

#[test]
fn s405_ok_a_part_with_no_text_left_out_of_the_tree() {
    clean(&page("  .show(p)"));
}

#[test]
fn s405_a_part_placed_twice() {
    only(&page("  .show(.row(items: [(1, p), (1, p)]))"), "S405", "twice");
}

#[test]
fn s405_a_generated_view_placed_twice() {
    only(
        &page("  .show(.column(items: [(1, .controls), (1, .row(items: [(1, p), (1, .controls)]))]))"),
        "S405",
        "controls",
    );
}

#[test]
fn s405_ok_splits_in_splits_and_tabs() {
    clean(&page(
        "  .show(.column(items: [(1, .controls), (2, .tabs(items: [p, .readouts]))]))",
    ));
}
