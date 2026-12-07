//! What no well-typed Program can reach from its source, through an engine that fails on purpose.

use super::*;
use crate::engine::Hooks;
use bench_check::{MemorySources, check};
use bench_rt::{Counts, ParamId};

/// The engine in force, with `hash` failing.
struct FailingHash<'a> {
    inner: Option<Box<dyn Hooks<'a> + 'a>>,
}

impl<'a> FailingHash<'a> {
    fn inner(&mut self) -> &mut Box<dyn Hooks<'a> + 'a> {
        self.inner.as_mut().expect("an engine to wrap")
    }
}

impl<'a> Hooks<'a> for FailingHash<'a> {
    fn clock(&mut self, build: &mut bench_eval::Program<'_>) -> Result<Val, Fault> {
        self.inner().clock(build)
    }
    fn init(&mut self, build: &mut bench_eval::Program<'_>) -> Result<(), Fault> {
        self.inner().init(build)
    }
    fn step(&mut self, build: &mut bench_eval::Program<'_>, ports: Vec<Val>) -> Result<Vec<Val>, Fault> {
        self.inner().step(build, ports)
    }
    fn text(&mut self, build: &mut bench_eval::Program<'_>) -> Result<Val, Fault> {
        self.inner().text(build)
    }
    fn hash(&self) -> Result<[u8; 32], String> {
        Err("forced".to_string())
    }
    fn state(&self) -> Option<Val> {
        self.inner.as_ref().and_then(|i| i.state())
    }
    fn set_state(&mut self, state: Val) -> bool {
        self.inner().set_state(state)
    }
    fn set_param(&mut self, build: &mut bench_eval::Program<'_>, id: ParamId, value: Val) -> bool {
        self.inner().set_param(build, id, value)
    }
    fn counts(&self) -> Counts {
        self.inner.as_ref().map_or(Counts::default(), |i| i.counts())
    }
}

const TICKS: &str = r#"bench 1
pub builder B { x: int = 0 }
record State { n: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.n += 1 }
}
pub let b = B()
"#;

/// A failed hash after a step stops the run (N004, at that instant), as a trap does: no instant
/// runs after it without a hash (issue 2l5qzg).
#[test]
fn a_state_hash_that_fails_after_a_step_stops_the_run() {
    let ck = check("main.bench", TICKS, &MemorySources::new());
    assert!(ck.ok());
    let mut run = Run::start(&ck, "b", RunOptions::default()).expect("starts");
    run.run_until(Seconds::new(1, 4).expect("seconds")).expect("runs");
    let inner = std::mem::replace(&mut run.cur.engine, Box::new(FailingHash { inner: None }));
    run.cur.engine = Box::new(FailingHash { inner: Some(inner) });
    let half = Seconds::new(1, 2).expect("seconds");
    let e = run
        .run_until(Seconds::new(1, 1).expect("seconds"))
        .expect_err("the hash fails");
    assert_eq!((e.code, e.t), (N004, Some(half)), "{e:?}");
    assert_eq!(run.stopped().map(|s| s.t), Some(Some(half)));
    assert_eq!(run.next_instant(), None, "a stopped run has no instant due");
    assert_eq!(run.hashes().len(), 2, "0 and 1/4 hashed; 1/2 did not");
    assert_eq!(run.record().stopped, Some(half));
}

/// The engine in force, with `set_state` refusing (a checkpoint write that fails: a region out of
/// room, which no well-typed run reaches from its source).
struct FailingRestore<'a> {
    inner: Option<Box<dyn Hooks<'a> + 'a>>,
}

impl<'a> FailingRestore<'a> {
    fn inner(&mut self) -> &mut Box<dyn Hooks<'a> + 'a> {
        self.inner.as_mut().expect("an engine to wrap")
    }
}

impl<'a> Hooks<'a> for FailingRestore<'a> {
    fn clock(&mut self, build: &mut bench_eval::Program<'_>) -> Result<Val, Fault> {
        self.inner().clock(build)
    }
    fn init(&mut self, build: &mut bench_eval::Program<'_>) -> Result<(), Fault> {
        self.inner().init(build)
    }
    fn step(&mut self, build: &mut bench_eval::Program<'_>, ports: Vec<Val>) -> Result<Vec<Val>, Fault> {
        self.inner().step(build, ports)
    }
    fn text(&mut self, build: &mut bench_eval::Program<'_>) -> Result<Val, Fault> {
        self.inner().text(build)
    }
    fn hash(&self) -> Result<[u8; 32], String> {
        self.inner.as_ref().map_or(Err("no engine".to_string()), |i| i.hash())
    }
    fn state(&self) -> Option<Val> {
        self.inner.as_ref().and_then(|i| i.state())
    }
    fn set_state(&mut self, _state: Val) -> bool {
        false
    }
    fn set_param(&mut self, build: &mut bench_eval::Program<'_>, id: ParamId, value: Val) -> bool {
        self.inner().set_param(build, id, value)
    }
    fn counts(&self) -> Counts {
        self.inner.as_ref().map_or(Counts::default(), |i| i.counts())
    }
}

/// A checkpoint the engine cannot write back stops a rewind with N004 and says so, instead of
/// going on from the state it had (leaf `PbAbwX`).
#[test]
fn a_checkpoint_that_cannot_be_restored_fails_the_rewind() {
    let ck = check("main.bench", TICKS, &MemorySources::new());
    assert!(ck.ok());
    let mut run = Run::start(&ck, "b", RunOptions::default()).expect("starts");
    let at = |n, d| Seconds::new(n, d).expect("seconds");
    run.run_until(at(2, 1)).expect("runs");
    let inner = std::mem::replace(&mut run.cur.engine, Box::new(FailingRestore { inner: None }));
    run.cur.engine = Box::new(FailingRestore { inner: Some(inner) });
    let e = run.rewind(at(1, 1), Later::Drop).expect_err("the restore fails");
    assert_eq!(e.code, N004, "{e:?}");
    assert!(e.message.contains("checkpoint"), "{}", e.message);
}
