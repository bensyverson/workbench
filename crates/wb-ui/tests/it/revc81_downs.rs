//! Review revC81 probes of d2505a1e (`Downs` counts a button's holders by source): what a buttons record that names no
//! place does, and that a chord and two sources still behave.

use wb_ui::controls::{Control, Field, Kind, Record, Schema};
use wb_ui::hold_marks::{Downs, Source};

fn pads() -> Control {
    Control::new(
        "pads",
        Kind::Buttons {
            buttons: vec!["a".into(), "b".into()],
            keys: Vec::new(),
            gamepad: Vec::new(),
        },
        Schema { fields: Vec::new() },
    )
}

fn rec(a: bool, b: bool) -> Record {
    Record::new().with("a", Field::Bool(a)).with("b", Field::Bool(b))
}

/// `observe`'s own comment: "a field that is no bool names no place: the record is the run's, to be refused where it
/// belongs", as the trigger branch does for an `on` that is no bool.
#[test]
fn a_buttons_record_with_a_field_that_is_no_bool_is_the_runs() {
    let c = pads();
    let mut downs = Downs::default();
    let odd = Record::new().with("a", Field::Num(1.0)).with("b", Field::Bool(false));
    assert!(
        downs.observe(&c, &odd, Source::Key),
        "delivered, to be refused by the run"
    );
    assert!(!downs.any(), "and it holds nothing");
    // a real press after it still lands
    assert!(downs.observe(&c, &rec(true, false), Source::Key));
}

/// A buttons record that names none of the buttons (each field left to its default) names no place: it passes, as a
/// trigger record with no `index` or `on` does and as every other kind does.
#[test]
fn a_buttons_record_that_names_no_button_is_the_runs() {
    let c = pads();
    let mut downs = Downs::default();
    assert!(downs.observe(&c, &Record::new(), Source::Other));
}

/// What must still hold: a chord's second key re-says the first, and only the last source's up releases.
#[test]
fn a_chord_and_a_second_source_still_count_right() {
    let c = pads();
    let mut downs = Downs::default();
    assert!(downs.observe(&c, &rec(true, false), Source::Key), "A down");
    assert!(downs.observe(&c, &rec(true, true), Source::Key), "S down: b goes on");
    assert!(
        !downs.observe(&c, &rec(true, false), Source::Device),
        "the pad holds a too: nothing new"
    );
    assert!(
        !downs.observe(&c, &rec(false, true), Source::Key),
        "A up: the pad holds a, the key b: nothing changes"
    );
    assert!(downs.holds("pads", None, "button:a"), "the pad still holds a");
    assert!(
        !downs.observe(&c, &rec(true, true), Source::Key),
        "the key re-says what it holds"
    );
    assert!(
        !downs.observe(&c, &rec(false, false), Source::Device),
        "the pad lets go of a; the key holds it"
    );
    assert!(
        downs.observe(&c, &rec(false, false), Source::Key),
        "the key's up is the release"
    );
    assert!(!downs.any());
}
