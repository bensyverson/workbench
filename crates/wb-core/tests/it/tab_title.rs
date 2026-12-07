//! The title a view's tab shows (leaf `xx8mEe`): the view's own `///` title, else its name made readable, and the part's
//! name added when two tabs would read the same.

use wb_core::tab_title::{readable, title_of, told_apart};

#[test]
fn a_name_is_made_readable_by_splitting_its_words() {
    assert_eq!(readable(".controls"), "Controls");
    assert_eq!(readable("crossSection"), "Cross section");
    assert_eq!(readable("cross-section"), "Cross section");
    assert_eq!(readable("cross_section"), "Cross section");
    assert_eq!(readable("floor"), "Floor");
    assert_eq!(readable("spotDiagramMTF"), "Spot diagram MTF");
    assert_eq!(readable(""), "");
}

#[test]
fn a_declared_title_wins_and_a_label_that_is_only_the_name_is_made_readable() {
    assert_eq!(title_of("Floor", "floor"), "Floor");
    assert_eq!(title_of("Cross section (side)", "crossSection"), "Cross section (side)");
    // the doc title missing: the label the checker gives is the name itself
    assert_eq!(title_of("crossSection", "crossSection"), "Cross section");
    assert_eq!(title_of("", ".controls"), "Controls");
}

#[test]
fn two_tabs_that_read_the_same_say_which_part_each_is_of() {
    let told = told_apart(vec![
        ("Floor".into(), Some("stage".into())),
        ("Floor".into(), Some("design".into())),
        ("Controls".into(), None),
        ("Look".into(), Some("stage".into())),
    ]);
    assert_eq!(told, ["Floor \u{b7} stage", "Floor \u{b7} design", "Controls", "Look"]);
}

#[test]
fn a_repeat_with_no_part_is_left_as_it_is() {
    let told = told_apart(vec![("Text".into(), None), ("Text".into(), None)]);
    assert_eq!(told, ["Text", "Text"]);
}
