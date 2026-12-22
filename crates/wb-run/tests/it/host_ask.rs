//! HOST.md `[host.ask]`: every field of an `Answer` a place may report reaches the Program, is logged, and replays.

use crate::common::{checked, s};
use wb_host::ask::{Answer, AnsweredBy, Source, Tier};
use wb_run::{Answered, Input, Outcome, Run, RunOptions, RunRecord, replay};

const NOTES: &str = r#"
use host { Model, Ask, Answered }

let ai: Model = Model()

record Go { n: int = 0 }
record State { said: String = "" }
pub builder Notes { x: int = 0 }
pub language Notes {
  fn clock(p: Notes) -> Clock { return .demand }
  fn init(p: Notes) -> State { return State() }
  fn step(st: inout State, p: Notes, go: [Go max 4], asks: inout [Ask max 4], got: [Answered max 4]) {
    for g in go { asks.push(Ask(to: ai, messages: [.(from: .user, text: "hi")])) }
    for a in got {
      match a {
        .done(request, answer) => {
          st.said = "{answer.text} {answer.tier} {answer.model} {answer.tokensIn ?? -1} {answer.tokensOut ?? -1} {answer.by}"
          for x in answer.sources { st.said = st.said + " " + x.title + " " + x.url }
        }
        .refused(request, why) => st.said = "refused {why}"
        .failed(request, why) => st.said = why
      }
    }
  }
}
pub let notes = Notes()
"#;

fn state(run: &Run) -> String {
    wb_base::canonical(&run.state_json())
}

#[test]
fn what_a_place_says_of_an_answer_reaches_the_program_and_replays() {
    let full = Answer {
        model: "m-1".into(),
        tokens_in: Some(7),
        tokens_out: Some(9),
        sources: vec![Source {
            title: "T".into(),
            url: "https://t.example".into(),
        }],
        by: AnsweredBy::Preferred,
        ..Answer::new("yes".into(), false, Tier::Fast)
    };
    for (answer, said) in [
        (full, "yes fast m-1 7 9 preferred T https://t.example"),
        (Answer::new("no".into(), false, Tier::Best), "no best  -1 -1 tier"),
    ] {
        let mut run = Run::start(checked(NOTES), "notes", RunOptions::default()).unwrap();
        run.input(Input::event(s(1, 1), "go", crate::common::json(r#"{"n": 1}"#)))
            .unwrap();
        run.run_until(s(1, 1)).unwrap();
        let asked = run.take_requests().remove(0);
        let Answered::Logged(at) = run.answer(&asked, &Outcome::Answered(answer)) else {
            panic!("not logged");
        };
        run.run_until(at).unwrap();
        assert!(state(&run).contains(said), "{}", state(&run));
        let record = RunRecord::from_json(&run.record().to_json()).unwrap();
        let again = replay(checked(NOTES), &record, RunOptions::default()).unwrap();
        assert!(again.diverged.is_none(), "{:?}", again.diverged);
        assert_eq!(state(&again.run), state(&run));
    }
}

const GETS: &str = r#"
use host { Endpoint, Fetch, Fetched, get }

let api: Endpoint = Endpoint(origin: "https://a.example")

record Go { n: int = 0 }
record State { said: String = "" }
pub builder Gets { x: int = 0 }
pub language Gets {
  fn clock(p: Gets) -> Clock { return .demand }
  fn init(p: Gets) -> State { return State() }
  fn step(st: inout State, p: Gets, go: [Go max 4], asks: inout [Fetch max 4], got: [Fetched max 4]) {
    for g in go { asks.push(api.get("/", "")) }
    for a in got {
      st.said = match a {
        .done(request, response) => "done"
        .refused(request, why) => "refused {why}"
        .failed(request, why) => why
      }
    }
  }
}
pub let gets = Gets()
"#;

#[test]
fn an_outcome_the_input_cannot_hold_is_failed_with_words_and_never_dropped() {
    let mut run = Run::start(checked(GETS), "gets", RunOptions::default()).unwrap();
    run.input(Input::event(s(1, 1), "go", crate::common::json(r#"{"n": 1}"#)))
        .unwrap();
    run.run_until(s(1, 1)).unwrap();
    let asked = run.take_requests().remove(0);
    // more headers than a `Response` holds
    let headers = vec![("a".to_string(), "b".to_string()); 33];
    let Answered::Logged(at) = run.answer(&asked, &Outcome::fetched(200, headers, Vec::new())) else {
        panic!("not logged");
    };
    run.run_until(at).unwrap();
    assert!(state(&run).contains("could not be taken"), "{}", state(&run));
    assert_eq!(run.answer(&asked, &Outcome::Done), Answered::Gone);
    let record = RunRecord::from_json(&run.record().to_json()).unwrap();
    let again = replay(checked(GETS), &record, RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
    assert_eq!(state(&again.run), state(&run));
}
