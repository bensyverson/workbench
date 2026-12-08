//! Low edges from the review of `wb bench play` (leaf Tzsnle): what a keeping rewind orders, and what a build key's
//! label separator can hold.

use crate::common::{checked, json, s};
use wb_run::{Input, Later, Run, RunOptions, replay};

const SRC: &str = r#"
record Note { n: int }
pub builder B { x: int = 0 }
record State { seen: [int] = [int]() }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, hit: [Note max 4]) {
    for h in hit { st.seen.push(h.n) }
  }
}
pub let b = B()
"#;

fn hit(t: wb_run::Seconds, n: i64) -> Input {
    Input::event(t, "hit", json(&format!("{{\"n\": {n}}}")))
}

/// With `Later::Keep`, an input logged at the stamp of a held one plays before it: the new input is in the log when the held
/// one is put back, and the held ones follow every input of their stamp (the log's order within a stamp, which a replay
/// of the record reads again).
#[test]
fn a_new_input_at_a_held_inputs_stamp_plays_before_it_and_replays_so() {
    let mut run = Run::start(checked(SRC), "b", RunOptions::default()).unwrap();
    run.input(hit(s(1, 1), 1)).unwrap();
    run.run_until(s(2, 1)).unwrap();
    run.rewind(s(1, 2), Later::Keep).unwrap();
    run.input(hit(s(1, 1), 2)).unwrap();
    run.run_until(s(2, 1)).unwrap();
    assert_eq!(wb_base::canonical(&run.state_json()), r#"{"seen":[2,1]}"#);
    let again = replay(checked(SRC), &run.record(), RunOptions::default()).unwrap();
    assert!(again.diverged.is_none(), "{:?}", again.diverged);
}
