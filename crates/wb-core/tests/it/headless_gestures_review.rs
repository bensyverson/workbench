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

#[test]
fn a_pointer_held_on_a_node_a_rebuild_removed_is_cancelled_not_released_later() {
    // the page drops an event for a removed node and sends the cancel when it loses the capture
    let mut page = pads();
    let b = page.run_script(
        "hold label=Kick\nedit file=main.bench find=\"key: \\\"kick\\\"\" with=\"key: \\\"boom\\\"\"\nrelease\n",
    );
    assert!(!b.blocks[1].status.failed(), "{}", batch_text(&b));
    assert!(
        b.blocks[2].status.failed(),
        "nothing is held after the rebuild: {}",
        batch_text(&b)
    );
}

#[test]
fn a_press_on_a_send_button_delivers_its_record_to_the_run() {
    let counter = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/headless_counter.bench"),
    )
    .expect("the counter fixture");
    let mut page = Page::open(program(&counter));
    // a record is an input, so it steps the run once outside the clock: the step (1) and its `by` (1), once per press
    let b = page.run_script("wait for=1\nexpect text=counter has=\"n = 11\"\npress label=Bump\nwait for=1\nexpect text=counter has=\"n = 23\"\npress label=Bump\nwait for=1\nexpect text=counter has=\"n = 35\"\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn a_for_that_is_not_seconds_is_refused_before_the_press() {
    for line in ["hold label=Kick for=abc", "key code=KeyA for=abc"] {
        let mut page = pads();
        let b = page.run_script(line);
        assert!(b.blocks[0].status.failed(), "{line}: {}", batch_text(&b));
        // the run heard nothing: the bad `for` is refused before the pointer or key goes down
        let b = page.run_script("wait for=0.3\nexpect text=drums has=\"voice: none\"\n");
        assert!(!b.failed(), "{line}: nothing was pressed: {}", batch_text(&b));
    }
}
