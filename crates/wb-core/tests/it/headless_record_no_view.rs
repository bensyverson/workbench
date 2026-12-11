//! A `language` whose `ui` block holds only a `.record` Control (no view function) still opens its run, so
//! `wb run` can play the Control (finding K5, project/2026-12-11-stage-3-dogfood-findings.md: `control name=<c>`
//! gave `WB022: the form draws no input for go`, while `wb help run-verbs` says a bare line plays a record
//! Control; adding any view function made it work).

use super::headless_page::program;
use wb_core::headless::{Page, batch_text};

/// The Program of the finding: a `text` hook, a record input, and a `ui` holding only the Control.
const ONLY_CONTROL: &str = "bench 1
use view { Node }

record Go { n: int = 0 }
record State { said: String = \"\" }
pub builder Ping { x: int = 0 }
pub language Ping {
  fn init(p: Ping) -> State { return State() }
  fn step(st: inout State, p: Ping, go: [Go max 4]) {
    for g in go { st.said = \"go {g.n}\" }
  }
  fn text(st: State, p: Ping) -> String { return st.said }
}
pub let ping = Ping()

pub ui Ping {
  control go = .record()
}
";

#[test]
fn a_bare_control_plays_a_record_control_when_the_ui_holds_only_it() {
    let mut page = Page::open(program(ONLY_CONTROL));
    let b = page.run_script("control name=go\nexpect text=ping has=\"go 0\"\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn a_record_controls_fields_play_when_the_ui_holds_only_it() {
    let mut page = Page::open(program(ONLY_CONTROL));
    let b = page.run_script("control name=go n=3\nexpect state=said has=\"go 3\"\n");
    assert!(!b.failed(), "{}", batch_text(&b));
}

#[test]
fn names_lists_the_control_so_the_line_is_writable_without_guessing() {
    let mut page = Page::open(program(ONLY_CONTROL));
    let b = page.run_script("names\n");
    assert!(!b.failed(), "{}", batch_text(&b));
    let text = batch_text(&b);
    assert!(text.contains("control name=go"), "{text}");
}
