//! s-rev-e review probes of a Program's asks in a page (leaf RlpcJ2). The fake page is `fetch_page`'s.

use crate::fetch_page::*;
use wb_abi::RunJob;
use wb_core::session_run::{SessionRun, Taken};
use wb_host::{Capability, Place};

const APP: &str = "bench 1
use host { Model, Tier, Ask, Answered, Message }
use view { Node, View, el, text }

let ai: Model = Model(tier: .fast)

record State { n: int = 0, got: int = 0, said: String = \"\" }
pub builder App { x: int = 0 }
pub language App {
  fn clock(p: App) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, asks: inout [Ask max 8], got: [Answered max 8]) {
    st.n += 1
    PUSH
    for a in got {
      st.got += 1
      match a {
        .done(request, answer) => st.said = st.said + \"|done {request.tag}\"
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

fn ask(tag: &str) -> String {
    format!("asks.push(Ask(to: ai, messages: [.(from: .user, text: \"hi\")], tag: \"{tag}\"))")
}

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

fn reply(p: &mut Page, at: usize, reply: &str) -> bool {
    let tag = p.performed[at].0;
    let Some(f) = p.run.performed_frame(tag, reply) else {
        return false;
    };
    p.carry(&f);
    p.drain();
    true
}

const YES: &str = r#"{"result":{"text":"yo"}}"#;

#[test]
fn equal_asks_at_once_each_get_one_outcome() {
    let text = APP.replace("PUSH", &format!("if st.n == 1 {{ {0}\n {0}\n {0}\n {0} }}", ask("a")));
    let mut p = open(&text);
    p.frames(1.5);
    assert_eq!(p.performed.len(), 4);
    for at in [3, 1, 2, 0] {
        assert!(reply(&mut p, at, YES));
    }
    p.frames(2.0);
    assert_eq!(count(&p.said(), "|done a"), 4, "{}", p.said());
}

#[test]
fn equal_asks_at_once_lost_are_each_interrupted_once() {
    for log_arrives in [true, false] {
        let text = APP.replace("PUSH", &format!("if st.n == 1 {{ {0}\n {0}\n {0} }}", ask("a")));
        let mut p = page();
        p.log_arrives = log_arrives;
        let units: Vec<u16> = text.encode_utf16().collect();
        p.core.load("app.bench", &units, 0.0);
        let j = settled(&mut p.core, None, 1000.0);
        p.take(&j);
        p.frames(2.5);
        assert!(reply(&mut p, 1, YES));
        p.frames(1.0);
        p.lose(&text);
        p.frames(3.0);
        assert_eq!(p.performed.len(), 3, "log {log_arrives}");
        assert_eq!(
            count(&p.said(), "interrupted"),
            if log_arrives { 2 } else { 3 },
            "{}",
            p.said()
        );
    }
}

#[test]
fn an_odd_and_a_huge_answer_are_each_an_outcome() {
    let huge = format!(r#"{{"result":{{"text":"{}"}}}}"#, "x".repeat(3 << 20));
    let odd = r#"{"result":{"text":"a\u0000b\u001f\u2028"}}"#.to_string();
    let deep = format!(
        r#"{{"result":{{"text":"ok","extra":{}1{}}}}}"#,
        "[".repeat(400),
        "]".repeat(400)
    );
    for (said, want) in [
        (huge, "|done a"),
        (odd, "|done a"),
        (deep, "|failed the place's answer did not read"),
    ] {
        let mut p = open(&APP.replace("PUSH", &format!("if st.n == 1 {{ {} }}", ask("a"))));
        p.frames(1.5);
        assert!(reply(&mut p, 0, &said));
        p.frames(1.0);
        assert_eq!(p.said(), want);
    }
}

/// Equal asks made together by a run an edit restarted: only the first takes the stored answer.
#[test]
fn equal_asks_at_once_after_a_restart_all_take_the_stored_answer() {
    let text = APP.replace("PUSH", &format!("if st.n == 1 {{ {0}\n {0} }}", ask("a")));
    let mut p = open(&text);
    p.frames(1.5);
    reply(&mut p, 0, YES);
    reply(&mut p, 1, YES);
    assert_eq!(
        p.edit(&text.replace("/// Board", "/// Panel"), 10_000.0),
        Taken::Restarted
    );
    p.frames(2.0);
    assert_eq!(p.performed.len(), 4);
    let refreshed: Vec<bool> = p.calls[2..].iter().map(|c| c.1.contains("refresh")).collect();
    assert_eq!(refreshed, [false, false]);
}

const PART: &str = "bench 1
use host { Model, Tier, Ask, Answered, Message }
use view { Node, View, el, text }
export builder NAME { x: int = 0 }

let ai: Model = Model(tier: TIER)
record State { n: int = 0, said: String = \"\" }
pub language NAME {
  fn clock(p: NAME) -> Clock { return .tick(seconds: 1.0) }
  fn init(p: NAME) -> State { return State() }
  fn step(st: inout State, p: NAME, asks: inout [Ask max 4], got: [Answered max 4]) {
    st.n += 1
    if st.n == 1 { asks.push(Ask(to: ai, messages: [.(from: .user, text: \"hi\")], tag: \"NAME\")) }
    for a in got {
      match a {
        .done(request, answer) => st.said = st.said + \"|done {request.tag} \" + answer.text
        .refused(request, why) => st.said = st.said + \"|refused {why}\"
        .failed(request, why) => st.said = st.said + \"|failed \" + why
      }
    }
  }
  fn text(st: State, p: NAME) -> String { return st.said }
}
pub ui NAME {
  /// Board
  fn board(st: State, p: NAME, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

const BENCH: &str = "bench 1
use workbench { Workbench }
use one { One }
use two { Two }

let a = One()
let b = Two()

pub let w = Workbench()
  .part(a)
  .part(b)
  .show(a.view.board)
";

fn part(name: &str, tier: &str) -> wb_abi::RunFile {
    wb_abi::RunFile {
        pkg: 0,
        path: format!("{0}/{0}.bench", name.to_lowercase()),
        bytes: PART.replace("NAME", name).replace("TIER", tier).into(),
    }
}

fn bench_job(n: u32, one: &str, two: &str) -> RunJob {
    let mut files = vec![part("One", one), part("Two", two)];
    files.sort_by(|a, b| a.path.cmp(&b.path));
    RunJob { files, ..job(n, BENCH) }
}

fn bench_open(one: &str, two: &str) -> Page {
    let mut p = page();
    let a = p.run.take(&bench_job(1, one, two), None);
    assert_eq!(a.taken, Taken::Opened, "{:?}", a.report.diags);
    let f = p.run.show_frame(0);
    p.carry(&f);
    p
}

#[test]
fn two_parts_asks_each_get_their_own_answer() {
    let mut p = bench_open(".fast", ".best");
    p.frames(1.5);
    assert_eq!(p.performed.len(), 2, "{:?}", p.run.take_effect_events());
    p.run.take_effect_events();
    assert!(reply(&mut p, 1, r#"{"result":{"text":"second"}}"#));
    assert!(reply(&mut p, 0, r#"{"result":{"text":"first"}}"#));
    p.frames(1.5);
    let events = format!("{:?}", p.run.take_effect_events());
    assert_eq!(count(&events, "Answered(Asked"), 2, "{events}");
}

/// A workbench lost while an edit's better model waits on the card: the fresh worker is told the approved list.
#[test]
fn a_workbench_held_edit_is_still_held_by_a_fresh_worker() {
    for frames in [0.0, 1.5] {
        let mut p = bench_open(".fast", ".fast");
        p.frames(frames);
        let before = p.performed.len();
        assert_eq!(p.take(&bench_job(2, ".best", ".fast")), Taken::Kept);
        p.trap();
        let kept = settled(&mut p.core, Some("bench 1\n// two\n"), 1000.0);
        let mut next = bench_job(3, ".best", ".fast");
        next.log = kept.log;
        next.kind = kept.kind;
        next.tally = kept.tally;
        let a = p.run.take(&next, None);
        let f = p.run.show_frame(0);
        p.carry(&f);
        p.frames(2.0);
        let calls: Vec<&String> = p.calls[before..].iter().map(|c| &c.1).collect();
        assert!(
            calls.iter().all(|c| !c.contains("complex")),
            "frames {frames} {:?}: {calls:?}",
            a.taken
        );
    }
}

/// A button that asks, on a demand clock (as examples/triage).
const BUTTON: &str = "bench 1
use host { Model, Tier, Ask, Answered, Message }
use view { Node, View, el, text }

let ai: Model = Model(tier: .fast)

record Go { value: String = \"\" }
record State { asking: bool = false, presses: int = 0, said: String = \"\" }
pub builder App { x: int = 0 }
pub language App {
  fn clock(p: App) -> Clock { return .demand }
  fn init(p: App) -> State { return State() }
  fn step(st: inout State, p: App, go: [Go max 1], asks: inout [Ask max 1], got: [Answered max 2]) {
    for g in go {
      if st.asking { continue }
      st.asking = true
      st.presses += 1
      asks.push(Ask(to: ai, messages: [.(from: .user, text: \"hi\")]))
    }
    for a in got {
      st.asking = false
      match a {
        .done(request, answer) => st.said = st.said + \"|done \" + answer.text
        .refused(request, why) => st.said = st.said + \"|refused {why}\"
        .failed(request, why) => st.said = st.said + \"|failed \" + why
      }
    }
  }
}
pub let app = App()

pub ui App {
  control go = .text()
  /// Board
  fn board(st: State, p: App, v: View) -> Node { return el(.div, .(), [text(st.said)]) }
}
";

fn press(p: &mut Page) {
    let f = p.run.book_url_frame("wb:control?name=go&value=x");
    p.carry(&f);
    p.drain();
    p.frames(0.5);
}

#[test]
fn a_button_works_again_after_a_loss_mid_ask() {
    for log_arrives in [true, false] {
        let mut p = page();
        p.log_arrives = log_arrives;
        let units: Vec<u16> = BUTTON.encode_utf16().collect();
        p.core.load("app.bench", &units, 0.0);
        let j = settled(&mut p.core, None, 1000.0);
        p.take(&j);
        p.frames(3.0);
        press(&mut p);
        assert_eq!(p.performed.len(), 1, "{}", p.run.pane_markup());
        p.lose(BUTTON);
        p.frames(0.5);
        assert_eq!(p.said(), "|failed interrupted", "log {log_arrives}");
        press(&mut p);
        assert_eq!(p.performed.len(), 2, "log {log_arrives} {}", p.said());
        assert!(reply(&mut p, 1, YES));
        p.frames(0.5);
        assert_eq!(p.said(), "|failed interrupted|done yo", "log {log_arrives}");
    }
}

#[test]
fn a_seek_back_while_an_ask_is_out_gives_at_most_one_outcome_and_the_button_still_works() {
    for early in [true, false] {
        let mut p = open(BUTTON);
        p.frames(1.0);
        press(&mut p);
        p.run.pause();
        let back = p.run.seek(0.0);
        drop(back);
        p.drain();
        if early {
            assert!(reply(&mut p, 0, YES));
        }
        p.run.resume();
        p.frames(3.0);
        if !early {
            reply(&mut p, 0, YES);
            p.frames(1.0);
        }
        assert_eq!(p.said(), "|done yo", "early {early}");
        press(&mut p);
        assert_eq!(p.performed.len(), 2);
    }
}
