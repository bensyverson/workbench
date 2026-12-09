//! Addressing the FM synth's keyboard (leaf eqNPAX): a view whose keys are keyed `0`, `1`, ... beside unkeyed siblings and
//! whose letters are drawn in pixel layers lifted out of the key. `names` prints addresses a script can run as printed,
//! a point on a key holds that key, and `label=` is the text a person reads on it.

use super::headless_page::example;
use wb_core::headless::{Page, batch_text};

fn fm() -> Page {
    Page::open(example("fm-synth", "fm-synth.bench"))
}

/// The `names` lines (past the row's `element ` kind) that start with `verb` and address a piano key.
fn piano_lines(page: &mut Page) -> Vec<String> {
    batch_text(&page.run_script("names\n"))
        .lines()
        .filter_map(|l| l.trim_start().strip_prefix("element "))
        .filter(|l| l.contains("el=piano/"))
        .map(|l| l.split("  #").next().unwrap_or(l).to_owned())
        .collect()
}

/// Each `stride`th piano key's printed address, from the first, runs as printed (a fresh page for each: half a second of
/// a debug build's work).
fn the_piano_addresses_run_as_printed(stride: usize) {
    let mut page = fm();
    let lines = piano_lines(&mut page);
    assert_eq!(lines.len(), 25, "{lines:?}");
    for l in lines.into_iter().step_by(stride) {
        let b = fm().run_script(&format!("{l}\n"));
        assert!(!b.failed(), "`{l}` did not run: {}", batch_text(&b));
    }
}

/// The fast suite's sample of the 25 keys below: every twelfth from the first, which takes the first key, a middle
/// white and the last (the view draws the whites first, so it is a black one).
#[test]
fn a_sample_of_the_element_addresses_names_prints_for_the_piano_runs_as_printed() {
    the_piano_addresses_run_as_printed(12);
}

#[test]
#[ignore = "prerelease"]
fn every_element_address_names_prints_for_the_piano_runs_as_printed() {
    the_piano_addresses_run_as_printed(1);
}

#[test]
fn a_key_named_like_an_unkeyed_siblings_place_is_still_addressable() {
    // the keyboard's background rect is the first unkeyed sibling and the lowest key is keyed "0"
    let b = fm().run_script("hold el=piano/0/0 for=0.5\nexpect text=epiano has=\"1 of 6 voices sounding\"\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn an_unkeyed_element_that_shares_a_keys_name_is_still_a_distinct_path() {
    let b = fm().run_script("press el=piano/0/#0\n");
    let text = batch_text(&b);
    // the background does not take a gesture: the path resolves, and the gesture is refused for that reason
    assert!(text.contains("WB030"), "{text}");
    assert!(!text.contains("no element"), "{text}");
}

#[test]
fn a_point_on_a_key_holds_that_key() {
    let b = fm().run_script("hold view=piano at=28,120 for=0.5\nexpect text=epiano has=\"1 of 6 voices sounding\"\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

/// Each `stride`th piano key's landed point hits that key; returns how many keys it checked of the 25.
fn the_landed_points_hit_their_keys(stride: usize) -> usize {
    let mut page = fm();
    let text = batch_text(&page.run_script("names\n"));
    let mut checked = 0;
    for l in text.lines().filter(|l| l.contains("el=piano/")).step_by(stride) {
        let path = l.split("el=").nth(1).and_then(|r| r.split_whitespace().next()).unwrap();
        let at = l
            .split("# ")
            .nth(1)
            .and_then(|a| a.strip_prefix("at "))
            .and_then(|a| a.split_whitespace().next())
            .unwrap_or_else(|| panic!("no landed point on `{l}`"));
        let b = fm().run_script(&format!(
            "hold view=piano at={at} for=0.2\nexpect text=epiano has=\"voices sounding\"\n"
        ));
        assert!(!b.failed(), "{l}: {}", batch_text(&b));
        let b = fm().run_script(&format!("hold el={path} for=0.2\n"));
        assert!(!b.failed(), "{l}");
        checked += 1;
    }
    checked
}

/// The fast suite's sample of the 25 keys below: every twelfth, the first, a middle and the last.
#[test]
fn a_sample_of_the_point_names_prints_for_a_key_hits_that_key() {
    assert_eq!(the_landed_points_hit_their_keys(12), 3);
}

#[test]
#[ignore = "prerelease"]
fn the_point_names_prints_for_a_key_hits_that_key() {
    assert_eq!(the_landed_points_hit_their_keys(1), 25);
}

#[test]
fn a_black_key_wins_over_the_white_key_it_covers() {
    // C# (note 49) sits over the boundary of the first two white keys, at x 28..52 in frame units, y up to 90
    let a = fm().run_script("hold view=piano at=48,40 for=0.2\n");
    let b = fm().run_script("hold label=\"S\" for=0.2\n");
    assert!(!a.failed() && !b.failed(), "{} {}", batch_text(&a), batch_text(&b));
    let (ta, tb) = (batch_text(&a), batch_text(&b));
    let audio = |t: &str| {
        t.lines()
            .find(|l| l.trim_start().starts_with("audio"))
            .map(str::to_owned)
    };
    assert_eq!(audio(&ta), audio(&tb), "{ta}\n{tb}");
}

#[test]
fn label_is_the_letter_drawn_on_the_key() {
    let mut page = fm();
    let names = batch_text(&page.run_script("names\n"));
    assert!(names.contains("# at ") && names.contains("label \"Z\""), "{names}");
    let b = page.run_script("hold label=\"Z\" for=0.5\nexpect text=epiano has=\"1 of 6 voices sounding\"\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn the_letter_and_the_note_pick_the_same_key() {
    // `label="Q"` is drawn on the key of note 60; the control's button for note 60 reads "60": both sound alike
    let a = fm().run_script("hold label=\"Q\" for=0.5\n");
    let b = fm().run_script("hold label=\"60\" for=0.5\n");
    assert!(!a.failed() && !b.failed(), "{} {}", batch_text(&a), batch_text(&b));
    let audio = |t: &str| {
        t.lines()
            .find(|l| l.trim_start().starts_with("audio"))
            .map(str::to_owned)
    };
    assert_eq!(audio(&batch_text(&a)), audio(&batch_text(&b)));
}

#[test]
fn a_label_that_no_key_draws_lists_the_letters() {
    let b = fm().run_script("hold label=\"nope\" for=0.5\n");
    let text = batch_text(&b);
    assert!(text.contains("WB022") && text.contains("\"Z\""), "{text}");
}
