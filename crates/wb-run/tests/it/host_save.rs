//! `Save` (bench/HOST.md `[host.effect-when]`, `[host.outcome]`, `[host.outcome-port]`): a step's requests are handed
//! out once, after the step commits; a trap, a replay and a rewind perform nothing; each outcome is a logged input on a
//! later instant, routed to the input its request's port pairs with, and carries the request.

use crate::common;
use crate::composed::*;
use bench_check::MemorySources;
use common::{checked, json, s};
use wb_run::{
    Answered, Asked, EngineKind, Input, InputKind, Later, Outcome, Refusal, Run, RunOptions, RunRecord, WorkbenchRun,
    replay, replay_workbench,
};

const REPORT: &str = r#"
use host { Save, Saved, Refusal }
record Ev { name: String = "", boom: bool = false }
record State { said: [String max 20] = [], got: int = 0 }
pub builder B { x: int = 0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, ev: [Ev max 4], asks: inout [Save max 4], answers: [Saved max 4]) {
    for e in ev {
      asks.push(Save(name: e.name, media: "text/plain", bytes: e.name.utf8))
      if e.boom { let b = [int]()[0] }
    }
    for a in answers {
      match a {
        .done(request) => { st.said.push("done " + request.name)
          st.got += request.bytes.count }
        .refused(request, why) => { st.said.push("refused {request.name} {why}") }
        .failed(request, why) => { st.said.push("failed " + request.name + " " + why) }
      }
    }
  }
}
pub let b = B()
"#;

fn start() -> Run<'static> {
    Run::start(checked(REPORT), "b", RunOptions::default()).unwrap()
}

fn ev(t: i64, name: &str) -> Input {
    Input::event(s(t, 1), "ev", json(&format!(r#"{{"name": "{name}"}}"#)))
}

fn send(run: &mut Run, t: i64, name: &str) {
    run.input(ev(t, name)).unwrap();
    run.run_until(s(t, 1)).unwrap();
}

fn state(run: &Run) -> String {
    wb_base::canonical(&run.state_json())
}

fn names(asked: &[Asked]) -> Vec<String> {
    asked
        .iter()
        .map(|a| a.request.get("name").and_then(|v| v.as_str()).unwrap().to_owned())
        .collect()
}

#[test]
fn a_committed_steps_requests_are_handed_out_once_in_push_order() {
    let mut run = start();
    assert!(run.take_requests().is_empty());
    run.input(ev(1, "a.txt")).unwrap();
    run.input(ev(1, "b.txt")).unwrap();
    run.run_until(s(1, 1)).unwrap();
    let asked = run.take_requests();
    assert_eq!(names(&asked), ["a.txt", "b.txt"]);
    assert_eq!((asked[0].port.as_str(), asked[0].t), ("asks", s(1, 1)));
    assert_eq!(asked[0].bytes(&["bytes"]).unwrap().as_slice(), b"a.txt");
    assert!(run.take_requests().is_empty(), "handed out once");
    send(&mut run, 2, "c.txt");
    assert_eq!(names(&run.take_requests()), ["c.txt"]);
}

#[test]
fn a_step_that_traps_performs_nothing_and_the_step_before_it_still_does() {
    let mut run = start();
    run.input(ev(1, "good.txt")).unwrap();
    run.input(Input::event(
        s(2, 1),
        "ev",
        json(r#"{"name": "bad.txt", "boom": true}"#),
    ))
    .unwrap();
    assert!(run.run_until(s(3, 1)).is_err());
    assert!(run.stopped().is_some());
    assert_eq!(names(&run.take_requests()), ["good.txt"]);
}

#[test]
fn an_outcome_comes_back_later_on_the_paired_input_carrying_its_request() {
    for (outcome, said) in [
        (Outcome::Done, "done a.txt"),
        (Outcome::Refused(Refusal::Declined), "refused a.txt declined"),
        (Outcome::Refused(Refusal::NotOffered), "refused a.txt notOffered"),
        (Outcome::Refused(Refusal::TooLarge), "refused a.txt tooLarge"),
        (Outcome::Failed("disk full".into()), "failed a.txt disk full"),
    ] {
        let mut run = start();
        send(&mut run, 1, "a.txt");
        let asked = run.take_requests().remove(0);
        let Answered::Logged(at) = run.answer(&asked, &outcome) else {
            panic!("{outcome:?}");
        };
        assert!(at >= s(1001, 1000), "{at:?}");
        let log = run.log_from(0);
        let last = log.last().unwrap();
        assert_eq!(
            (last.kind, last.name.as_str(), last.t),
            (InputKind::Event, "answers", at)
        );
        assert!(!state(&run).contains(said), "not before its instant");
        run.run_until(at).unwrap();
        assert!(state(&run).contains(said), "{said}: {}", state(&run));
        // exactly one outcome per request
        assert_eq!(run.answer(&asked, &outcome), Answered::Gone);
    }
}

#[test]
fn a_case_of_the_outcome_is_no_input_of_its_own() {
    let mut run = start();
    let e = run.input(Input::event(s(1, 1), "done", json("{}"))).unwrap_err();
    assert_eq!(e.code, "N011", "{e:?}");
}

#[test]
fn a_replay_reaches_the_same_state_from_the_record_alone() {
    let mut run = start();
    send(&mut run, 1, "a.txt");
    let asked = run.take_requests().remove(0);
    run.answer(&asked, &Outcome::Done);
    run.run_until(s(2, 1)).unwrap();
    assert!(state(&run).contains(r#""got":5"#), "{}", state(&run));
    let record_json = run.record().to_json();
    let text = wb_base::canonical(&record_json);
    let hash = wb_base::sha256_hex(b"a.txt");
    assert!(
        text.contains(&format!(r#""blobs":{{"{hash}""#)),
        "the record carries the saved bytes, once, by hash: {text}"
    );
    let record = RunRecord::from_json(&record_json).unwrap();
    let again = replay(checked(REPORT), &record, RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(state(&again.run), state(&run));
}

#[test]
fn a_replay_that_is_told_to_forget_performs_nothing() {
    let mut run = start();
    send(&mut run, 1, "a.txt");
    run.skip_requests();
    assert!(run.take_requests().is_empty());
    send(&mut run, 2, "b.txt");
    assert_eq!(names(&run.take_requests()), ["b.txt"]);
}

#[test]
fn a_scrub_back_and_forward_through_the_held_history_performs_nothing() {
    let mut run = start();
    for t in 1..4 {
        send(&mut run, t, &format!("{t}.txt"));
    }
    assert_eq!(run.take_requests().len(), 3);
    run.rewind(s(1, 1), Later::Keep).unwrap();
    assert!(run.take_requests().is_empty());
    run.run_until(s(2, 1)).unwrap();
    assert!(run.take_requests().is_empty());
    run.run_until(s(5, 1)).unwrap();
    assert!(run.take_requests().is_empty(), "the whole history again");
    send(&mut run, 6, "new.txt");
    assert_eq!(names(&run.take_requests()), ["new.txt"]);
}

#[test]
fn resuming_from_a_scrubbed_back_moment_performs_that_branches_requests() {
    let mut run = start();
    for t in 1..4 {
        send(&mut run, t, &format!("{t}.txt"));
    }
    run.take_requests();
    run.rewind(s(1, 1), Later::Keep).unwrap();
    run.drop_later();
    assert!(run.take_requests().is_empty());
    send(&mut run, 2, "branch.txt");
    assert_eq!(names(&run.take_requests()), ["branch.txt"]);
    // and a dropping rewind is a branch too
    run.rewind(s(1, 1), Later::Drop).unwrap();
    assert!(run.take_requests().is_empty());
    send(&mut run, 2, "again.txt");
    assert_eq!(names(&run.take_requests()), ["again.txt"]);
}

#[test]
fn an_answer_that_arrives_while_scrubbed_back_waits_for_the_live_end() {
    let mut run = start();
    send(&mut run, 1, "a.txt");
    send(&mut run, 2, "b.txt");
    let asked = run.take_requests();
    run.rewind(s(1, 1), Later::Keep).unwrap();
    assert_eq!(run.answer(&asked[1], &Outcome::Done), Answered::Later);
    assert_eq!(run.later(), Some(s(2, 1)), "the history is still held");
    run.run_until(s(3, 1)).unwrap();
    assert!(matches!(run.answer(&asked[1], &Outcome::Done), Answered::Logged(_)));
}

#[test]
fn an_answer_to_a_request_a_branch_left_behind_goes_nowhere() {
    let mut run = start();
    send(&mut run, 1, "a.txt");
    send(&mut run, 2, "b.txt");
    let asked = run.take_requests();
    run.rewind(s(1, 1), Later::Drop).unwrap();
    assert_eq!(run.answer(&asked[1], &Outcome::Done), Answered::Gone);
    // the one made before the branch point is still waiting for its answer
    assert!(matches!(run.answer(&asked[0], &Outcome::Done), Answered::Logged(_)));
}

#[test]
fn a_branch_between_a_request_and_its_outcome_still_gives_it_the_outcome() {
    let mut run = start();
    send(&mut run, 1, "a.txt");
    let asked = run.take_requests().remove(0);
    let Answered::Logged(at) = run.answer(&asked, &Outcome::Done) else {
        panic!()
    };
    run.run_until(s(3, 1)).unwrap();
    assert!(at < s(3, 1));
    // back to the request's instant, and on from there: the file is saved, so the new branch hears of it
    run.rewind(s(1, 1), Later::Drop).unwrap();
    assert!(!state(&run).contains("done a.txt"), "{}", state(&run));
    run.run_until(s(3, 1)).unwrap();
    assert!(state(&run).contains("done a.txt"), "{}", state(&run));
    assert_eq!(state(&run).matches("done a.txt").count(), 1, "{}", state(&run));
    assert!(run.take_requests().is_empty());
}

/// Two parts that each save what they are sent.
fn pair() -> Fixture {
    let m = MemorySources::new().with_package(
        "saver",
        "bench 1\nuse host { Save, Saved }\nrecord Ev { name: String = \"\" }\nrecord St { said: [String max 9] = [] }\n\
         export builder Saver { x: int = 0 }\npub language Saver {\n\
         fn init(p: Saver) -> St { return St() }\n\
         fn text(st: St, p: Saver) -> String { return \"{st.said.count}\" }\n\
         fn step(st: inout St, p: Saver, ev: [Ev max 4], asks: inout [Save max 4], answers: [Saved max 4]) {\n\
         for e in ev { asks.push(Save(name: e.name, media: \"text/plain\", bytes: e.name.utf8)) }\n\
         for a in answers { match a { .done(request) => { st.said.push(request.name) }\n .refused(request, why) => { }\n .failed(request, why) => { }\n } }\n  }\n}\n",
    );
    let entry = "bench 1\nuse workbench { Workbench }\nuse saver { Saver }\nlet a = Saver()\nlet c = Saver()\n\
        pub let w = Workbench()\n  .part(a)\n  .part(c)\n  .show(a)\n";
    fixture(&m, entry, "w")
}

fn part_state(run: &WorkbenchRun, part: &str) -> String {
    wb_base::canonical(&run.state_json(part).unwrap())
}

#[test]
fn a_workbench_hands_out_each_parts_requests_and_routes_each_answer_to_its_part() {
    let f = pair();
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap();
    run.input(Input::event(s(1, 1), "c.ev", json(r#"{"name": "c.txt"}"#)))
        .unwrap();
    run.run_until(s(1, 1));
    let asked = run.take_requests();
    assert_eq!((asked.len(), asked[0].port.as_str()), (1, "c.asks"));
    assert!(run.take_requests().is_empty());
    let Answered::Logged(at) = run.answer(&asked[0], &Outcome::Done) else {
        panic!()
    };
    run.run_until(at);
    assert!(part_state(&run, "c").contains("c.txt"), "{}", part_state(&run, "c"));
    assert!(
        part_state(&run, "a").contains(r#""said":[]"#),
        "{}",
        part_state(&run, "a")
    );

    let record = run.record();
    let again = replay_workbench(&f.ck, &f.composed, &record, RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(part_state(&again.run, "c"), part_state(&run, "c"));
}

#[test]
fn a_workbench_scrub_performs_nothing_and_a_branch_performs_its_own() {
    let f = pair();
    let options = RunOptions {
        checkpoint_every: s(100, 1),
        ..RunOptions::default()
    };
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, options).unwrap();
    let send = |run: &mut WorkbenchRun, t: i64, name: &str| {
        run.input(Input::event(s(t, 1), "a.ev", json(&format!(r#"{{"name": "{name}"}}"#))))
            .unwrap();
        run.run_until(s(t, 1));
    };
    for t in 1..4 {
        send(&mut run, t, &format!("{t}.txt"));
    }
    assert_eq!(run.take_requests().len(), 3);
    run.rewind(s(1, 1), Later::Keep);
    assert!(run.take_requests().is_empty());
    run.run_until(s(4, 1));
    assert!(run.take_requests().is_empty());
    run.rewind(s(2, 1), Later::Drop);
    assert!(run.take_requests().is_empty());
    send(&mut run, 3, "new.txt");
    assert_eq!(names(&run.take_requests()), ["new.txt"]);
}

#[test]
fn every_engine_hands_out_the_same_requests_and_takes_the_same_outcomes() {
    let play = |engine: EngineKind| {
        let options = RunOptions {
            engine,
            c: Some(crate::common::c_backend()),
            ..RunOptions::default()
        };
        let mut run = Run::start(checked(REPORT), "b", options).unwrap();
        send(&mut run, 1, "a.txt");
        let asked = run.take_requests().remove(0);
        assert_eq!(asked.bytes(&["bytes"]).unwrap().as_slice(), b"a.txt", "{engine:?}");
        let Answered::Logged(at) = run.answer(&asked, &Outcome::Done) else {
            panic!("{engine:?}")
        };
        run.run_until(at).unwrap();
        assert_eq!(run.engine().used, engine, "{:?}", run.engine());
        (state(&run), run.record().hashes)
    };
    let want = play(EngineKind::Tree);
    assert_eq!(play(EngineKind::Ir), want);
    assert_eq!(play(EngineKind::Lir), want);
    assert_eq!(play(EngineKind::C), want);
}

const TICKING: &str = r#"
use host { Save, Saved }
record Ev { name: String = "" }
record State { done: int = 0 }
pub builder B { x: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.1) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, ev: [Ev max 4], asks: inout [Save max 4], answers: [Saved max 4]) {
    for e in ev { asks.push(Save(name: e.name, media: "text/plain", bytes: e.name.utf8)) }
    for a in answers { st.done += 1 }
  }
}
pub let b = B()
"#;

/// A branch made after the held history gave the log its outcome back, but before the grid instant that applies it.
#[test]
fn a_branch_does_not_log_again_an_outcome_still_waiting_in_the_log() {
    let mut run = Run::start(checked(TICKING), "b", RunOptions::default()).unwrap();
    run.input(Input::event(s(1, 20), "ev", json(r#"{"name": "a.txt"}"#)))
        .unwrap();
    run.run_until(s(1, 10)).unwrap();
    let asked = run.take_requests().remove(0);
    assert!(matches!(run.answer(&asked, &Outcome::Done), Answered::Logged(_)));
    run.run_until(s(1, 2)).unwrap();
    run.rewind(s(1, 10), Later::Keep).unwrap();
    run.run_until(s(15, 100)).unwrap();
    run.drop_later();
    run.run_until(s(1, 1)).unwrap();
    assert_eq!(run.log_from(0).iter().filter(|i| i.name == "answers").count(), 1);
    assert_eq!(state(&run), r#"{"done":1}"#);
}

#[test]
fn a_workbench_branch_does_not_log_again_an_outcome_still_waiting_in_the_log() {
    let m = MemorySources::new().with_package(
        "ticking",
        "bench 1\nuse host { Save, Saved }\nrecord Ev { name: String = \"\" }\nrecord St { done: int = 0 }\n\
         export builder Saver { x: int = 0 }\npub language Saver {\n\
         fn clock(p: Saver) -> Clock { return .tick(seconds: 0.1) }\n\
         fn init(p: Saver) -> St { return St() }\n\
         fn text(st: St, p: Saver) -> String { return \"{st.done}\" }\n\
         fn step(st: inout St, p: Saver, ev: [Ev max 4], asks: inout [Save max 4], answers: [Saved max 4]) {\n\
         for e in ev { asks.push(Save(name: e.name, media: \"text/plain\", bytes: e.name.utf8)) }\n\
         for a in answers { st.done += 1 }\n  }\n}\n",
    );
    let entry = "bench 1\nuse workbench { Workbench }\nuse ticking { Saver }\nlet a = Saver()\n\
        pub let w = Workbench()\n  .part(a)\n  .show(a)\n";
    let f = fixture(&m, entry, "w");
    let mut run = WorkbenchRun::start(&f.ck, &f.composed, RunOptions::default()).unwrap();
    run.input(Input::event(s(1, 20), "a.ev", json(r#"{"name": "a.txt"}"#)))
        .unwrap();
    run.run_until(s(1, 10));
    let asked = run.take_requests().remove(0);
    assert!(matches!(run.answer(&asked, &Outcome::Done), Answered::Logged(_)));
    run.run_until(s(1, 2));
    run.rewind(s(1, 10), Later::Keep);
    run.run_until(s(15, 100));
    run.drop_later();
    run.run_until(s(1, 1));
    assert_eq!(part_state(&run, "a"), r#"{"done":1}"#);
}
