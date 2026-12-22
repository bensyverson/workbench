//! Review probes for `RlpcJ2` (asking a model in a page).

use crate::fetch_page::*;
use wb_core::session_run::{SessionRun, Taken};
use wb_host::{Capability, Place};

fn artifact(denied: &[Capability]) -> SessionRun {
    SessionRun::new()
        .with_host(Place::Artifact, denied.to_vec())
        .with_model_performer()
}

fn page() -> Page {
    let mut p = Page::new();
    p.make = artifact;
    p.run = artifact(&[]);
    p
}

fn open(text: &str) -> Page {
    let mut p = page();
    let units: Vec<u16> = text.encode_utf16().collect();
    p.core.load("app.bench", &units, 0.0);
    let j = settled(&mut p.core, None, 1000.0);
    p.take(&j);
    p
}

const APP: &str = "bench 1
use host { Model, Tier, Ask, Answered, Message }
use view { Node, View, el, text }

let ai: Model = Model(tier: .fast)

record State { n: int = 0, said: String = \"\" }
pub builder App { x: int = 0 }
pub language App {
  fn clock(p: App) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, asks: inout [Ask max 4], got: [Answered max 4]) {
    st.n += 1
    if st.n == 1 { asks.push(Ask(to: ai, messages: [.(from: .user, text: \"hi\")], tag: \"one\")) }
    for a in got {
      match a {
        .done(request, answer) => st.said = st.said + \"|done {answer.sources.count} \" + answer.text
        .refused(request, why) => st.said = st.said + \"|refused {why}\"
        .failed(request, why) => st.said = st.said + \"|failed \" + why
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

/// An edit that derives the state anew (a field added) keeps the run, so a Program that asks from a state guard asks
/// again in the same run: the answer kept for it must do, not fresh usage (`[host.ask]`).
#[test]
fn an_edit_that_derives_the_state_anew_takes_the_stored_answer() {
    let mut p = open(APP);
    p.frames(1.5);
    let tag = p.performed[0].0;
    let f = p
        .run
        .performed_frame(tag, r#"{"result":{"text":"ok"}}"#)
        .expect("waits");
    p.carry(&f);
    p.drain();
    let edited = APP.replace("n: int = 0, said", "n: int = 0, extra: int = 0, said");
    assert_eq!(p.edit(&edited, 10_000.0), Taken::InPlace);
    p.frames(3.0);
    assert_eq!(p.performed.len(), 2, "the guard is open again");
    assert!(!p.calls[1].1.contains("refresh"), "{}", p.calls[1].1);
}
