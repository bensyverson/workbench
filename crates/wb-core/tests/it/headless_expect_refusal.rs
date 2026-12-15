//! An `expect` refused for its arguments is an assertion that failed (`WB026`: no cascade); `above=` with `below=` is a
//! range; a line that does not parse at all still cascades (the batch rule).

use super::headless_page::program;
use wb_core::headless::{Page, Status, batch_text};

const PADS: &str = include_str!("headless_pads.bench");

fn pads() -> Page {
    Page::open(program(&PADS.replace("{{SNARE}}", "37")))
}

/// Each refusal of an `expect`'s arguments, then a `wait` that must still run.
const REFUSED: &[&str] = &[
    "expect out=last changed=true",
    "expect out=last value=1 has=x",
    "expect foo=1 value=1",
    "expect out=last",
    "expect out=last within=2",
    "expect value=1",
    "expect out=last above=1 value=1",
];

#[test]
fn an_expect_refused_for_its_arguments_fails_as_wb026_and_cascades_nothing() {
    for line in REFUSED {
        let mut page = pads();
        let b = page.run_script(&format!("{line}\nwait for=1\nexpect out=last above=-1\n"));
        assert!(
            matches!(&b.blocks[0].status, Status::Error { code, .. } if code == "WB026"),
            "`{line}` is an assertion failure: {}",
            batch_text(&b)
        );
        assert!(
            matches!(b.blocks[1].status, Status::Ok),
            "`{line}` cascaded the next act: {}",
            batch_text(&b)
        );
        assert!(
            matches!(b.blocks[2].status, Status::Ok),
            "`{line}` cascaded the next assertion: {}",
            batch_text(&b)
        );
    }
}

#[test]
fn the_refusal_says_what_was_wrong() {
    let mut page = pads();
    let b = page.run_script("expect out=last changed=true\n");
    match &b.blocks[0].status {
        Status::Error { message, tip, .. } => {
            assert!(message.contains("changed=") && message.contains("true"), "{message}");
            assert!(tip.contains("changed=yes"), "{tip}");
        }
        s => panic!("{s:?}"),
    }
}

#[test]
fn a_line_that_does_not_parse_still_cascades() {
    for line in ["expect out=last bogus", "frobnicate x=1", "expect out=\"last"] {
        let mut page = pads();
        let b = page.run_script(&format!("{line}\nwait for=1\n"));
        assert!(
            matches!(b.blocks[1].status, Status::Cascaded { .. }),
            "`{line}` is bad grammar and cascades: {}",
            batch_text(&b)
        );
    }
}

#[test]
fn above_with_below_is_a_range_and_both_must_hold() {
    let mut page = pads();
    // `last` is 0 at the start
    let b = page.run_script("expect out=last above=-1 below=5\n");
    assert!(!b.failed(), "inside the range: {}", batch_text(&b));
    let b = page.run_script("expect out=last above=1 below=5\n");
    assert!(b.failed(), "under the floor: {}", batch_text(&b));
    let b = page.run_script("expect out=last above=-5 below=-1\n");
    assert!(b.failed(), "over the ceiling: {}", batch_text(&b));
}

#[test]
fn the_range_reads_for_audio_too() {
    // a drone at 440 Hz sounding at about -6 dB peak
    let mut page = Page::open(super::headless_audio::synth("0.5"));
    let b = page.run_script("wait for=0.5\nexpect audio=peak above=-20 below=0\n");
    assert!(!b.failed(), "inside the range: {}", batch_text(&b));
    let b = page.run_script("wait for=0.5\nexpect audio=peak above=-3 below=0\n");
    assert!(b.failed(), "under the floor: {}", batch_text(&b));
    let b = page.run_script("wait for=0.5\nexpect audio=peak above=-20 below=-10\n");
    assert!(b.failed(), "over the ceiling: {}", batch_text(&b));
}

#[test]
fn a_failed_lacks_says_what_it_should_not_hold() {
    // 2026-12-14 text dogfood: a failed `lacks=` read as a failed `has=`. drums holds "voice".
    let mut page = pads();
    let b = page.run_script("expect text=drums lacks=voice\n");
    match &b.blocks[0].status {
        Status::Error { message, .. } => {
            assert!(message.contains("lacking"), "{message}");
            assert!(!message.contains("not having"), "{message}");
        }
        s => panic!("{s:?}"),
    }
    // and a `has=` failure still reads as it did
    let b = page.run_script("expect text=drums has=nope\n");
    match &b.blocks[0].status {
        Status::Error { message, .. } => assert!(message.contains("not having"), "{message}"),
        s => panic!("{s:?}"),
    }
}

#[test]
fn a_failure_shows_lines_joined_as_has_writes_them() {
    let src = PADS.replace("{{SNARE}}", "37").replace(
        "return \"voice: {voice(st.last)}, held {st.held}\"",
        "return \"one\\ntwo\"",
    );
    let mut page = Page::open(program(&src));
    let b = page.run_script("expect text=drums has=\"nope\"\nexpect text=drums has=\"one\\ntwo\"\n");
    match &b.blocks[0].status {
        Status::Error { message, .. } => assert!(message.contains("one\\ntwo"), "{message}"),
        s => panic!("{s:?}"),
    }
    assert!(
        matches!(b.blocks[1].status, Status::Ok),
        "the text it printed holds: {}",
        batch_text(&b)
    );
}
