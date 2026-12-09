//! A panel is what a person reads: `print pane=` and `expect pane=` read its boxes' text (leaf w9yhPe).

use super::headless_page::example;
use wb_core::headless::{Page, batch_text};

#[test]
fn a_panel_pane_prints_its_boxes_text() {
    let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
    let b = page.run_script("print pane=design.readouts\n");
    let text = batch_text(&b);
    assert!(text.contains("EFL"), "{text}");
}

pub(super) fn epidemic() -> Page {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/epidemic");
    Page::open(super::headless_page::open_dir(&root, "program.bench"))
}

#[test]
fn names_says_where_a_control_with_a_to_writes() {
    let b = epidemic().run_script("names\n");
    let text = batch_text(&b);
    assert!(
        text.contains("control name=spread  # number range 0.05...2 step 0.01, writes outbreak.spread\n"),
        "{text}"
    );
    assert!(text.contains("writes outbreak.sick\n"), "{text}");
}

#[test]
fn the_epidemics_summary_panel_reads() {
    let b = epidemic().run_script("print pane=summary\n");
    let text = batch_text(&b);
    assert!(text.contains("  view summary  "), "{text}");
}

fn fm() -> Page {
    Page::open(example("fm-synth", "fm-synth.bench"))
}

#[test]
fn a_tabs_box_reads_its_shown_tab_and_every_label() {
    let text = batch_text(&fm().run_script("print pane=patch\n"));
    assert!(text.contains("operator a"), "{text}");
    assert!(text.contains("tab \"op a\" (shown)"), "{text}");
    assert!(text.contains("tab \"op m\"\n"), "{text}");
    assert!(text.contains("tab \"cables\"\n"), "{text}");
    assert!(
        !text.contains("operator m"),
        "a hidden tab's content is not read: {text}"
    );
    assert!(!text.contains("operator b"), "{text}");
}

#[test]
fn expect_pane_does_not_pass_on_a_hidden_tabs_text() {
    let b = fm().run_script("expect pane=patch has=\"operator m\"\n");
    assert!(b.failed(), "{}", batch_text(&b));
}

#[test]
fn tab_reads_another_tab_and_marks_it_shown() {
    let text = batch_text(&fm().run_script("print pane=patch tab=\"op m\"\n"));
    assert!(text.contains("tab \"op m\" (shown)"), "{text}");
    assert!(text.contains("tab \"op a\"\n"), "{text}");
    assert!(text.contains("operator m"), "{text}");
    assert!(!text.contains("operator a"), "{text}");
    let b = fm().run_script("expect pane=patch tab=\"op m\" has=\"operator m\"\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn an_unknown_tab_is_refused_naming_the_labels() {
    let b = fm().run_script("print pane=patch tab=nope\n");
    let text = batch_text(&b);
    assert!(b.failed(), "{text}");
    assert!(text.contains("op m") && text.contains("cables"), "{text}");
}

#[test]
fn expect_has_reads_a_panels_text() {
    let mut page = Page::open(example("lens-bench", "lens-bench.bench"));
    let b = page.run_script("expect pane=design.readouts has=EFL\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}
