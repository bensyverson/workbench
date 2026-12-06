//! A wire that cannot read its producer's records notes them (issue `o6iY94`). Unreachable from
//! source: the check proves each wire's ends, so the plan is changed after the run starts. The other
//! way a record is not carried, a value with no JSON form, fails only past JSON's depth, which the
//! check refuses first (S211; probed 2026-12-06: a record type 256 levels deep runs, 257 is refused),
//! so that branch has a note and no test.

use super::*;
use crate::composed::{Composed, PartRec, WireRec};
use crate::run::RunOptions;
use bench_check::{MemorySources, check};

const SRC: &str = r#"bench 1
record Hit { n: int }
record S { got: int = 0 }
pub builder P { note: String = "" }
pub language P {
  fn init(p: P) -> S { return S() }
  fn step(st: inout S, p: P, poke: [Hit max 1], hits: [Hit max 4], sent: inout [Hit max 4]) {
    for k in poke {
      sent.push(Hit(n: k.n))
    }
    for h in hits {
      st.got += h.n
    }
  }
}
pub let a = P()
pub let b = P()
"#;

fn part(name: &str) -> PartRec {
    PartRec {
        name: name.to_string(),
        package: String::new(),
        clock: "demand".to_string(),
        ports: Vec::new(),
        frames: Vec::new(),
    }
}

fn composed() -> Composed {
    Composed {
        workbench: "w".to_string(),
        parts: vec![part("a"), part("b")],
        order: vec!["a".to_string(), "b".to_string()],
        wires: vec![WireRec {
            from: "a.out.sent".to_string(),
            to: "b.in.hits".to_string(),
            kind: "event",
            from_type: String::new(),
            to_type: String::new(),
            delay: false,
            overflow: None,
            renames: Vec::new(),
            sets: Vec::new(),
            conversions: Vec::new(),
            queue: None,
        }],
        param_wires: Vec::new(),
        params: Vec::new(),
        edges: Vec::new(),
        clock: "none".to_string(),
        page: None,
    }
}

/// Runs one poke through the wire after `change` altered the plan: the notes it left and `b`'s state.
fn run_with(change: impl FnOnce(&mut WorkbenchRun)) -> (Vec<Note>, String) {
    let ck = check("main.bench", SRC, &MemorySources::new());
    assert!(ck.ok(), "{:?}", ck.diagnostics);
    let mut run = WorkbenchRun::start(&ck, &composed(), RunOptions::default()).expect("starts");
    change(&mut run);
    let t = Seconds::new(1, 1).expect("seconds");
    let poke = wb_base::parse(r#"{"n": 7}"#).expect("json");
    run.input(Input::event(t, "a.poke", poke)).expect("logged");
    run.run_until(Seconds::new(2, 1).expect("seconds"));
    let state = wb_base::canonical(&run.state_json("b").expect("state"));
    (run.notes().to_vec(), state)
}

#[test]
fn an_untouched_wire_carries_the_record_and_notes_nothing() {
    let (notes, b) = run_with(|_| {});
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(b, r#"{"got":7}"#);
}

#[test]
fn an_event_wire_with_no_record_type_notes_the_records_it_cannot_read() {
    let (notes, b) = run_with(|run| run.wires[0].item = None);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].code, "N012");
    assert!(
        notes[0].message.contains("a.out.sent -> b.in.hits"),
        "{}",
        notes[0].message
    );
    assert!(notes[0].message.contains("not carried"), "{}", notes[0].message);
    assert_eq!(b, r#"{"got":0}"#);
}
