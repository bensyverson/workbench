//! A person's answer and a held call, over what happens after (bench/HOST.md `[host.approval]`): *Send none* and a later
//! proof, and an edit that starts the state over. The fake page is `fetch_page`'s; nothing is called.

use crate::fetch_page::*;
use crate::session_run_calls::{SILENT, VOUCHES, artifact, list, open_in, program};
use wb_core::chrome::held_dialog::HeldAct;
use wb_core::session_run::Taken;

fn shows(p: &Page) -> bool {
    p.run.held_shown().is_some()
}

/// A call of `tool` at ticks 1, 3 and 5, run to the first and its listing.
fn asked(tool: &str) -> (Page, String) {
    let text = program(&[(1, tool, "a"), (3, tool, "b"), (5, tool, "c")]);
    let mut p = open_in(artifact, &[], &text);
    p.frames(1.5);
    p.confirm(Ok(()));
    (p, text)
}

#[test]
fn send_none_outlasts_a_later_vouching() {
    let text = program(&[(1, "find", "a"), (3, "send", "w"), (5, "find", "b")]);
    let mut p = open_in(artifact, &[], &text);
    p.frames(1.5);
    p.confirm(Ok(()));
    list(&mut p, SILENT);
    p.press(HeldAct::SendNone);
    p.frames(2.0);
    list(&mut p, SILENT);
    // the person allows the connector for the write, after which it lists its hints
    p.press(HeldAct::Send);
    p.frames(2.0);
    list(&mut p, VOUCHES);
    p.frames(3.0);
    list(&mut p, VOUCHES);
    assert_eq!(p.tags(), ["w"], "`b` was called after *Send none*");
    assert!(!shows(&p), "{}", p.run.held_markup());
    p.frames(2.0);
    assert!(p.said().contains("|refused b declined"), "{}", p.said());
}

#[test]
fn send_none_for_one_tool_leaves_another_s_vouched_read_unasked() {
    let text = program(&[(1, "find", "a"), (3, "else_", "e")]);
    let mut p = open_in(artifact, &[], &text);
    p.frames(1.5);
    p.confirm(Ok(()));
    list(&mut p, SILENT);
    p.press(HeldAct::SendNone);
    p.frames(2.0);
    list(&mut p, VOUCHES);
    assert_eq!(p.tags(), ["e"]);
}

/// *Send all* covers what is held: a vouched read goes unasked with it as without, one an earlier state made too.
#[test]
fn send_all_changes_nothing_for_a_vouched_read() {
    let text = program(&[(1, "find", "a"), (3, "find", "b")]);
    let mut p = open_in(artifact, &[], &text);
    p.frames(1.5);
    for _ in 0..2 {
        list(&mut p, SILENT);
        p.press(HeldAct::Send);
        p.frames(2.0);
    }
    // the next state asks something new first, then `b` again
    let next = program(&[(1, "find", "n"), (3, "find", "b")]);
    p.edit(&started_over(&next), 20_000.0);
    p.frames(1.5);
    list(&mut p, SILENT);
    p.press(HeldAct::SendAll);
    p.frames(2.0);
    list(&mut p, VOUCHES);
    assert_eq!(p.tags(), ["a", "b", "n", "b"]);
    assert!(!shows(&p), "{}", p.run.held_markup());
}

/// A destination is an endpoint whatever the method, and only a tool's *Send none* reaches a read.
#[test]
fn send_none_to_an_endpoint_s_writes_leaves_its_reads() {
    let both = app("st.n = st.n + 1
    if st.n == 1 { asks.push(Fetch(to: api, method: .post, path: \"/pay\", tag: \"pay\")) }
    if st.n == 2 { asks.push(api.get(\"/rate\", \"rate\")) }");
    let mut p = Page::asking();
    p.open(&both);
    p.frames(1.5);
    p.confirm(Ok(()));
    p.press(HeldAct::SendNone);
    p.frames(2.0);
    assert_eq!(p.tags(), ["rate"]);
}

/// `text` with a state that does not take over the one before.
fn started_over(text: &str) -> String {
    text.replace("  persist kept: int = 0,", "  persist kept: int = 0,\n  m: int = 0,")
}

#[test]
fn an_edit_that_starts_the_state_over_takes_its_held_call_off_the_dialog() {
    let (mut p, text) = asked("send");
    list(&mut p, SILENT);
    assert!(shows(&p));
    assert_eq!(p.edit(&started_over(&text), 20_000.0), Taken::InPlace);
    p.frames(0.2);
    assert!(!shows(&p), "{}", p.run.held_markup());
    assert!(p.performed.is_empty());
}

#[test]
fn a_press_right_after_such_an_edit_sends_nothing() {
    let (mut p, text) = asked("send");
    list(&mut p, SILENT);
    p.painted(1000.0);
    let node = p.run.held_node(HeldAct::Send).expect("the button");
    // the page draws the new dialog only after the editor core has had the report: a press can come between
    let job = settled(&mut p.core, Some(&started_over(&text)), 20_000.0);
    assert_eq!(p.run.take(&job, None).taken, Taken::InPlace);
    p.dialog_event(node, wb_abi::schema::event::ACTIVATE, "2000".into());
    assert!(p.performed.is_empty(), "{:?}", p.tags());
}

/// A read the listing vouches for is handed over without the dialog, so it is dropped before.
#[test]
fn a_vouched_read_of_the_old_state_that_waited_for_its_listing_is_not_called() {
    let (mut p, text) = asked("find");
    p.edit(&started_over(&text), 20_000.0);
    p.frames(0.2);
    list(&mut p, VOUCHES);
    assert_eq!(p.tags(), ["a"], "the new state's alone");
}

#[test]
fn an_edit_that_starts_the_state_over_drops_the_call_that_waits_for_a_listing() {
    let (mut p, text) = asked("send");
    assert_eq!(p.listings.len(), 1);
    p.edit(&started_over(&text), 20_000.0);
    list(&mut p, SILENT);
    assert!(!shows(&p), "{}", p.run.held_markup());
    assert!(p.performed.is_empty());
}

#[test]
fn an_edit_that_starts_the_state_over_drops_the_call_that_waits_for_the_store() {
    let kept = program(&[(1, "send", "a")]).replace("st.n += 1", "st.n += 1\n    st.kept += 1");
    let kept = kept.replace(r#"name: "send")"#, r#"name: "send", limit: .(perHour: 1))"#);
    let mut p = open_in(artifact, &[], &kept);
    p.frames(1.5);
    let (tag, _) = p.listings.remove(0);
    let f = p.run.listed_frame(tag, SILENT).expect("a listing waited for");
    p.carry(&f);
    assert!(!shows(&p) && !p.confirms.is_empty(), "it waits for the store");
    p.edit(&started_over(&kept), 20_000.0);
    p.frames(0.2);
    list(&mut p, SILENT);
    // the old state's took no place under the limit of one, so the new state's is the one shown
    assert!(shows(&p), "{}", p.said());
    assert!(
        !p.run.held_markup().contains("this is the oldest"),
        "{}",
        p.run.held_markup()
    );
}

#[test]
fn an_edit_that_keeps_the_state_keeps_its_held_call() {
    let (mut p, text) = asked("send");
    list(&mut p, SILENT);
    assert_eq!(p.edit(&format!("{text}// b\n"), 20_000.0), Taken::InPlace);
    p.frames(0.2);
    p.press(HeldAct::Send);
    assert_eq!(p.tags(), ["a"]);
}
