//! Review probes (rev72c) for `expect`'s comparators and addressing.

use super::headless_page::program;
use wb_core::headless::{Page, batch_text};

const PADS: &str = include_str!("headless_pads.bench");

fn pads() -> Page {
    Page::open(program(&PADS.replace("{{SNARE}}", "37")))
}

fn stringy() -> Page {
    let src = PADS
        .replace("{{SNARE}}", "37")
        .replace(
            "record State { out last: int, held: int }",
            "record State { out last: int, held: int, out tag: String }",
        )
        .replace("State(last: 0, held: 0)", "State(last: 0, held: 0, tag: \"42\")");
    Page::open(program(&src))
}

#[test]
fn two_comparators_are_refused_or_both_checked() {
    let mut page = pads();
    // last is 0 at the start: `above=-1` holds, `below=-5` does not
    let b = page.run_script("expect out=last above=-1 below=-5\n");
    assert!(b.failed(), "the second comparator was ignored: {}", batch_text(&b));
}

#[test]
fn a_string_output_that_reads_as_a_number_holds_value_of_its_text() {
    let mut page = stringy();
    let b = page.run_script("expect out=tag value=42\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}
