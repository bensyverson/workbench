//! Covering is judged within one coordinate space: elements of two embedded <svg>s that HTML flow lays
//! side by side cannot cover each other, though headless has no layout to place them apart (leaf 5lNdTg).
//! Within one svg the paint-order cover still refuses a mark that is truly covered.

use super::headless_page::program;
use wb_core::headless::{NameKind, Page, Row};

const TWO_SVGS: &str = include_str!("headless_hit_svgs_two.bench");
const ONE_SVG: &str = include_str!("headless_hit_svgs_one.bench");
const UNWRAPPED: &str = include_str!("headless_hit_svgs_unwrapped.bench");
const COVERED_IN_ONE: &str = include_str!("headless_hit_svgs_covered.bench");

/// The element rows of a page's names, as (line, about).
fn elements(fixture: &str) -> Vec<(String, String)> {
    let b = Page::open(program(fixture)).run_script("names\n");
    b.blocks[0]
        .rows
        .iter()
        .filter_map(|r| match r {
            Row::Name {
                kind: NameKind::Element,
                line,
                about,
                ..
            } => Some((line.clone(), about.clone())),
            _ => None,
        })
        .collect()
}

/// Whether an element line is offered runnable: not a comment, not judged covered.
fn offered(line: &str, about: &str) -> bool {
    !line.starts_with('#') && !about.contains("not reachable")
}

fn find(rows: &[(String, String)], path: &str) -> Option<(String, String)> {
    rows.iter().find(|(l, _)| l.contains(path)).cloned()
}

/// Two svgs side by side in HTML flow: a person clicks either mark, so headless offers both. It has no
/// layout to place the svgs apart, and must not claim one covers the other.
#[test]
fn marks_in_two_embedded_svgs_are_both_offered() {
    let rows = elements(TWO_SVGS);
    let a = find(&rows, "cards/a/0/0").expect("card a's mark is listed");
    let b = find(&rows, "cards/b/0/0").expect("card b's mark is listed");
    assert!(
        offered(&a.0, &a.1),
        "card a's mark must be offered, got: {} # {}",
        a.0,
        a.1
    );
    assert!(
        offered(&b.0, &b.1),
        "card b's mark must be offered, got: {} # {}",
        b.0,
        b.1
    );
}

/// Within one svg, paint order still refuses a mark that is truly covered: a regression guard.
#[test]
fn a_mark_truly_covered_within_one_svg_is_still_refused() {
    let rows = elements(ONE_SVG);
    let lower = find(&rows, "one/0").expect("the lower mark is listed");
    let upper = find(&rows, "one/1").expect("the upper mark is listed");
    assert!(
        !offered(&lower.0, &lower.1),
        "the covered mark must be refused, got: {} # {}",
        lower.0,
        lower.1
    );
    assert!(
        lower.1.contains("covered by"),
        "the reason names the cover: {}",
        lower.1
    );
    assert!(
        offered(&upper.0, &upper.1),
        "the covering mark must be offered, got: {} # {}",
        upper.0,
        upper.1
    );
}

/// The split is on the svg viewport, not on flex-wrap: an unwrapped (block) two-card layout places the svgs
/// apart too, so both marks are offered.
#[test]
fn unwrapped_svgs_are_both_offered() {
    let rows = elements(UNWRAPPED);
    let a = find(&rows, "cards/a/0/0").expect("card a's mark is listed");
    let b = find(&rows, "cards/b/0/0").expect("card b's mark is listed");
    assert!(
        offered(&a.0, &a.1),
        "card a's mark must be offered, got: {} # {}",
        a.0,
        a.1
    );
    assert!(
        offered(&b.0, &b.1),
        "card b's mark must be offered, got: {} # {}",
        b.0,
        b.1
    );
}

/// In a multi-svg view, a mark truly covered by a mark of its own svg is still refused; the covering mark and
/// the other card's mark are offered.
#[test]
fn a_covered_mark_within_one_svg_of_a_multi_svg_view_is_still_refused() {
    let rows = elements(COVERED_IN_ONE);
    let lower = find(&rows, "cards/a/0/0").expect("card a's lower mark is listed");
    let upper = find(&rows, "cards/a/0/1").expect("card a's upper mark is listed");
    let b = find(&rows, "cards/b/0/0").expect("card b's mark is listed");
    assert!(
        !offered(&lower.0, &lower.1),
        "the covered mark must be refused, got: {} # {}",
        lower.0,
        lower.1
    );
    assert!(
        lower.1.contains("covered by") && lower.1.contains("cards/a/0/1"),
        "the reason names the cover within the same svg: {}",
        lower.1
    );
    assert!(
        offered(&upper.0, &upper.1),
        "the covering mark must be offered, got: {} # {}",
        upper.0,
        upper.1
    );
    assert!(
        offered(&b.0, &b.1),
        "the other card's mark must be offered, got: {} # {}",
        b.0,
        b.1
    );
}
