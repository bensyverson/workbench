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

/// An edit of the Program: `del` units at `start` become `with`, made on the text with `base_hash`.
fn edit(start: usize, del: u32, with: &str, base_hash: u32) -> wb_abi::Commit {
    wb_abi::Commit {
        file: None,
        start: start as u32,
        del,
        text: units(with),
        base_hash,
    }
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
    let f = s
        .commit(&[edit(at, 1, "27", hash_of(&text))], 0, 101.0)
        .expect("applied");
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
    let f = s
        .commit(&[edit(30, 1, "2", old)], 0, 2.0)
        .expect("a frame that lists the refusal");
    assert!(f.edit.is_none(), "nothing is written");
    assert_eq!(text_of(&s), "bench 1\n\nfn one() -> int { return 1 }\n");
    let listed = s
        .diagnostics()
        .into_iter()
        .filter(|e| e.code == wb_core::TIMELINE_DROPPED)
        .count();
    assert_eq!(listed, 1, "the refusal is listed as H012, not silent");
}

#[test]
fn a_commit_outside_the_text_is_refused_not_a_panic() {
    let mut s = opened();
    let f = s.commit(&[edit(9999, 1, "2", hash_of(DOC))], 0, 2.0);
    assert!(f.is_none_or(|f| f.edit.is_none()));
    assert_eq!(text_of(&s), DOC);
}

/// A refused commit is listed once, not twice: the drop note is the listing, so it names the file
/// and the reason, and the per-file refused-edit finding does not repeat it (session 78).
#[test]
fn a_refused_commit_lists_its_file_once_not_twice() {
    let mut s = opened();
    let f = s
        .commit(&[edit(9999, 1, "2", hash_of(DOC))], 0, 2.0)
        .expect("a frame that lists the drop");
    assert!(f.edit.is_none(), "nothing is written");
    let list = s.diagnostics();
    let named: Vec<_> = list.iter().filter(|e| e.message.contains("a.bench")).collect();
    assert_eq!(
        named.len(),
        1,
        "the file is named exactly once, in the drop note: {list:?}"
    );
    assert!(
        named[0].message.contains("the edit's range is not in the text"),
        "the drop note carries the reason in words: {}",
        named[0].message
    );
    assert!(
        !list.iter().any(|e| e.message.contains("nothing of it is kept")),
        "the per-file finding does not list the same refusal again: {list:?}"
    );
}

#[test]
fn a_commit_made_before_the_timeline_moved_is_dropped_and_listed_as_h012() {
    let mut s = opened();
    s.edit(7, 7, &units("\n"), 1.0).unwrap();
    let id = s.step().expect("a step").id;
    // the run worker moved the timeline twice: the editor core has heard of two moves
    s.at_step(id, 2, 2.0).expect("at the step");
    let text = text_of(&s);
    let at = text.find("1 }").unwrap();
    // a Grip released at the first move's count is described against a moment that is no longer shown
    let f = s
        .commit(&[edit(at, 1, "7", hash_of(&text))], 1, 3.0)
        .expect("a frame that lists the drop");
    assert!(f.edit.is_none(), "nothing is written");
    assert_eq!(text_of(&s), text);
    let listed = s
        .diagnostics()
        .into_iter()
        .filter(|e| e.code == wb_core::TIMELINE_DROPPED)
        .count();
    assert_eq!(listed, 1);
    // at the move count the editor core heard, the same commit applies
    assert!(
        s.commit(&[edit(at, 1, "7", hash_of(&text))], 2, 4.0)
            .is_some_and(|f| f.edit.is_some())
    );
}

#[test]
fn a_commit_asks_for_a_new_settle_like_any_edit() {
    let mut s = opened();
    let f = s.commit(&[edit(29, 1, "2", hash_of(DOC))], 0, 5.0).expect("applied");
    assert!(f.requests.iter().any(|r| matches!(r, Request::Timer { .. })));
}

/// Probe (rev78c): a refused commit identical to a refusal already listed (same file, line, reason)
/// is not "fresh" to `Session::commit`, so the old per-file row stays beside the drop note.
#[test]
#[ignore = "red probe for a refused commit listed twice when an identical refusal is already listed"]
fn red_probe_refused_commit_listed_twice_beside_an_identical_listed_refusal() {
    let mut s = opened();
    assert!(s.edit(9999, 9999, &units("x"), 1.0).is_err());
    let f = s.commit(&[edit(9999, 1, "2", hash_of(DOC))], 0, 2.0).expect("frame");
    assert!(f.edit.is_none());
    let list = s.diagnostics();
    let h012: Vec<_> = list.iter().filter(|e| e.code == wb_core::EDIT_REFUSED).collect();
    assert_eq!(h012.len(), 1, "the commit's refusal is listed once: {h012:?}");
}

/// Probe (rev78c): a listed refusal does not survive opening another workbench, and a landed edit clears it.
#[test]
fn probe_refused_row_cleared_by_a_landed_edit_and_by_another_open() {
    let mut s = opened();
    assert!(s.edit(9999, 9999, &units("x"), 1.0).is_err());
    let n = |s: &Session| {
        s.diagnostics()
            .iter()
            .filter(|e| e.code == wb_core::EDIT_REFUSED)
            .count()
    };
    assert_eq!(n(&s), 1);
    assert!(s.edit(9999, 9999, &units("x"), 1.5).is_err());
    assert_eq!(n(&s), 1, "never stacked");
    s.edit(7, 7, &units("\n"), 2.0).unwrap();
    s.tick(10_000.0);
    assert_eq!(
        n(&s),
        0,
        "a landed edit clears it from Diagnostics once a frame is built"
    );
    assert!(s.edit(9999, 9999, &units("x"), 3.0).is_err());
    assert_eq!(n(&s), 1);
    s.load("b.bench", &units(DOC), 4.0);
    assert_eq!(n(&s), 0, "another workbench starts clean");
}
