//! Undo by request: the history steps a request's writes made, told apart by identity, undone only when they are the
//! newest steps and nothing else came between.

use wb_agent::Ledger;

fn ledger(ids: &[u32]) -> Ledger {
    let mut l = Ledger::default();
    for id in ids {
        l.note(*id);
    }
    l
}

#[test]
fn the_steps_on_top_of_the_history_are_all_undone() {
    // history, newest first
    assert_eq!(ledger(&[3, 5]).plan_undo(&[5, 3, 2, 1]), Ok(2));
    assert_eq!(ledger(&[4]).plan_undo(&[4, 2, 1]), Ok(1));
}

#[test]
fn a_step_made_since_refuses_the_undo() {
    let why = ledger(&[3, 5]).plan_undo(&[9, 5, 3, 1]).unwrap_err();
    assert!(why.contains("since"), "{why}");
}

#[test]
fn a_step_between_the_requests_refuses_the_undo() {
    let why = ledger(&[3, 5]).plan_undo(&[5, 4, 3, 1]).unwrap_err();
    assert!(why.contains("between"), "{why}");
}

#[test]
fn a_step_that_left_the_history_is_not_asked_for() {
    // 5 was undone by the person and written over: it is in no undo stack now, 3 is on top
    assert_eq!(ledger(&[3, 5]).plan_undo(&[3, 1]), Ok(1));
    // all gone: nothing to take back
    assert_eq!(ledger(&[3, 5]).plan_undo(&[1]), Ok(0));
}

#[test]
fn an_equal_text_applied_anew_is_the_persons_not_the_requests() {
    // the person's step has a new id even when its text is the same as the request's
    assert!(
        ledger(&[3]).plan_undo(&[7, 1]).is_ok(),
        "3 left the history, so nothing is asked for"
    );
    assert_eq!(ledger(&[3]).plan_undo(&[7, 1]), Ok(0));
}

#[test]
fn an_amended_step_keeps_its_place_under_a_new_identity() {
    let mut l = ledger(&[3]);
    l.amend(3, 8);
    assert_eq!(l.plan_undo(&[8, 1]), Ok(1));
    assert_eq!(l.plan_undo(&[3, 1]), Ok(0), "the old identity is gone");
    l.remove(8);
    assert_eq!(l.plan_undo(&[1]), Ok(0));
}

#[test]
fn the_newest_step_is_known() {
    assert_eq!(ledger(&[3, 5]).last(), Some(5));
    assert_eq!(Ledger::default().last(), None);
}
