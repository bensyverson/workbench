//! A request end to end in the library: a stand-in `sample` calls the tool, the tool edits a text through a stand-in
//! history, the request is undone. The page's own wiring (wb-core) has the same test over the real session.

use crate::snippet::Fake;
use wb_agent::{Done, Ledger, Requests, Step, run_input};

/// A history of whole texts with identity, as wb-core's has: each write is a step with a fresh id.
struct History {
    texts: Vec<(u32, String)>,
    next: u32,
}

impl History {
    fn current_text(&self) -> &str {
        &self.texts.last().unwrap().1
    }
    fn ids_top_down(&self) -> Vec<u32> {
        self.texts.iter().rev().map(|(i, _)| *i).collect()
    }
    fn write(&mut self, text: &str) -> u32 {
        self.next += 1;
        self.texts.push((self.next, text.into()));
        self.next
    }
    fn undo(&mut self) {
        self.texts.pop();
    }
}

/// A stand-in `sample`: the model's one tool call, then its answer.
fn model(tool_input: &str, world: &mut Fake, hist: &mut History, ledger: &mut Ledger) -> (Step, String) {
    let before = world.writes.len();
    let r = run_input(tool_input, world);
    let applied = world.writes.len() - before;
    for w in &world.writes[before..] {
        let id = hist.write(w);
        ledger.note(id);
    }
    (
        Step {
            code: tool_input.into(),
            result: r.result,
            error: r.error,
            applied: applied as u32,
        },
        "Changed the value.".into(),
    )
}

#[test]
fn a_request_edits_the_workbench_and_is_undone() {
    let mut world = Fake::new("bench 1\nlet gain = 1\n");
    let mut hist = History {
        texts: vec![(1, world.text.clone())],
        next: 1,
    };
    let mut requests = Requests::default();
    requests.set_enabled(true);
    requests.set_file_open(true);

    let id = requests.begin("make the gain 3").unwrap();
    let mut ledger = Ledger::default();
    let (step, answer) = model(
        "return edit(\"gain = 1\", \"gain = 3\")",
        &mut world,
        &mut hist,
        &mut ledger,
    );
    assert!(!step.error, "{}", step.result);
    *requests.ledger(id).unwrap() = ledger;
    requests.step(id, step);
    requests.finish(
        id,
        Done::Answered {
            text: answer,
            truncated: false,
        },
    );

    assert_eq!(hist.current_text(), "bench 1\nlet gain = 3\n");
    let q = requests.state().request.unwrap();
    assert!(q.can_undo);
    assert_eq!(q.applied, 1);

    // undo by request: the ledger plans it against the history's identities
    let begun = requests.undo_begin().unwrap();
    let n = requests.ledger(begun).unwrap().plan_undo(&hist.ids_top_down()).unwrap();
    for _ in 0..n {
        hist.undo();
    }
    requests.undo_end(begun, Ok(()));
    assert_eq!(hist.current_text(), "bench 1\nlet gain = 1\n");
    assert!(requests.state().request.unwrap().undone);
}
