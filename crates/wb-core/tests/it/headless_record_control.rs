//! `wb run` plays a `.record` Control by its fields and reads the state with `expect state=` (leaf LT9DZh):
//! `control name=<c> <field>=<value> …` fills the record (a field left out takes its default), and `expect state=<path>`
//! compares the state at a key path — `<field>`, `<record>.<field>`, `<list>[<i>]` — with the usual comparators.

use super::headless_page::program;
use wb_core::headless::{Page, Status, batch_text};

const PICK: &str = include_str!("headless_pick.bench");

fn pick() -> Page {
    Page::open(program(PICK))
}

#[test]
fn control_plays_a_record_by_its_fields_and_expect_state_reads_the_result() {
    let mut page = pick();
    let b = page.run_script(
        "control name=pick n=7 label=\"hi\"\n\
         expect state=picked value=7\n\
         expect state=label has=hi\n\
         expect state=last.label has=hi\n\
         expect state=seen[0] value=7\n",
    );
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn a_field_left_out_takes_the_records_default() {
    let mut page = pick();
    let b = page.run_script("control name=pick n=2\nexpect state=picked value=2\nexpect state=label value=none\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn an_unknown_field_is_refused_and_changes_nothing() {
    let mut page = pick();
    let b = page.run_script("control name=pick bogus=1\n");
    match &b.blocks[0].status {
        Status::Error { code, message, tip } => {
            assert_eq!(code, "N012", "{message}");
            assert!(message.contains("bogus"), "{message}");
            assert!(!tip.is_empty(), "the refusal teaches");
        }
        s => panic!("{s:?}"),
    }
    let b = page.run_script("expect state=picked value=0\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn a_record_plays_with_a_field_left_out_and_refuses_one_it_has_no_default_for() {
    let mut page = pick();
    // `note` takes its default
    let b = page.run_script("control name=bump by=4\nexpect state=picked value=4\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    // `by` has no default and is left out
    let b = page.run_script("control name=bump note=hi\n");
    match &b.blocks[0].status {
        Status::Error { code, message, tip } => {
            assert_eq!(code, "N012", "{message}");
            assert!(message.contains("by"), "{message}");
            assert!(!tip.is_empty(), "the refusal teaches");
        }
        s => panic!("{s:?}"),
    }
}

#[test]
fn the_other_forms_still_play() {
    let mut page = pick();
    // the slider form's path lands its input at the next instant a `wait` runs, as it always has
    let b = page.run_script("control name=gain value=2.5\nwait for=1\nexpect state=picked above=2\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}
