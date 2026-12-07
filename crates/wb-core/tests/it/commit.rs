//! A commit from the live views (leaf p8UBsO): the one text edit a Grip's release hands the editor core. It is one undo
//! step whatever was typed around it, and it is refused when the text changed since the drag began.

use wb_abi::Request;
use wb_abi::schema::sentinel::NO_CARET;
use wb_core::Session;

const DOC: &str = "bench 1\nfn one() -> int { return 1 }\n";

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn hash_of(s: &str) -> u32 {
    wb_abi::text_hash(s.encode_utf16())
}

fn opened() -> Session {
    let mut s = Session::new();
    s.init();
    s.load("a.bench", &units(DOC), 0.0);
    s
}

fn text_of(s: &Session) -> String {
    String::from_utf16(&s.text_units()).expect("text")
}

#[test]
fn a_commit_is_one_undo_step_whatever_was_typed_before_and_after() {
    let mut s = opened();
    s.edit(7, 7, &units("\n"), 100.0).unwrap();
    let text = text_of(&s);
    let at = text.find("1 }").unwrap();
    let f = s.commit(at, 1, &units("27"), hash_of(&text), 101.0).expect("applied");
    let step = f.edit.expect("the editor applies it as a step");
    assert_eq!((step.start as usize, step.del, step.text.clone()), (at, 1, units("27")));
    assert_eq!(step.caret, NO_CARET);
    assert_eq!(f.undo_depth, 2, "the newline and the commit");
    // typing right after must not merge into it either
    s.edit(at + 2, at + 2, &units(" "), 102.0).unwrap();
    let typed = s.undo(103.0).expect("undoes the typing");
    assert_eq!(typed.edit.unwrap().text, Vec::<u16>::new());
    let back = s.undo(104.0).expect("undoes the commit alone");
    let step = back.edit.unwrap();
    assert_eq!((step.start as usize, step.del, step.text), (at, 2, units("1")));
    assert!(text_of(&s).contains("return 1 }"));
}

#[test]
fn a_commit_against_text_that_changed_is_refused() {
    let mut s = opened();
    let old = hash_of(DOC);
    s.edit(7, 7, &units("\n"), 1.0).unwrap();
    assert!(s.commit(30, 1, &units("2"), old, 2.0).is_none());
    assert_eq!(text_of(&s), "bench 1\n\nfn one() -> int { return 1 }\n");
}

#[test]
fn a_commit_outside_the_text_is_refused_not_a_panic() {
    let mut s = opened();
    assert!(s.commit(9999, 1, &units("2"), hash_of(DOC), 2.0).is_none());
}

#[test]
fn a_commit_asks_for_a_new_settle_like_any_edit() {
    let mut s = opened();
    let f = s.commit(29, 1, &units("2"), hash_of(DOC), 5.0).expect("applied");
    assert!(f.requests.iter().any(|r| matches!(r, Request::Timer { .. })));
}
