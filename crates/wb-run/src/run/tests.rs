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

/// With `Checkpoints` the hash is asked for at a checkpoint, not after each step: a state that does not encode stops
/// the run there, as it does after a step in a per-step run.
#[test]
fn a_state_hash_that_fails_at_a_checkpoint_stops_the_run_there() {
    let ck = check("main.bench", TICKS, &MemorySources::new());
    assert!(ck.ok());
    let at = |n, d| Seconds::new(n, d).expect("seconds");
    let options = RunOptions {
        hash_every: crate::log::HashEvery::Checkpoints,
        checkpoint_every: at(1, 2),
        ..RunOptions::default()
    };
    let mut run = Run::start(&ck, "b", options).expect("starts");
    run.run_until(at(1, 4)).expect("runs: the step at 1/4 is no checkpoint");
    let inner = std::mem::replace(&mut run.cur.engine, Box::new(FailingHash { inner: None }));
    run.cur.engine = Box::new(FailingHash { inner: Some(inner) });
    // 1/2 is a checkpoint (the last stood at 0): its seal asks for the hash of the step and fails
    let e = run.run_until(at(1, 1)).expect_err("the hash fails");
    assert_eq!((e.code, e.t), (N004, Some(at(1, 2))), "{e:?}");
    assert_eq!(
        run.hashes().len(),
        3,
        "the steps at 0, 1/4 and 1/2 ran; the hash is what failed"
    );
}

/// The engine in force, which loses its state in a step (a trap in compiled code does) and, when asked to write the
/// base state back, writes `wrong` instead.
struct LosesState<'a> {
    inner: Option<Box<dyn Hooks<'a> + 'a>>,
    lost: bool,
    wrong: Val,
}

impl<'a> LosesState<'a> {
    fn inner(&mut self) -> &mut Box<dyn Hooks<'a> + 'a> {
        self.inner.as_mut().expect("an engine to wrap")
    }
}

impl<'a> Hooks<'a> for LosesState<'a> {
    fn clock(&mut self, build: &mut bench_eval::Program<'_>) -> Result<Val, Fault> {
        self.inner().clock(build)
    }
    fn init(&mut self, build: &mut bench_eval::Program<'_>) -> Result<(), Fault> {
        self.inner().init(build)
    }
    fn step(&mut self, _build: &mut bench_eval::Program<'_>, _ports: Vec<Val>) -> Result<Vec<Val>, Fault> {
        self.lost = true;
        Err(Fault::Failed(Val::Int(0)))
    }
    fn text(&mut self, build: &mut bench_eval::Program<'_>) -> Result<Val, Fault> {
        self.inner().text(build)
    }
    fn hash(&self) -> Result<[u8; 32], String> {
        self.inner.as_ref().map_or(Err("no engine".to_string()), |i| i.hash())
    }
    fn state(&self) -> Option<Val> {
        match self.lost {
            true => None,
            false => self.inner.as_ref().and_then(|i| i.state()),
        }
    }
    fn set_state(&mut self, _state: Val) -> bool {
        self.lost = false;
        let wrong = self.wrong.clone();
        self.inner().set_state(wrong)
    }
    fn set_param(&mut self, build: &mut bench_eval::Program<'_>, id: ParamId, value: Val) -> bool {
        self.inner().set_param(build, id, value)
    }
    fn counts(&self) -> Counts {
        self.inner.as_ref().map_or(Counts::default(), |i| i.counts())
    }
}

/// Recovery holds the base it writes back to the base's hash when the run does not hash every step (a per-step run has
/// each step's hash to hold it to): a base that comes back as another state is N004, not a quiet wrong state.
#[test]
fn recovery_checks_its_base_when_the_run_hashes_only_at_checkpoints() {
    let ck = check("main.bench", TICKS, &MemorySources::new());
    assert!(ck.ok());
    let at = |n, d| Seconds::new(n, d).expect("seconds");
    for (hash_every, caught) in [
        (crate::log::HashEvery::Step, false),
        (crate::log::HashEvery::Checkpoints, true),
    ] {
        let options = RunOptions {
            hash_every,
            ..RunOptions::default()
        };
        let mut run = Run::start(&ck, "b", options).expect("starts");
        // the engine will write back the state of a run two steps on: not the base, init's
        let mut later = Run::start(&ck, "b", RunOptions::default()).expect("starts");
        later.run_until(at(1, 2)).expect("runs");
        let wrong = later.state();
        let inner = std::mem::replace(&mut run.cur.engine, Box::new(FailingHash { inner: None }));
        run.cur.engine = Box::new(LosesState {
            inner: Some(inner),
            lost: false,
            wrong,
        });
        let e = run.run_until(at(1, 1)).expect_err("the step faults");
        assert_eq!(
            e.message.contains("hashes differently"),
            caught,
            "{hash_every:?}: {}",
            e.message
        );
        assert_eq!(e.code, N004);
    }
}

/// The engine in force, which loses its state in a step and, once the state is written back, hashes it three times (the base
/// check and the two replayed steps) and then fails: the seal of the last good step at the stop.
struct SealFails<'a> {
    inner: Option<Box<dyn Hooks<'a> + 'a>>,
    lost: bool,
    steps: u32,
    since_set: std::cell::Cell<Option<u32>>,
}

impl<'a> Hooks<'a> for SealFails<'a> {
    fn clock(&mut self, build: &mut bench_eval::Program<'_>) -> Result<Val, Fault> {
        self.inner.as_mut().expect("an engine").clock(build)
    }
    fn init(&mut self, build: &mut bench_eval::Program<'_>) -> Result<(), Fault> {
        self.inner.as_mut().expect("an engine").init(build)
    }
    fn step(&mut self, build: &mut bench_eval::Program<'_>, ports: Vec<Val>) -> Result<Vec<Val>, Fault> {
        // the first two steps run (the one at 1/4 keeps no hash); the third loses the state
        self.steps += 1;
        if self.steps != 3 {
            return self.inner.as_mut().expect("an engine").step(build, ports);
        }
        self.lost = true;
        Err(Fault::Failed(Val::Int(0)))
    }
    fn text(&mut self, build: &mut bench_eval::Program<'_>) -> Result<Val, Fault> {
        self.inner.as_mut().expect("an engine").text(build)
    }
    fn hash(&self) -> Result<[u8; 32], String> {
        match self.since_set.get() {
            Some(n) if n >= 3 => Err("forced".to_string()),
            Some(n) => {
                self.since_set.set(Some(n + 1));
                self.inner.as_ref().expect("an engine").hash()
            }
            None => self.inner.as_ref().expect("an engine").hash(),
        }
    }
    fn state(&self) -> Option<Val> {
        match self.lost {
            true => None,
            false => self.inner.as_ref().and_then(|i| i.state()),
        }
    }
    fn set_state(&mut self, state: Val) -> bool {
        self.lost = false;
        self.since_set.set(Some(0));
        self.inner.as_mut().expect("an engine").set_state(state)
    }
    fn set_param(&mut self, build: &mut bench_eval::Program<'_>, id: ParamId, value: Val) -> bool {
        self.inner.as_mut().expect("an engine").set_param(build, id, value)
    }
    fn counts(&self) -> Counts {
        self.inner.as_ref().map_or(Counts::default(), |i| i.counts())
    }
}

/// A stop keeps the last good step's hash; when that hash cannot be made the stop says so (N004, the state does not
/// encode) instead of leaving the step unhashed for a record to drop.
#[test]
fn a_seal_that_fails_at_a_stop_is_the_stops_error() {
    let ck = check("main.bench", TICKS, &MemorySources::new());
    assert!(ck.ok());
    let options = RunOptions {
        hash_every: crate::log::HashEvery::Checkpoints,
        ..RunOptions::default()
    };
    let mut run = Run::start(&ck, "b", options).expect("starts");
    let inner = std::mem::replace(&mut run.cur.engine, Box::new(FailingHash { inner: None }));
    run.cur.engine = Box::new(SealFails {
        inner: Some(inner),
        lost: false,
        steps: 0,
        since_set: std::cell::Cell::new(None),
    });
    let e = run
        .run_until(Seconds::new(1, 1).expect("seconds"))
        .expect_err("the step faults");
    assert_eq!(e.code, N004, "{e:?}");
    assert!(e.message.contains("does not encode"), "{}", e.message);
}
