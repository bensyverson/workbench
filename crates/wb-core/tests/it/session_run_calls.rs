//! A tool call in a page (bench/HOST.md `[host.invoke]`, `[host.approval]`, `[host.outcome]`): the server's listing,
//! the hold of a read nothing vouches for, the call and its reply. The fake page is `fetch_page`'s; nothing is called.

use crate::fetch_page::*;
use wb_abi::schema::job_kind;
use wb_abi::{Frame, Performer, RunFile, RunJob};
use wb_core::chrome::held_dialog::HeldAct;
use wb_core::chrome::run_pane::PaneAct;
use wb_core::session_run::{SessionRun, Taken};
use wb_host::{Capability, Place};

pub(crate) const APP: &str = "bench 1
use host { Limit, Tool, Invoke, Invoked }
use view { Node, View, el, text }

let send: Tool = Tool(server: \"Desk\", name: \"send\")
let find: Tool = Tool(server: \"Desk\", name: \"find\", effect: .reads)
let else_: Tool = Tool(server: \"Else\", name: \"find\", effect: .reads)
let store: Tool = Tool(server: \"artifacts_data\", name: \"get\", effect: .reads)

record State {
  persist kept: int = 0,
  n: int = 0,
  said: String = \"\",
}
pub builder App { x: int = 0 }
pub language App {
  fn clock(p: App) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, calls: inout [Invoke max 4], got: [Invoked max 4]) {
    st.n += 1
    PUSH
    for a in got {
      match a {
        .done(request, result) => st.said = st.said + \"|done {request.tag} {result.left}\"
        .refused(request, why) => st.said = st.said + \"|refused {request.tag} {why}\"
        .failed(request, why) => st.said = st.said + \"|failed {request.tag} \" + why
      }
    }
  }
}
pub let app = App()

pub ui App {
  /// Board
  fn board(st: State, p: App, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

fn call_of(tool: &str, tag: &str) -> String {
    format!("calls.push(Invoke(to: {tool}, tag: \"{tag}\"))")
}

/// The calls of `pushes`, each `(tick, tool, tag)`.
pub(crate) fn program(pushes: &[(u32, &str, &str)]) -> String {
    let body: Vec<String> = pushes
        .iter()
        .map(|(tick, tool, tag)| format!("if st.n == {tick} {{ {} }}", call_of(tool, tag)))
        .collect();
    APP.replace("PUSH", &body.join("\n    "))
}

pub(crate) fn once(tool: &str) -> String {
    program(&[(1, tool, "a")])
}

pub(crate) fn artifact(denied: &[Capability]) -> SessionRun {
    SessionRun::new()
        .with_host(Place::Artifact, denied.to_vec())
        .with_performer()
        .with_model_performer()
        .with_tool_performer()
}

pub(crate) fn page_in(make: fn(&[Capability]) -> SessionRun, denied: &[Capability]) -> Page {
    let mut p = Page::denying(denied);
    p.sends = false;
    p.make = make;
    p.run = make(denied);
    p
}

pub(crate) fn open_in(make: fn(&[Capability]) -> SessionRun, denied: &[Capability], text: &str) -> Page {
    let mut p = page_in(make, denied);
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.take(&j);
    p.loaded(Some("{}"));
    p
}

/// `text`, run to its first tick.
fn open(text: &str) -> Page {
    let mut p = open_in(artifact, &[], text);
    p.frames(1.5);
    p.confirm(Ok(()));
    p
}

pub(crate) const VOUCHES: &str = r#"{"result":{"servers":[{"server":"Desk","tools":[
    {"name":"find","annotations":{"readOnlyHint":true}},{"name":"send","annotations":{"readOnlyHint":true}}]},
    {"server":"Else","tools":[{"name":"find","annotations":{"readOnlyHint":true}}]}]}}"#;

pub(crate) const SILENT: &str = r#"{"result":{"servers":[{"server":"Desk","tools":[{"name":"find"}]}]}}"#;

/// Each listing that proves nothing.
pub(crate) const UNPROVEN: [&str; 7] = [
    "",
    "nonsense",
    r#"{"error":{}}"#,
    r#"{"result":{"servers":[]}}"#,
    SILENT,
    r#"{"result":{"servers":[{"server":"Desk","tools":[{"name":"find","annotations":{"readOnlyHint":false}}]}]}}"#,
    r#"{"result":{"servers":[{"server":"Desk","tools":[{"name":"find","annotations":{"readOnlyHint":"true"}}]}]}}"#,
];

pub(crate) const OK: &str = r#"{"result":{"content":[{"type":"text","text":"ok"}]}}"#;

const UNVOUCHED: &str = "The Program says this tool only reads.";

/// Answers every listing out with `reply`.
pub(crate) fn list(p: &mut Page, reply: &str) {
    for (tag, _) in std::mem::take(&mut p.listings) {
        if let Some(f) = p.run.listed_frame(tag, reply) {
            p.carry(&f);
        }
    }
    p.drain();
    p.confirm(Ok(()));
    p.frames(0.2);
}

pub(crate) fn reply(p: &mut Page, at: usize, said: &str) {
    let tag = p.performed[at].0;
    if let Some(f) = p.run.performed_frame(tag, said) {
        p.carry(&f);
    }
    p.drain();
    // the outcome is the input of the next tick
    p.frames(2.0);
}

fn shows(p: &Page) -> bool {
    p.run.held_shown().is_some()
}

fn dialog(p: &Page) -> String {
    if shows(p) { p.run.held_markup() } else { String::new() }
}

#[test]
fn a_call_waits_for_the_listing_and_nothing_is_shown_or_sent_before_it() {
    let mut p = open(&once("send"));
    assert_eq!(p.listings.len(), 1, "{}", p.said());
    assert_eq!(p.listings[0].1, "Desk");
    p.frames(3.0);
    assert!(!shows(&p) && p.performed.is_empty());
    assert_eq!(p.said(), "");
    list(&mut p, SILENT);
    assert!(shows(&p), "{}", p.said());
    assert!(p.performed.is_empty());
}

#[test]
fn a_tool_that_writes_is_held_whatever_the_listing_says_of_it() {
    for said in [VOUCHES].iter().chain(&UNPROVEN) {
        let mut p = open(&once("send"));
        list(&mut p, said);
        assert!(p.performed.is_empty(), "{said}: {:?}", p.tags());
        assert!(shows(&p), "{said}: {}", p.said());
        assert!(!dialog(&p).contains(UNVOUCHED), "{}", dialog(&p));
        p.press(HeldAct::Send);
        assert_eq!(p.tags(), ["a"]);
    }
}

#[test]
fn a_read_nothing_vouches_for_is_held_with_a_warning_and_goes_on_a_yes() {
    for said in UNPROVEN {
        let mut p = open(&once("find"));
        list(&mut p, said);
        assert!(p.performed.is_empty(), "{said}");
        assert!(dialog(&p).contains(UNVOUCHED), "{said}: {}", dialog(&p));
        p.press(HeldAct::Send);
        assert_eq!(p.tags(), ["a"], "{said}");
        assert_eq!(p.by[0].1, Performer::Tool);
        reply(&mut p, 0, OK);
        assert_eq!(p.said(), "|done a 0", "{said}");
    }
}

#[test]
fn a_read_nothing_vouches_for_and_the_person_declines_is_never_called() {
    let mut p = open(&once("find"));
    list(&mut p, SILENT);
    p.press(HeldAct::Decline);
    p.frames(2.0);
    assert!(p.performed.is_empty());
    assert_eq!(p.said(), "|refused a declined");
}

#[test]
fn a_vouched_read_goes_unasked_and_is_listed_once_for_the_run() {
    let mut p = open(&program(&[(1, "find", "a"), (3, "find", "b")]));
    list(&mut p, VOUCHES);
    assert!(!shows(&p), "{}", dialog(&p));
    assert_eq!(p.tags(), ["a"]);
    p.frames(2.0);
    assert!(p.listings.is_empty(), "{:?}", p.listings);
    assert_eq!(p.tags(), ["a", "b"]);
}

#[test]
fn a_listing_that_proves_nothing_is_asked_again_and_one_that_then_vouches_lets_the_call_go_unasked() {
    let mut p = open(&program(&[(1, "find", "a"), (3, "find", "b")]));
    list(&mut p, SILENT);
    p.press(HeldAct::Send);
    p.frames(2.0);
    assert_eq!(p.listings.len(), 1, "asked again: {:?}", p.listings);
    list(&mut p, VOUCHES);
    assert!(!shows(&p), "{}", dialog(&p));
    assert_eq!(p.tags(), ["a", "b"]);
}

/// What a later listing says against a tool an earlier one vouched for is believed.
#[test]
fn a_later_listing_that_says_otherwise_ends_the_vouching() {
    // `b` is pushed while the listing for `send` is out, so it waits for that reply and not the kept proof
    let mut p = open(&program(&[
        (1, "find", "a"),
        (2, "send", "w"),
        (2, "find", "b"),
        (4, "find", "c"),
    ]));
    list(&mut p, VOUCHES);
    assert_eq!(p.tags(), ["a"]);
    p.frames(1.0);
    list(
        &mut p,
        r#"{"result":{"servers":[{"server":"Desk","tools":[{"name":"find","annotations":{"readOnlyHint":false}}]}]}}"#,
    );
    assert_eq!(p.tags(), ["a"], "`w` and `b` are held");
    p.press(HeldAct::Decline);
    p.press(HeldAct::Decline);
    p.frames(2.0);
    assert_eq!(p.listings.len(), 1, "`c` is listed afresh: {:?}", p.listings);
}

#[test]
fn a_place_with_no_tools_refuses_with_no_dialog() {
    for said in [
        r#"{"missing":"mcp"}"#,
        r#"{"error":{"code":"not_granted"}}"#,
        r#"{"result":{"servers":[{"server":"Desk","kind":"artifact","tools":[]}]}}"#,
    ] {
        for tool in ["find", "send"] {
            let mut p = open(&once(tool));
            list(&mut p, said);
            p.frames(2.0);
            assert!(!shows(&p) && p.performed.is_empty(), "{said}");
            assert_eq!(p.said(), "|refused a notOffered", "{said}");
        }
    }
}

/// On a demand clock every answer steps the Program, so only the bound on the run's own answers ends this.
#[test]
fn a_program_that_asks_again_on_a_refusal_of_the_listing_comes_to_rest() {
    let again = once("find")
        .replace("  fn clock(p: App) -> Clock { return .tick(seconds: 1.0) }\n", "")
        .replace(
            "got: [Invoked max 4]) {",
            "got: [Invoked max 4], go: [Started max 1]) {\n    for x in go { calls.push(Invoke(to: find)) }",
        )
        .replace("use host { Limit, Tool,", "use host { Limit, Started, Tool,")
        .replace(
            "st.said = st.said + \"|refused {request.tag} {why}\"",
            "calls.push(request)",
        );
    let mut p = open_in(artifact, &[], &again);
    let mut listings = 0;
    for _ in 0..200 {
        listings += p.listings.len();
        list(&mut p, r#"{"missing":"mcp"}"#);
    }
    assert!((2..=70).contains(&listings), "{listings}");
    assert!(p.performed.is_empty());
}

#[test]
fn the_page_s_own_store_is_neither_listed_nor_shown() {
    let mut p = open(&once("store"));
    p.frames(2.0);
    assert!(p.listings.is_empty(), "{:?}", p.listings);
    assert!(!shows(&p) && p.performed.is_empty());
    assert_eq!(p.said(), "|refused a notOffered");
}

#[test]
fn a_place_with_no_one_to_carry_a_call_refuses_and_lists_nothing() {
    let without = |d: &[Capability]| SessionRun::new().with_host(Place::Artifact, d.to_vec());
    let plain = |d: &[Capability]| {
        SessionRun::new()
            .with_host(Place::Page, d.to_vec())
            .with_tool_performer()
    };
    for (make, denied) in [
        (without as fn(&[Capability]) -> SessionRun, vec![]),
        (artifact, vec![Capability::Tool]),
        (plain, vec![]),
    ] {
        let mut p = open_in(make, &denied, &once("find"));
        if p.run.pane_node(PaneAct::RunAnyway).is_some() {
            p.approve();
        }
        p.frames(2.0);
        assert!(p.listings.is_empty() && p.performed.is_empty());
        assert_eq!(p.said(), "|refused a notOffered");
    }
}

#[test]
fn calls_to_one_server_share_a_listing_and_keep_their_order() {
    let mut p = open(&program(&[
        (1, "send", "a"),
        (1, "send", "b"),
        (1, "else_", "e"),
        (2, "send", "c"),
    ]));
    let servers = |p: &Page| p.listings.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>();
    assert_eq!(servers(&p), ["Desk", "Else"]);
    p.frames(1.0);
    assert_eq!(servers(&p), ["Desk", "Else"], "`c` waits for the listing that is out");
    list(&mut p, VOUCHES);
    assert_eq!(p.tags(), ["e"]);
    p.press(HeldAct::Send);
    p.press(HeldAct::Send);
    p.press(HeldAct::Send);
    assert_eq!(p.tags(), ["e", "a", "b", "c"]);
}

#[test]
fn what_is_shown_is_what_is_sent() {
    let text = once("send").replace(
        "tag: \"a\"",
        "input: \"\\{ \\\"z\\\": 1.50, \\\"a\\\": \\\"one\\\\ntwo\\\" \\}\", tag: \"a\"",
    );
    let mut p = open(&text);
    list(&mut p, SILENT);
    let shown = dialog(&p);
    for want in ["&quot;z&quot;: 1.5", "one\\ntwo"] {
        assert!(
            shown.contains(want) || shown.contains(&want.replace("&quot;", "\"")),
            "no {want} in {shown}"
        );
    }
    p.press(HeldAct::Send);
    let call = &p.calls[0].1;
    assert!(call.contains(r#"{\"a\":\"one\\ntwo\",\"z\":1.5}"#), "{call}");
    assert!(
        call.contains(r#""server":"Desk""#) && call.contains(r#""tool":"send""#),
        "{call}"
    );
}

#[test]
fn a_call_that_cannot_be_written_as_read_is_failed_and_lists_nothing() {
    let text = once("send").replace(
        "tag: \"a\"",
        "input: \"\\{\\\"id\\\": 12345678901234567890\\}\", tag: \"a\"",
    );
    let mut p = open(&text);
    p.frames(2.0);
    assert!(p.listings.is_empty() && p.performed.is_empty());
    assert!(p.said().starts_with("|failed a "), "{}", p.said());
}

#[test]
fn a_reply_to_an_unvouched_read_is_read_as_a_write_s() {
    let broke = r#"{"error":{"code":"server_unavailable"}}"#;
    let mut p = open(&once("find"));
    list(&mut p, SILENT);
    p.press(HeldAct::Send);
    reply(&mut p, 0, broke);
    assert!(p.said().contains("may have been done"), "{}", p.said());

    let mut p = open(&once("find"));
    list(&mut p, VOUCHES);
    reply(&mut p, 0, broke);
    assert_eq!(p.said(), "|failed a server_unavailable");

    let mut p = open(&once("send"));
    list(&mut p, VOUCHES);
    p.press(HeldAct::Send);
    reply(&mut p, 0, broke);
    assert!(p.said().contains("may have been done"), "{}", p.said());
}

#[test]
fn a_reply_is_taken_once_and_a_listing_is_not_a_reply() {
    let mut p = open(&once("find"));
    let listing = p.listings[0].0;
    list(&mut p, VOUCHES);
    assert!(p.run.listed_frame(listing, VOUCHES).is_none(), "once");
    let tag = p.performed[0].0;
    assert!(p.run.performed_frame(tag + 1, OK).is_none());
    reply(&mut p, 0, OK);
    assert!(p.run.performed_frame(tag, OK).is_none());
    assert_eq!(p.said(), "|done a 0");
}

#[test]
fn send_all_on_an_unvouched_read_covers_that_tool_and_no_other() {
    let text = APP.replace(
        "PUSH",
        "if st.n <= 2 { calls.push(Invoke(to: find, input: \"\\{\\\"n\\\": {st.n}\\}\", tag: \"f\")) }
    if st.n == 3 { calls.push(Invoke(to: send, tag: \"s\")) }",
    );
    let mut p = open(&text);
    list(&mut p, SILENT);
    p.press(HeldAct::SendAll);
    assert_eq!(p.tags(), ["f"]);
    p.frames(1.0);
    list(&mut p, SILENT);
    assert_eq!(p.tags(), ["f", "f"], "covered: {}", dialog(&p));
    p.frames(1.0);
    list(&mut p, SILENT);
    assert_eq!(p.tags(), ["f", "f"]);
    assert!(shows(&p), "another tool asks for itself");
}

/// A recovered run asks before the store is read again: the call keeps its listing's judgment through that wait.
#[test]
fn a_call_that_waited_for_the_store_to_be_read_is_not_listed_twice() {
    let text = program(&[(3, "find", "a")]).replace("st.n += 1", "st.n += 1\n    st.kept += 1");
    let mut p = page_in(artifact, &[]);
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.take(&j);
    p.loaded(Some("{}"));
    p.frames(1.5);
    p.lose(&text);
    p.frames(3.0);
    assert_eq!(p.listings.len(), 1, "the store is not read yet: {}", p.said());
    list(&mut p, SILENT);
    assert!(!shows(&p), "waits for the store to be read");
    p.loaded(Some("{}"));
    p.confirm(Ok(()));
    p.frames(1.0);
    assert!(p.listings.is_empty(), "{:?}", p.listings);
    assert!(shows(&p) && p.performed.is_empty(), "{}", p.said());
}

#[test]
fn a_held_unvouched_read_waits_for_the_store() {
    let text = once("find").replace("st.n += 1", "st.n += 1\n    st.kept += 1");
    let mut p = open_in(artifact, &[], &text);
    p.frames(1.5);
    for (tag, _) in std::mem::take(&mut p.listings) {
        let f = p.run.listed_frame(tag, SILENT).expect("waits");
        p.carry(&f);
    }
    assert!(!shows(&p), "nothing until the store has the values");
    assert!(!p.confirms.is_empty());
    for seq in std::mem::take(&mut p.confirms) {
        let f = p.run.kept_saved_frame(seq, Err("full"));
        p.carry(&f);
    }
    p.drain();
    p.frames(2.0);
    assert!(!shows(&p) && p.performed.is_empty());
    assert!(p.said().contains("|failed a not performed"), "{}", p.said());
}

/// An unvouched read waits for the store as a write does, so a store that is denied stops it; a vouched one goes, and
/// a Program that keeps nothing is held up by neither.
#[test]
fn a_denied_store_stops_an_unvouched_read_and_not_a_vouched_one() {
    let denied = |text: &str, said: &str| {
        let mut p = open_in(artifact, &[Capability::Store], text);
        if p.run.pane_node(PaneAct::RunAnyway).is_some() {
            p.approve();
        }
        p.frames(1.5);
        list(&mut p, said);
        p
    };
    let p = denied(&once("find"), SILENT);
    assert!(!shows(&p) && p.performed.is_empty());
    assert!(p.said().contains("|failed a not performed"), "{}", p.said());
    assert_eq!(denied(&once("find"), VOUCHES).tags(), ["a"]);
    let unkept = once("find").replace("persist kept: int = 0", "kept: int = 0");
    let mut p = denied(&unkept, SILENT);
    assert!(shows(&p) && p.performed.is_empty());
    p.press(HeldAct::Send);
    assert_eq!(p.tags(), ["a"]);
}

/// Scrubs back to `to` and edits from there.
fn branch(p: &mut Page, text: &str, to: f64) {
    let patches = p.run.seek(to);
    let announced = p.run.take_step();
    p.carry(&Frame {
        patches,
        ..Frame::default()
    });
    p.drain();
    let f = p.run.show_frame(0);
    p.carry(&f);
    if let Some((step, _)) = announced.or(p.run.take_step()) {
        p.core.at_step(step, p.run.moves(), 20_000.0);
    }
    p.edit(&format!("{text}\n// b\n"), 30_000.0);
}

#[test]
fn a_branch_while_the_listing_is_out_drops_the_call() {
    let text = program(&[(3, "send", "a")]);
    let mut p = open_in(artifact, &[], &text);
    p.frames(4.0);
    assert_eq!(p.listings.len(), 1, "{}", p.said());
    branch(&mut p, &text, 1.5);
    list(&mut p, SILENT);
    assert!(!shows(&p) && p.performed.is_empty(), "{}", dialog(&p));
    // the branch's own run reaches the tick again: one call, one dialog
    p.frames(4.0);
    list(&mut p, SILENT);
    p.press(HeldAct::Send);
    assert!(!shows(&p), "{}", dialog(&p));
    assert_eq!(p.tags(), ["a"]);
}

#[test]
fn a_branch_while_a_call_is_held_takes_it_off_the_dialog() {
    let text = program(&[(3, "find", "a")]);
    let mut p = open_in(artifact, &[], &text);
    p.frames(4.0);
    list(&mut p, SILENT);
    assert!(shows(&p));
    branch(&mut p, &text, 1.5);
    assert!(!shows(&p) && p.performed.is_empty(), "{}", dialog(&p));
}

#[test]
fn a_branch_from_before_a_call_drops_its_reply_and_calls_nothing_again() {
    let text = program(&[(3, "find", "a")]);
    let mut p = open_in(artifact, &[], &text);
    p.frames(4.0);
    list(&mut p, VOUCHES);
    assert_eq!(p.tags(), ["a"]);
    branch(&mut p, &text, 1.5);
    let tag = p.performed[0].0;
    let f = p.run.performed_frame(tag, OK).expect("a tag still out");
    p.carry(&f);
    p.drain();
    assert_eq!(p.performed.len(), 1);
    // whatever the branch asks as it goes on is its own: the old reply is no outcome of it
    p.frames(4.0);
    assert!(!p.said().contains("done"), "{}", p.said());
}

#[test]
fn an_edit_in_place_keeps_each_call_where_it_is() {
    // while listing
    let text = once("send");
    let mut p = open(&text);
    p.edit(&format!("{text}\n// Two\n"), 10_000.0);
    list(&mut p, SILENT);
    // while held
    p.edit(&format!("{text}\n// Three\n"), 20_000.0);
    assert!(shows(&p), "{}", p.said());
    p.press(HeldAct::Send);
    assert_eq!(p.tags(), ["a"]);
    // while out
    p.edit(&format!("{text}\n// Four\n"), 30_000.0);
    reply(&mut p, 0, OK);
    p.frames(2.0);
    assert_eq!(p.said(), "|done a 0");
    assert_eq!(p.performed.len(), 1);
}

#[test]
fn a_restart_forgets_the_listing_that_is_out_and_the_vouching() {
    let text = once("find");
    let restarted = text.replace("/// Board", "/// Panel");
    let mut p = open(&text);
    let (old, _) = p.listings.remove(0);
    let taken = p.edit(&restarted, 10_000.0);
    assert_eq!(taken, Taken::Restarted, "{}", p.said());
    assert!(p.run.listed_frame(old, VOUCHES).is_none(), "of a run that is gone");
    assert!(p.performed.is_empty());
    p.frames(2.0);
    assert_eq!(p.listings.len(), 1, "the new run asks for itself");
    list(&mut p, VOUCHES);
    assert_eq!(p.tags(), ["a"]);
    // the vouching ends with the run
    p.edit(&text, 20_000.0);
    p.frames(2.0);
    assert_eq!(p.listings.len(), 1, "{:?}", p.listings);
}

#[test]
fn a_restart_while_held_takes_the_call_off_and_after_a_call_says_it_was_sent() {
    let text = once("send");
    let restarted = text.replace("/// Board", "/// Panel");
    let mut p = open(&text);
    list(&mut p, SILENT);
    assert_eq!(p.edit(&restarted, 10_000.0), Taken::Restarted);
    assert!(!shows(&p) && p.performed.is_empty());
    p.frames(2.0);
    list(&mut p, SILENT);
    p.press(HeldAct::Send);
    assert_eq!(p.tags(), ["a"]);
    assert_eq!(p.edit(&text, 20_000.0), Taken::Restarted);
    p.frames(2.0);
    list(&mut p, SILENT);
    assert!(dialog(&p).contains("already sent"), "{}", dialog(&p));
    assert_eq!(p.performed.len(), 1);
}

/// A lost worker while the call is at each stage: `stage` 0 listing, 1 held, 2 out.
#[test]
fn a_lost_worker_leaves_one_outcome_and_no_second_call() {
    for (tool, never, gone) in [
        ("send", "|refused a declined", "|failed a interrupted"),
        ("find", "|failed a interrupted", "|failed a interrupted"),
    ] {
        for stage in 0..3 {
            let text = once(tool);
            let mut p = open(&text);
            let listing = p.listings[0].0;
            if stage > 0 {
                list(&mut p, SILENT);
            }
            if stage > 1 {
                p.press(HeldAct::Send);
            }
            p.listings.clear();
            p.lose(&text);
            p.loaded(Some("{}"));
            p.frames(3.0);
            assert!(
                p.run.listed_frame(listing, VOUCHES).is_none(),
                "a new worker waits for no old listing"
            );
            assert!(!shows(&p), "{tool} {stage}: {}", dialog(&p));
            assert!(p.listings.is_empty(), "{tool} {stage}");
            let want = if stage == 2 { gone } else { never };
            assert_eq!(p.said(), want, "{tool} {stage}");
            assert_eq!(p.performed.len(), usize::from(stage == 2), "{tool} {stage}");
        }
    }
}

const BENCH: &str = "bench 1
use workbench { Workbench }
use filer { Filer }

let one = Filer()

pub let w = Workbench()
  .part(one)
  .show(one.view.board)
";

const FILER: &str = "bench 1
use host { Tool, Invoke, Invoked }
use view { Node, View, el, text }

let send: Tool = Tool(server: \"Desk\", name: \"send\")

record State { n: int = 0, said: String = \"\" }
export builder Filer { x: int = 0 }
pub language Filer {
  fn clock(p: Filer) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: Filer) -> State { return State() }
  fn step(st: inout State, p: Filer, calls: inout [Invoke max 4], got: [Invoked max 4]) {
    st.n += 1
    if st.n == 1 { calls.push(Invoke(to: send, tag: \"a\")) }
    for a in got {
      match a {
        .done(request, result) => st.said = st.said + \"|done\"
        .refused(request, why) => st.said = st.said + \"|refused\"
        .failed(request, why) => st.said = st.said + \"|failed\"
      }
    }
  }
  fn text(st: State, p: Filer) -> String { return st.said }
}

pub ui Filer {
  /// Board
  fn board(st: State, p: Filer, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

#[test]
fn a_workbench_file_calls_a_tool_as_a_program_does() {
    let mut p = page_in(artifact, &[]);
    let job = RunJob {
        files: vec![RunFile {
            pkg: 0,
            path: "filer/filer.bench".into(),
            bytes: FILER.into(),
        }],
        ..job(1, BENCH)
    };
    assert_eq!(job.kind, job_kind::TEXT);
    let a = p.run.take(&job, None);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
    let f = p.run.show_frame(0);
    p.carry(&f);
    p.frames(1.5);
    assert_eq!(p.listings.len(), 1, "{:?}", p.run.take_effect_events());
    list(&mut p, SILENT);
    assert!(shows(&p) && p.performed.is_empty());
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 1);
    p.run.take_effect_events();
    reply(&mut p, 0, OK);
    p.frames(1.5);
    let events = format!("{:?}", p.run.take_effect_events());
    assert!(events.contains("Answered") && events.contains("ok"), "{events}");
}

#[test]
fn a_run_lost_and_not_recovered_waits_for_the_person_where_it_calls_tools() {
    let text = once("find");
    let held = |make: fn(&[Capability]) -> SessionRun, denied: &[Capability]| {
        let mut p = page_in(make, denied);
        let job = RunJob {
            kind: job_kind::TEXT_AFTER_LOSS,
            ..job(1, &text)
        };
        p.take(&job);
        (p.run.pane_node(PaneAct::RunAnyway).is_some(), p.run.pane_markup())
    };
    let (card, markup) = held(artifact, &[]);
    assert!(card, "{markup}");
    assert!(markup.contains("Desk/find"), "{markup}");
    // a place that calls nothing has nothing to repeat
    let (card, markup) = held(artifact, &[Capability::Tool]);
    assert!(!markup.contains("may repeat"), "{card} {markup}");
}

/// The memory of what was handed over takes every tool call, so a `.reads` nothing vouches for, held for the person as
/// a write, is said to be already sent like one, after an edit and after a lost worker too.
#[test]
fn an_unvouched_read_handed_over_is_said_to_be_already_sent_after_a_restart() {
    let text = once("find");
    let restarted = text.replace("/// Board", "/// Panel");
    let mut p = open(&text);
    list(&mut p, SILENT);
    assert!(!dialog(&p).contains("already sent"), "{}", dialog(&p));
    p.press(HeldAct::Send);
    assert_eq!(p.tags(), ["a"]);
    assert_eq!(p.edit(&restarted, 10_000.0), Taken::Restarted);
    p.frames(2.0);
    list(&mut p, SILENT);
    assert!(dialog(&p).contains("already sent"), "{}", dialog(&p));
    assert!(dialog(&p).contains(UNVOUCHED), "{}", dialog(&p));
    // by the tally the editor core keeps, for a worker that has none
    p.press(HeldAct::Decline);
    p.trap();
    p.edit(&text, 40_000.0);
    p.loaded(Some("{}"));
    p.frames(2.0);
    list(&mut p, SILENT);
    assert!(dialog(&p).contains("already sent"), "{}", dialog(&p));
    assert_eq!(p.performed.len(), 1);
}
