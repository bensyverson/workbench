//! `Invoke` in a run worker (bench/HOST.md `[host.tool]`, `[host.invoke]`): a plain page refuses it; the card asks about a tool an edit adds or changes; and headless, a restart does not call a tool that writes
//! a second time. The fake page is `fetch_page`'s.

use crate::fetch_page::*;
use wb_core::chrome::run_pane::PaneAct;
use wb_core::session_run::{SessionRun, Taken};
use wb_host::{Capability, Place};
use wb_run::{Outcome, Refusal};

const APP: &str = "bench 1
use host { Limit, Tool, Invoke, Invoked }
use view { Node, View, el, text }

let filer: Tool = Tool(server: \"<server>\", name: \"file_item\", limit: Limit(perHour: 5))
let lister: Tool = Tool(server: \"<server>\", name: \"list_items\", effect: .reads)

record State { n: int = 0, said: String = \"\" }
pub builder App { x: int = 0 }
pub language App {
  fn clock(p: App) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, calls: inout [Invoke max 4], got: [Invoked max 4]) {
    st.n += 1
    if st.n == 1 {
      calls.push(Invoke(to: filer, tag: \"file\"))
      calls.push(Invoke(to: lister, tag: \"list\"))
    }
    for a in got {
      match a {
        .done(request, result) => st.said = st.said + \"|done {request.tag}\"
        .refused(request, why) => st.said = st.said + \"|refused {request.tag} {why}\"
        .failed(request, why) => st.said = st.said + \"|failed {request.tag} \" + why
      }
    }
  }
  fn text(st: State, p: App) -> String { return st.said }
}
pub let app = App()

pub ui App {
  /// Board
  fn board(st: State, p: App, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

fn artifact(denied: &[Capability]) -> SessionRun {
    SessionRun::new()
        .with_host(Place::Artifact, denied.to_vec())
        .with_performer()
        .with_model_performer()
        .with_tool_performer()
}

fn headless(denied: &[Capability]) -> SessionRun {
    SessionRun::new().with_host(Place::Headless, denied.to_vec())
}

fn open_in(make: fn(&[Capability]) -> SessionRun, text: &str) -> Page {
    let mut p = Page::new();
    p.make = make;
    p.run = make(&[]);
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.take(&j);
    p
}

fn card(p: &Page) -> bool {
    p.run.pane_node(PaneAct::RunAnyway).is_some()
}

fn titled(text: &str, title: &str) -> String {
    text.replace("/// Board", &format!("/// {title}"))
}

fn plain(denied: &[Capability]) -> SessionRun {
    SessionRun::new()
        .with_host(Place::Page, denied.to_vec())
        .with_tool_performer()
}

#[test]
fn a_plain_page_calls_no_tool_and_says_so_before_it_runs() {
    let mut p = open_in(plain, APP);
    assert!(card(&p), "{}", p.run.pane_markup());
    assert!(p.run.pane_markup().contains("host.tool is not offered here"));
    p.approve();
    p.frames(2.5);
    assert!(p.performed.is_empty() && p.listings.is_empty());
    assert_eq!(p.said(), "|refused file notOffered|refused list notOffered");
}

#[test]
fn an_edit_that_adds_a_tool_changes_what_it_does_or_loosens_its_limit_is_held_on_the_card() {
    for (from, to, named) in [
        (
            "name: \"list_items\"",
            "name: \"drop_items\"",
            "adds a destination this run may not call: host.tool <server>/drop_items that reads",
        ),
        (
            "effect: .reads",
            "effect: .writes",
            "adds a destination this run may not call: host.tool <server>/list_items that writes",
        ),
        (
            "perHour: 5",
            "perHour: 6",
            "loosens a limit this run holds (at most 5 an hour): host.tool <server>/file_item that writes",
        ),
    ] {
        let mut p = open_in(artifact, APP);
        assert!(!card(&p), "{}", p.run.pane_markup());
        p.frames(2.5);
        let edited = titled(&APP.replace(from, to), "Two");
        assert_eq!(p.edit(&edited, 10_000.0), Taken::Kept, "{to}");
        let named = named.replace('<', "&lt;").replace('>', "&gt;");
        assert!(p.run.pane_markup().contains(&named), "{}", p.run.pane_markup());
    }
    // what must still go: an edit that leaves every tool as it was, or tightens a limit
    for (from, to) in [("perHour: 5", "perHour: 4"), ("/// Board", "/// Panel")] {
        let mut p = open_in(artifact, APP);
        p.frames(2.5);
        assert_ne!(p.edit(&APP.replace(from, to), 10_000.0), Taken::Kept, "{to}");
    }
}

/// The calls a headless host has yet to answer, by their tags, answered `.done` with nothing.
fn answer_all(p: &mut Page) -> Vec<String> {
    let mut tags = Vec::new();
    for tag in p.run.take_fetches() {
        let asked = p.run.effect_of(tag).expect("a call").clone();
        tags.push(field(&asked, "tag"));
        let f = p.run.effect_answered(tag, Outcome::Refused(Refusal::Declined));
        p.carry(&f);
    }
    p.drain();
    p.frames(0.2);
    tags
}

#[test]
fn a_restart_calls_a_tool_that_reads_again_and_one_that_writes_not_by_itself() {
    let mut p = open_in(headless, APP);
    p.frames(1.5);
    assert_eq!(answer_all(&mut p), ["file", "list"]);
    assert_eq!(p.edit(&titled(APP, "Panel"), 10_000.0), Taken::Restarted);
    p.frames(2.5);
    assert_eq!(answer_all(&mut p), ["list"], "{}", p.said());
    assert!(p.said().contains("|failed file interrupted"), "{}", p.said());
}
