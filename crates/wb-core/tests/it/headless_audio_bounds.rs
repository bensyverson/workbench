//! An `expect audio=` bound that is not a finite number is refused, never skipped: a skipped bound let the line pass
//! (`above=NaN` held for any sound, `below=abc` beside a good `above=` was ignored).

use super::headless_audio::synth;
use wb_core::headless::{Page, Status, batch_text};

/// The block of `line` after half a second of a 440 Hz sine at 0.5 (peak about -6 dB).
fn status_of(line: &str) -> (Status, String) {
    let mut page = Page::open(synth("0.5"));
    let b = page.run_script(&format!("wait for=0.5\n{line}\n"));
    (b.blocks[1].status.clone(), batch_text(&b))
}

#[test]
fn a_bound_that_is_not_a_number_fails_the_line() {
    for line in [
        "expect audio=peak above=NaN",
        "expect audio=peak below=NaN",
        "expect audio=peak above=-200 below=abc",
        "expect audio=peak above=abc below=0",
        "expect audio=peak value=-6 within=abc",
    ] {
        let (status, text) = status_of(line);
        assert!(
            matches!(&status, Status::Error { message, .. } if message.contains("is not a number")),
            "`{line}` was not refused for its bound: {text}"
        );
    }
}

#[test]
fn a_range_of_numbers_still_holds() {
    let (status, text) = status_of("expect audio=peak above=-12 below=0");
    assert!(matches!(status, Status::Ok), "{text}");
}
