//! Review probes for `RlpcJ2`: an answer a place may hand the run must end the ask with an outcome.

use wb_host::ask::{Answer, Source, Tier};
use wb_run::{Answered, Input, Outcome, Run, RunOptions, Seconds};

const NOTES: &str = r#"bench 1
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
    for a in got { st.said = "got one" }
  }
}
pub let notes = Notes()
"#;

fn outcome_of(answer: Answer) -> Answered {
    let ck = bench_check::check("notes.bench", NOTES, &wb_core::sources::sources_of(&[]));
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let mut run = Run::start(&ck, "notes", RunOptions::default()).unwrap();
    let t = Seconds::parse("1").unwrap();
    let go = wb_base::parse(r#"{"n": 1}"#).unwrap();
    run.input(Input::event(t, "go", go)).unwrap();
    run.run_until(t).unwrap();
    let asked = run.take_requests().remove(0);
    run.answer(&asked, &Outcome::Answered(answer))
}

#[test]
fn more_than_16_sources_leaves_the_ask_with_no_outcome() {
    let source = Source {
        title: "t".into(),
        url: "https://t.example".into(),
    };
    let answer = Answer {
        sources: vec![source; 17],
        ..Answer::new("yes".into(), false, Tier::Fast)
    };
    let got = outcome_of(answer);
    assert!(matches!(got, Answered::Logged(_)), "{got:?}");
}

#[test]
fn a_token_count_past_int_leaves_the_ask_with_no_outcome() {
    let answer = Answer {
        tokens_in: Some(3_000_000_000),
        ..Answer::new("yes".into(), false, Tier::Fast)
    };
    let got = outcome_of(answer);
    assert!(matches!(got, Answered::Logged(_)), "{got:?}");
}
