//! `Save` in the page's run worker (bench/HOST.md `[host.effect-when]`, `[host.save]`): a step's request is offered to
//! the page as a download, the page's answer comes back as the Program's outcome, and a scrub, a recovery or a run that
//! was replaced offers nothing again.

use wb_abi::schema::{job_kind, mime, save_outcome};
use wb_abi::{LogEntry, LogTail, Request, RunJob};
use wb_core::session_run::SessionRun;
use wb_host::{Capability, Place};

/// A report export: saves once, at its second tick.
fn exporter(name: &str) -> String {
    format!(
        "bench 1
use host {{ Save, Saved }}
use view {{ Node, View, el, text }}

record State {{ n: int = 0, said: String = \"\" }}
pub builder Day {{ step: int in 1...5 = 1 }}
pub language Day {{
  fn clock(p: Day) -> Clock {{ return .tick(seconds: 0.1) }}
  fn init(p: Day) -> State {{ return State() }}
  fn step(st: inout State, p: Day, asks: inout [Save max 2], answers: [Saved max 2]) {{
    st.n += 1
    if st.n == 2 {{ asks.push(Save(name: \"{name}\", media: \"text/csv\", bytes: \"a,b\".utf8)) }}
    for a in answers {{
      st.said = match a {{
        .done(request) => \"done \" + request.name
        .refused(request, why) => \"refused {{why}}\"
        .failed(request, why) => \"failed \" + why
      }}
    }}
  }}
}}
pub let day = Day()

pub ui Day {{
  /// Count
  fn count(st: State, p: Day, v: View) -> Node {{ return el(.div, .(), [text(\"n {{st.n}}\")]) }}
}}
"
    )
}

fn job(n: u32, text: &str) -> RunJob {
    RunJob {
        job: n,
        name: "day.bench".into(),
        text: text.into(),
        step: n,
        base_step: n.saturating_sub(1),
        kind: job_kind::TEXT,
        ..RunJob::default()
    }
}

fn opened(name: &str) -> SessionRun {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    let a = s.take(&job(1, &exporter(name)), None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    s.requests();
    s.show_frame(0);
    s
}

/// Display frames every 100 ms from `from` to `to`, with the work each one left: every request they carried.
fn frames(s: &mut SessionRun, from: u32, to: u32) -> Vec<Request> {
    let mut out = Vec::new();
    for ms in (from..=to).step_by(100) {
        out.extend(s.display_frame(f64::from(ms)).requests);
        while s.has_more() {
            out.extend(s.continue_frame().requests);
        }
    }
    out
}

/// The name, kind, bytes and tag of each file offered.
fn offers(requests: &[Request]) -> Vec<(String, u32, String, u32)> {
    requests
        .iter()
        .filter_map(|r| match r {
            Request::Download { name, mime, bytes, tag } => {
                Some((name.clone(), *mime, String::from_utf8_lossy(bytes).into_owned(), *tag))
            }
            _ => None,
        })
        .collect()
}

fn said(s: &SessionRun) -> String {
    let state = s.live().expect("a run").state_json();
    state.get("said").and_then(|v| v.as_str()).expect("said").to_owned()
}

#[test]
fn a_saved_request_is_offered_once_and_its_answer_comes_back_as_the_outcome() {
    for (outcome, code, want) in [
        (save_outcome::SAVED, "", "done report.csv"),
        (save_outcome::DOWNLOADED, "", "done report.csv"),
        (save_outcome::REFUSED, "declined", "refused declined"),
        (save_outcome::REFUSED, "too_large", "refused tooLarge"),
        (save_outcome::REFUSED, "disk full", "failed disk full"),
    ] {
        let mut s = opened("report.csv");
        let offered = offers(&frames(&mut s, 0, 1000));
        assert_eq!(offered.len(), 1, "{offered:?}");
        let (name, kind, bytes, tag) = offered[0].clone();
        assert_eq!((name.as_str(), kind, bytes.as_str()), ("report.csv", mime::TEXT, "a,b"));
        assert_eq!(said(&s), "", "nothing is heard before the page answers");
        assert!(s.saved_frame(tag, outcome, code).is_some());
        frames(&mut s, 1100, 1500);
        assert_eq!(said(&s), want);
        assert!(s.saved_frame(tag, outcome, code).is_none(), "an answer is taken once");
    }
}

#[test]
fn an_extension_the_host_refuses_is_offered_zipped_and_still_answered_once() {
    let mut s = opened("report.csv");
    let tag = offers(&frames(&mut s, 0, 1000))[0].3;
    let f = s
        .saved_frame(tag, save_outcome::REFUSED, "rejected_extension")
        .expect("ours");
    let again = offers(&f.requests);
    assert_eq!(again.len(), 1, "{again:?}");
    assert_eq!((again[0].0.as_str(), again[0].1), ("report.csv.zip", mime::ZIP));
    assert!(s.saved_frame(again[0].3, save_outcome::SAVED, "").is_some());
    frames(&mut s, 1100, 1500);
    assert_eq!(said(&s), "done report.csv");
}

#[test]
fn a_name_with_a_folder_or_no_extension_fails_and_is_never_offered() {
    for bad in ["a/b.csv", "..\\\\b.csv", "report", "..", ""] {
        let mut s = opened(bad);
        let r = frames(&mut s, 0, 1000);
        assert!(offers(&r).is_empty(), "{bad}: {r:?}");
        assert!(said(&s).starts_with("failed "), "{bad}: {}", said(&s));
    }
}

#[test]
fn a_place_denied_the_capability_refuses_each_save_as_not_offered() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![Capability::FileSave]);
    s.take(&job(1, &exporter("report.csv")), None);
    assert!(s.live().is_none(), "the card asks first");
    s.show_frame(0);
    let node = s
        .pane_node(wb_core::chrome::run_pane::PaneAct::RunAnyway)
        .expect("the card");
    s.event_frame(&super::session_run_host::click(node)).expect("the pane");
    let r = frames(&mut s, 0, 1000);
    assert!(offers(&r).is_empty(), "{r:?}");
    assert_eq!(said(&s), "refused notOffered");
}

#[test]
fn a_scrub_offers_nothing_again() {
    let mut s = opened("report.csv");
    assert_eq!(offers(&frames(&mut s, 0, 1000)).len(), 1);
    s.pause();
    s.requests();
    s.seek(0.05);
    let mut r = s.requests();
    s.seek(1.0);
    r.extend(s.requests());
    while s.has_more() {
        r.extend(s.continue_frame().requests);
    }
    s.resume();
    r.extend(s.requests());
    r.extend(frames(&mut s, 2000, 3000));
    assert!(offers(&r).is_empty(), "{r:?}");
}

#[test]
fn an_answer_for_a_run_that_was_replaced_goes_nowhere() {
    let mut s = opened("report.csv");
    let tag = offers(&frames(&mut s, 0, 1000))[0].3;
    let mut other = job(2, &exporter("report.csv"));
    other.name = "other.bench".into();
    s.take(&other, None);
    s.show_frame(0);
    assert!(s.saved_frame(tag, save_outcome::SAVED, "").is_none());
    assert_eq!(said(&s), "");
}

/// The editor core's copy of the log, from the tails the frames carried.
fn kept_log(requests: &[Request], log: &mut Vec<LogEntry>) {
    for r in requests {
        if let Request::Log { bytes } = r {
            let tail = LogTail::decode(bytes).expect("a tail");
            log.truncate(tail.cut_to as usize);
            log.extend(tail.entries);
        }
    }
}

#[test]
fn a_recovered_worker_saves_nothing_it_replayed() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&job(1, &exporter("report.csv")), None);
    let mut log = Vec::new();
    kept_log(&s.requests(), &mut log);
    kept_log(&s.show_frame(0).requests, &mut log);
    let mut tag = None;
    for ms in (0..=1000).step_by(100) {
        let f = s.display_frame(f64::from(ms));
        tag = tag.or_else(|| offers(&f.requests).first().map(|o| o.3));
        kept_log(&f.requests, &mut log);
    }
    let f = s
        .saved_frame(tag.expect("offered"), save_outcome::SAVED, "")
        .expect("ours");
    kept_log(&f.requests, &mut log);
    kept_log(&frames(&mut s, 1100, 1500), &mut log);
    assert_eq!(said(&s), "done report.csv");

    let mut fresh = SessionRun::new().with_host(Place::Page, vec![]);
    let mut recovery = job(2, &exporter("report.csv"));
    recovery.kind = job_kind::RECOVER;
    recovery.log = LogTail {
        cut_to: 0,
        entries: log,
    };
    fresh.take(&recovery, None);
    let mut r = fresh.requests();
    r.extend(fresh.show_frame(0).requests);
    while fresh.has_more() {
        r.extend(fresh.continue_frame().requests);
    }
    r.extend(frames(&mut fresh, 2000, 3000));
    assert!(offers(&r).is_empty(), "{r:?}");
    assert_eq!(said(&fresh), "done report.csv", "the outcome is in the log");
}

#[test]
fn a_worker_lost_while_the_page_still_asks_the_person_does_not_offer_the_file_again() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&job(1, &exporter("report.csv")), None);
    let mut log = Vec::new();
    kept_log(&s.requests(), &mut log);
    kept_log(&s.show_frame(0).requests, &mut log);
    let mut offered = 0;
    for ms in (0..=3000).step_by(100) {
        let f = s.display_frame(f64::from(ms));
        offered += offers(&f.requests).len();
        kept_log(&f.requests, &mut log);
    }
    assert_eq!(offered, 1);

    let mut fresh = SessionRun::new().with_host(Place::Page, vec![]);
    let mut recovery = job(2, &exporter("report.csv"));
    recovery.kind = job_kind::RECOVER;
    recovery.log = LogTail {
        cut_to: 0,
        entries: log,
    };
    fresh.take(&recovery, None);
    let mut r = fresh.requests();
    r.extend(fresh.show_frame(0).requests);
    while fresh.has_more() {
        r.extend(fresh.continue_frame().requests);
    }
    r.extend(frames(&mut fresh, 4000, 5000));
    assert!(offers(&r).is_empty(), "{r:?}");
}

const PAIR_PKG: &str = "bench 1
use host { Save, Saved }
use view { Node, View, el, text }

record State { n: int = 0, said: String = \"\" }
export builder Day { step: int in 1...5 = 1 }
pub language Day {
  fn clock(p: Day) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: Day) -> State { return State() }
  fn step(st: inout State, p: Day, asks: inout [Save max 2], answers: [Saved max 2]) {
    st.n += 1
    if st.n == 2 { asks.push(Save(name: \"part.txt\", media: \"text/plain\", bytes: \"x\".utf8)) }
    for a in answers { match a {
      .done(request) => { st.said = \"done\" }
      .refused(request, why) => { }
      .failed(request, why) => { }
    } }
  }
}

pub ui Day {
  /// Count
  fn count(st: State, p: Day, v: View) -> Node { return el(.div, .(), [text(\"n {st.n}\")]) }
}
";

const PAIR: &str = "bench 1
use workbench { Workbench }
use days { Day }

let a = Day()
let c = Day()

pub let w = Workbench()
  .part(a)
  .part(c)
  .show(a)
";

#[test]
fn a_workbench_offers_each_parts_file_and_answers_the_part_that_asked() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    let mut j = job(1, PAIR);
    j.files = vec![
        wb_abi::RunFile {
            pkg: 1,
            path: "days/day.bench".into(),
            bytes: PAIR_PKG.into(),
        },
        wb_abi::RunFile {
            pkg: 1,
            path: "days/wb-package.json".into(),
            bytes: br#"{"name": "days", "modules": ["day.bench"]}"#.to_vec(),
        },
    ];
    let a = s.take(&j, None);
    assert!(a.report.diags.is_empty(), "{:?}", a.report.diags);
    s.show_frame(0);
    let offered = offers(&frames(&mut s, 0, 1000));
    assert_eq!(offered.len(), 2, "{offered:?}");
    assert!(s.saved_frame(offered[1].3, save_outcome::SAVED, "").is_some());
    frames(&mut s, 1100, 1500);
    let said = |part: &str| {
        let state = s.bench().expect("a workbench").state_json(part).unwrap();
        state.get("said").and_then(|v| v.as_str()).unwrap().to_owned()
    };
    assert_eq!((said("a").as_str(), said("c").as_str()), ("", "done"));
}

#[test]
fn an_answer_to_a_paused_run_waits_for_its_next_instant_and_moves_no_time() {
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    let mut j = job(1, PAIR);
    j.files = vec![
        wb_abi::RunFile {
            pkg: 1,
            path: "days/day.bench".into(),
            bytes: PAIR_PKG.into(),
        },
        wb_abi::RunFile {
            pkg: 1,
            path: "days/wb-package.json".into(),
            bytes: br#"{"name": "days", "modules": ["day.bench"]}"#.to_vec(),
        },
    ];
    s.take(&j, None);
    s.show_frame(0);
    let offered = offers(&frames(&mut s, 0, 1000));
    s.pause();
    s.requests();
    let t = s.bench().unwrap().t();
    assert!(s.saved_frame(offered[0].3, save_outcome::SAVED, "").is_some());
    assert_eq!(s.bench().unwrap().t(), t);
    s.resume();
    s.requests();
    frames(&mut s, 1100, 1500);
    let state = s.bench().unwrap().state_json("a").unwrap();
    assert_eq!(state.get("said").and_then(|v| v.as_str()), Some("done"));
}

const GAIN: &str = "bench 1
use host { Save, Saved }
use view { Node, View, el, text }

record Gain { value: f64 in 0...9 = 1 }
record State { sets: int }
export builder Pic { x: int = 0 }
pub language Pic {
  fn clock(p: Pic) -> Clock { return .demand }
  fn init(p: Pic) -> State { return State(sets: 0) }
  fn step(st: inout State, p: Pic, gain: [Gain last 1], asks: inout [Save max 2], answers: [Saved max 2]) {
    for g in gain {
      st.sets += 1
      asks.push(Save(name: \"out.txt\", media: \"text/plain\", bytes: \"x\".utf8))
    }
  }
}

pub ui Pic {
  control gain = .number
  /// Board
  fn board(st: State, p: Pic, v: View) -> Node { return el(.div, .(), [text(\"{st.sets}\")]) }
}
";

const GAINS: &str = "bench 1
use workbench { Workbench }
use pic { Pic }
let a = Pic()
pub let w = Workbench()
  .part(a)
  .show(.row(items: [(1, a.view.board), (1, .controls)]))
";

#[test]
fn a_code_edit_that_puts_a_pick_back_offers_nothing_again() {
    let files = |text: &str| {
        vec![wb_abi::RunFile {
            pkg: 0,
            path: "pic/pic.bench".into(),
            bytes: text.into(),
        }]
    };
    let mut j = job(1, GAINS);
    j.files = files(GAIN);
    let mut s = SessionRun::new().with_host(Place::Page, vec![]);
    s.take(&j, None);
    s.show_frame(0);
    fn slider(d: &wb_ui::dom::DomNode) -> Option<u32> {
        if d.markup().starts_with("<input") {
            return Some(d.id);
        }
        d.kids.iter().find_map(slider)
    }
    let node = slider(s.bench().expect("a workbench").controls_dom().expect("the form")).expect("a slider");
    let set = wb_abi::Event {
        kind: wb_abi::schema::event::CHANGE_VALUE,
        value: "4".into(),
        ..super::session_run_host::click(node)
    };
    let mut r = s.event_frame(&set).expect("the form").requests;
    r.extend(s.requests());
    assert_eq!(offers(&r).len(), 1, "the person's pick saves");

    // a state of another shape is derived again from `init`, and the pick the form shows is put back
    let mut edit = job(2, GAINS);
    edit.files = files(&GAIN.replace("{ sets: int }", "{ sets: int, extra: int = 0 }"));
    s.take(&edit, None);
    let mut r = s.requests();
    r.extend(s.show_frame(0).requests);
    let state = s.bench().expect("a workbench").part_state_json("a").expect("a part");
    assert_eq!(wb_base::canonical(&state), r#"{"extra":0,"sets":1}"#, "put back");
    assert!(offers(&r).is_empty(), "{r:?}");
}
