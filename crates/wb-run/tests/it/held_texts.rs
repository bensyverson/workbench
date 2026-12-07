//! What a run that rebuilds from text keeps of the texts it checked (issue AwBTjS): each build holds
//! its own `Checked`, so a text no build the run can bring back is of is freed, however many texts a
//! drag tries, and a rewind still finds every build a checkpoint stands on.

use crate::common::s;
use bench_check::{Checked, MemorySources};
use bench_eval::CheckedRef;
use std::rc::{Rc, Weak};
use wb_run::{Later, Run, RunOptions, Source};

fn text(k: i64) -> String {
    format!(
        "bench 1
pub builder B {{ x: int = 0 }}
record State {{ n: int = 0 }}
pub language B {{
  fn clock(p: B) -> Clock {{ return .tick(seconds: 0.25) }}
  fn init(p: B) -> State {{ return State(n: {k}) }}
  fn step(st: inout State, p: B) {{ st.n += 1 }}
}}
pub let b = B()
"
    )
}

fn source(entry: &str) -> Source<'static> {
    let provider = Box::leak(Box::new(MemorySources::new()));
    Source::new(provider, "main.bench", Box::leak(entry.to_string().into_boxed_str()))
}

fn weak(ck: &CheckedRef) -> Weak<Checked> {
    match ck {
        CheckedRef::Shared(rc) => Rc::downgrade(rc),
        CheckedRef::Borrowed(_) => panic!("a run from text shares its Checked"),
    }
}

#[test]
fn a_text_no_build_holds_is_freed_and_the_start_is_kept_for_a_rewind() {
    let src = source(&text(0));
    let mut run = Run::start_source(&src, "b", RunOptions::default()).unwrap();
    let start = weak(run.checked());
    // The first rebuild lands at 0, an instant of the tick clock, whose checkpoint then holds it; the
    // later ones land a millisecond apart, between instants, where no checkpoint stands.
    run.rebuild_now(&text(1)).unwrap();
    run.rebuild_now(&text(2)).unwrap();
    let first = weak(run.checked());
    for k in 3..40 {
        run.rebuild_now(&text(k)).unwrap();
    }
    assert!(first.upgrade().is_none(), "a text tried and left is freed");
    assert!(
        start.upgrade().is_some(),
        "the start's checkpoint can bring its build back"
    );
    assert_eq!(run.checkpoints(), vec![None, Some(s(0, 1))]);
    assert_eq!(run.parked_builds(), 2, "the start's and the one at 0");
    run.rewind(s(0, 1), Later::Drop).unwrap();
    assert_eq!(run.revision(), 2, "the rewind brought the build at 0 back");
    assert!(start.upgrade().is_some());
}

#[test]
fn checked_of_shares_a_held_text_and_knows_no_other() {
    let entry = text(0);
    let src = source(&entry);
    let mut run = Run::start_source(&src, "b", RunOptions::default()).unwrap();
    run.rebuild_now(&text(1)).unwrap();
    run.rebuild_now(&text(2)).unwrap();
    let now = run.checked_of(&text(2)).expect("the text in force");
    assert!(now.same(run.checked()));
    let start = run.checked_of(&entry).expect("the start's, parked for a rewind");
    assert!(!start.same(run.checked()));
    run.rebuild_now(&text(3)).unwrap();
    assert!(run.checked_of(&text(2)).is_none(), "no build is of it any more");
    assert!(run.checked_of(&text(1)).is_some(), "the checkpoint at 0 stands on it");
}

#[test]
fn a_run_from_a_checked_borrows_it_and_has_no_text_to_share() {
    let ck = bench_check::check("main.bench", &text(0), &MemorySources::new());
    let run = Run::start(&ck, "b", RunOptions::default()).unwrap();
    assert!(run.checked().same(&CheckedRef::Borrowed(&ck)));
    assert!(run.checked_of(&text(0)).is_none());
}
