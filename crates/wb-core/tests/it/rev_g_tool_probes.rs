//! A workbench file's tool calls, which have a path of their own (bench/HOST.md `[host.approval]`, `[host.outcome]`):
//! what the dialog names, what an edit of one part takes off it, and a run worker the watchdog lost.

use crate::fetch_page::*;
use crate::session_run_calls::{SILENT, artifact, list, page_in};
use wb_abi::schema::job_kind;
use wb_abi::{Request, RunFile, RunJob};
use wb_core::chrome::held_dialog::HeldAct;
use wb_core::session_run::Taken;

const BENCH: &str = "bench 1
use workbench { Workbench }
use filer { Filer }

let one = Filer()

pub let w = Workbench()
  .part(one)
  .show(one.view.board)
";

/// Two parts, each of its own package, so that an edit can start one over and keep the other.
const TWO: &str = "bench 1
use workbench { Workbench }
use filer { Filer }
use other { Filer as Other }

let one = Filer()
let two = Other()

pub let w = Workbench()
  .part(one)
  .part(two)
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

/// `filer` with a state that does not take over the one before.
fn started_over(filer: &str) -> String {
    filer.replace("record State { n: int = 0,", "record State { m: int = 0, n: int = 0,")
}

fn file(path: &str, text: &str) -> RunFile {
    RunFile {
        pkg: 0,
        path: path.into(),
        bytes: text.into(),
    }
}

fn bench_job(n: u32, filer: &str) -> RunJob {
    RunJob {
        files: vec![file("filer/filer.bench", filer)],
        ..job(n, BENCH)
    }
}

fn held() -> Page {
    let mut p = page_in(artifact, &[]);
    p.take(&bench_job(1, FILER));
    p.frames(1.5);
    list(&mut p, SILENT);
    assert!(p.run.held_shown().is_some());
    p
}

/// The run worker stops answering (web/runner.js `lost`): replaced, then the editor core's recovery job, which the new
/// worker takes with the workbench's text `text` and its files. Its report goes back to the editor core.
fn lose(p: &mut Page, text: &str, filer: &str) -> Taken {
    p.trap();
    let lost = p.core.run_lost(0.0).expect("a frame");
    let bytes = lost.requests.iter().find_map(|r| match r {
        Request::Run { bytes, .. } => Some(bytes.clone()),
        _ => None,
    });
    let made = RunJob::decode(&bytes.expect("a job")).expect("a job");
    assert_eq!(made.kind, job_kind::RECOVER);
    let job = RunJob {
        job: made.job,
        kind: made.kind,
        log: made.log,
        tally: made.tally,
        files: vec![file("filer/filer.bench", filer)],
        ..job(made.job, text)
    };
    let answer = p.run.take(&job, None);
    p.core.apply_report(&answer.report.encode()).expect("a report");
    let f = p.run.show_frame(0);
    p.carry(&f);
    answer.taken
}

/// The new run, up to the dialog of the call its `init` leads to.
fn up_to_the_dialog(p: &mut Page) {
    p.loaded(Some("{}"));
    p.frames(1.5);
    list(p, SILENT);
}

#[test]
fn a_workbench_s_dialog_names_its_file() {
    let p = held();
    let markup = p.run.held_markup();
    assert!(
        markup.contains("From the file \u{201c}app.bench\u{201d}, port \u{201c}one.calls\u{201d}."),
        "{markup}"
    );
    assert!(!markup.contains("From the Program"), "{markup}");
}

#[test]
fn an_edit_that_starts_a_part_over_takes_the_old_state_s_call_off_the_dialog() {
    let mut p = held();
    p.take(&bench_job(2, &started_over(FILER)));
    p.frames(1.5);
    list(&mut p, SILENT);
    let markup = p.run.held_markup();
    assert!(!markup.contains("this is the oldest"), "{markup}");
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 1, "the new state's alone");
    assert!(p.run.held_shown().is_none());
}

#[test]
fn an_edit_that_starts_one_part_over_leaves_the_other_part_s_call() {
    let two = |n, filer: &str| RunJob {
        files: vec![file("filer/filer.bench", filer), file("other/other.bench", FILER)],
        ..job(n, TWO)
    };
    let mut p = page_in(artifact, &[]);
    p.take(&two(1, FILER));
    p.frames(1.5);
    list(&mut p, SILENT);
    assert!(p.run.held_markup().contains("2 wait"), "{}", p.run.held_markup());
    p.take(&two(2, &started_over(FILER)));
    p.frames(0.2);
    let markup = p.run.held_markup();
    assert!(markup.contains("port \u{201c}two.calls\u{201d}"), "{markup}");
    assert!(!markup.contains("this is the oldest"), "{markup}");
}

#[test]
fn a_workbench_lost_after_a_write_left_says_the_repeat_was_sent() {
    let mut p = held();
    p.press(HeldAct::Send);
    assert_eq!(p.performed.len(), 1);
    assert_eq!(lose(&mut p, BENCH, FILER), Taken::Opened, "composed, as after a trap");
    up_to_the_dialog(&mut p);
    let markup = p.run.held_markup();
    assert!(markup.contains("already sent"), "{markup}");
    assert!(markup.contains("one.calls"), "a part's port, not a Program's: {markup}");
    assert_eq!(p.performed.len(), 1);
}

#[test]
fn a_workbench_lost_before_a_write_left_asks_with_no_word_of_a_repeat() {
    let mut p = held();
    assert_eq!(lose(&mut p, BENCH, FILER), Taken::Opened);
    up_to_the_dialog(&mut p);
    let markup = p.run.held_markup();
    assert!(
        !markup.contains("already sent") && !markup.contains("this is the oldest"),
        "{markup}"
    );
    assert!(p.performed.is_empty());
}

#[test]
fn a_workbench_lost_twice_is_opened_twice_and_still_says_the_write_was_sent() {
    let mut p = held();
    p.press(HeldAct::Send);
    assert_eq!(lose(&mut p, BENCH, FILER), Taken::Opened);
    assert_eq!(lose(&mut p, BENCH, FILER), Taken::Opened);
    up_to_the_dialog(&mut p);
    assert!(p.run.held_markup().contains("already sent"), "{}", p.run.held_markup());
}

#[test]
fn a_workbench_lost_with_its_text_edited_since_is_opened_on_the_new_text() {
    let mut p = held();
    p.press(HeldAct::Send);
    let edited = format!("{BENCH}// again\n");
    assert_eq!(lose(&mut p, &edited, FILER), Taken::Opened);
    up_to_the_dialog(&mut p);
    assert!(p.run.held_markup().contains("already sent"), "{}", p.run.held_markup());
}

#[test]
fn a_workbench_lost_with_a_text_that_does_not_check_waits_for_one_that_does() {
    let mut p = held();
    p.press(HeldAct::Send);
    let broken = format!("{BENCH}let = \n");
    assert_eq!(lose(&mut p, &broken, FILER), Taken::Kept);
    assert_eq!(p.take(&bench_job(20, FILER)), Taken::Opened);
    up_to_the_dialog(&mut p);
    assert!(p.run.held_markup().contains("already sent"), "{}", p.run.held_markup());
}

/// A workbench's run sends no log: its list of destinations is the word that it is up again.
#[test]
fn a_trap_after_a_workbench_s_recovery_asks_for_no_card() {
    let mut p = held();
    assert_eq!(lose(&mut p, BENCH, FILER), Taken::Opened);
    up_to_the_dialog(&mut p);
    p.trap();
    let next = settled(&mut p.core, Some("bench 1\n// two\n"), 1000.0);
    assert_eq!(next.kind, job_kind::TEXT);
}

/// Only a workbench file is opened anew: a Program whose text no longer checks is recovered from its log, whatever it
/// says it uses.
#[test]
fn a_single_program_lost_with_a_broken_text_is_still_recovered_from_its_log() {
    let polls = app("asks.push(api.get(\"/a\", \"a\"))");
    let mut p = opened(&polls);
    p.frames(1.5);
    let broken = polls.replace("use view", "use workbench { Workbench }\nuse view") + "let = \n";
    p.lose(&broken);
}
