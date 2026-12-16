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
    fn set_builder(&mut self, p: &Val) -> bool {
        self.inner().set_builder(p)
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

/// A Program whose state holds a `Bytes` of a size a test can count, one byte written each step:
/// every checkpoint holds a fresh copy of the whole thing, so an unthinned run's memory grows one
/// state per checkpoint (leaf `kYkKWX`).
const BIG: &str = r#"bench 1
pub builder B { }
let boost = param(10, in: 0...100)
record State { n: int = 0, data: Bytes = Bytes(count: 0) }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State(n: 0, data: Bytes(List(4096, (i) => u8(i % 251)))) }
  fn step(st: inout State, p: B) {
    st.n += 1
    st.data[0] = u8(st.n)
  }
}
pub let b = B()
"#;

/// Checkpoints thin to a byte budget by decimation, spread over the whole run: the start's and the
/// newest stay, no stretch of the timeline is left without a checkpoint within a bounded replay,
/// and the input log is kept through the thinning (leaf `kYkKWX`).
#[test]
fn checkpoints_thin_spread_over_the_whole_run() {
    let ck = check("main.bench", BIG, &MemorySources::new());
    assert!(ck.ok(), "the program checks: {:?}", ck.diagnostics);
    let at = |n, d| Seconds::new(n, d).expect("seconds");
    let options = RunOptions {
        checkpoint_every: Seconds::ZERO,
        ..RunOptions::default()
    };
    let mut straight = Run::start(&ck, "b", options).expect("starts");
    straight.run_until(at(10, 1)).expect("runs");
    assert_eq!(
        straight.checkpoints().len(),
        42,
        "a checkpoint at the start and at each of the 41 instants 0 to 10"
    );
    // a run thinned to room for four checkpoints: the kept ones must spread over the whole run,
    // not pile up in a recent window (a rewind to any instant then replays a bounded stretch)
    let mut thinned = Run::start(&ck, "b", options).expect("starts");
    let one = super::timeline::state_bytes(&straight.state());
    assert!(one >= 4096, "a state's size counts its Bytes: {one}");
    thinned.checkpoint_budget = 4 * one;
    thinned.run_until(at(10, 1)).expect("runs");
    let cps = thinned.checkpoints();
    assert_eq!(cps.first(), Some(&None), "the start's checkpoint stays");
    assert_eq!(cps.last(), Some(&Some(at(10, 1))), "the newest stays");
    assert!(
        cps.len() <= 8,
        "room for about four, with slack between thinnings: {cps:?}"
    );
    // no gap wider than twice the room the budget holds plus one interval (first-fit keeps the
    // first checkpoint past each spacing, so a sparse past's own gaps carry over); the start's
    // checkpoint stands at 0
    let times: Vec<Seconds> = cps.iter().map(|c| c.unwrap_or(Seconds::ZERO)).collect();
    let mut worst = Seconds::ZERO;
    for w in times.iter().zip(times.iter().skip(1)) {
        let gap = w.1.minus(*w.0).expect("later");
        worst = worst.max(gap);
    }
    let bound = Seconds::new(21, 4).expect("seconds");
    assert!(worst <= bound, "the widest gap is {worst:?} of play, over {bound:?}");
    assert_eq!(
        thinned.log().inputs,
        straight.log().inputs,
        "thinning drops checkpoints, never the log"
    );
}

/// A thinned run is the unthinned run: a rewind into the thinned-out past replays from what stays
/// and lands on the same state and the same hashes (leaf `kYkKWX`).
#[test]
fn a_thinned_run_rewinds_to_the_same_state_and_hashes() {
    let ck = check("main.bench", BIG, &MemorySources::new());
    assert!(ck.ok(), "the program checks: {:?}", ck.diagnostics);
    let at = |n, d| Seconds::new(n, d).expect("seconds");
    let options = RunOptions {
        checkpoint_every: Seconds::ZERO,
        ..RunOptions::default()
    };
    // an unthinned run: a checkpoint at every instant, and room to spare in the budget
    let mut straight = Run::start(&ck, "b", options).expect("starts");
    straight
        .input(Input::param(at(1, 1), "boost", wb_base::Value::Number(50.0)))
        .expect("logs");
    straight.run_until(at(2, 1)).expect("runs");
    // a run thinned to room for one and a half checkpoints
    let mut thinned = Run::start(&ck, "b", options).expect("starts");
    let one = super::timeline::state_bytes(&straight.state());
    thinned.checkpoint_budget = one + one / 2;
    thinned
        .input(Input::param(at(1, 1), "boost", wb_base::Value::Number(50.0)))
        .expect("logs");
    thinned.run_until(at(2, 1)).expect("runs");
    let thinned_cps = thinned.checkpoints();
    assert!(
        thinned_cps.len() < straight.checkpoints().len(),
        "the run really thinned: {thinned_cps:?}"
    );
    // a rewind into the thinned-out past replays from what stays and lands on the same state
    thinned.rewind(at(1, 1), Later::Drop).expect("rewinds");
    thinned.run_until(at(2, 1)).expect("runs");
    let hashes = |run: &Run| run.hashes().iter().map(|h| (h.t, h.hash)).collect::<Vec<_>>();
    assert_eq!(hashes(&thinned), hashes(&straight), "every step hashes as before");
    assert_eq!(thinned.state_json(), straight.state_json());
}

/// Checkpoints of a state whose big `Bytes` never changes share it: the budget counts what the
/// checkpoints hold between them, not one state per checkpoint, so the history is kept (leaf
/// `kYkKWX`: the over-count threw history away to save no memory).
#[test]
fn checkpoints_of_a_shared_state_thin_on_what_they_add() {
    const STILL: &str = r#"bench 1
pub builder B { }
record State { n: int = 0, data: Bytes = Bytes(count: 0) }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State(n: 0, data: Bytes(List(65536, (i) => u8(i % 251)))) }
  fn step(st: inout State, p: B) { st.n += 1 }
}
pub let b = B()
"#;
    let ck = check("main.bench", STILL, &MemorySources::new());
    assert!(ck.ok(), "the program checks: {:?}", ck.diagnostics);
    let at = |n, d| Seconds::new(n, d).expect("seconds");
    let options = RunOptions {
        checkpoint_every: Seconds::ZERO,
        ..RunOptions::default()
    };
    let mut run = Run::start(&ck, "b", options).expect("starts");
    let one = super::timeline::state_bytes(&run.state());
    assert!(one >= 65536, "a state's size counts its Bytes: {one}");
    // room for two whole states, but the checkpoints share the Bytes between them
    run.checkpoint_budget = 2 * one;
    run.run_until(at(10, 1)).expect("runs");
    assert_eq!(
        run.checkpoints().len(),
        42,
        "what the checkpoints add together is far under the budget: none is dropped"
    );
    // and a rewind lands on the state an unthinned run would have
    let mut straight = Run::start(&ck, "b", options).expect("starts");
    straight.run_until(at(10, 1)).expect("runs");
    run.rewind(at(1, 1), Later::Drop).expect("rewinds");
    run.run_until(at(10, 1)).expect("runs");
    let hashes = |run: &Run| run.hashes().iter().map(|h| (h.t, h.hash)).collect::<Vec<_>>();
    assert_eq!(hashes(&run), hashes(&straight));
    assert_eq!(run.state_json(), straight.state_json());
}

/// Counting shared data once holds past the first decimation: a big `Bytes` that never changes
/// counts once between the checkpoints, and the kept ones stay at the spacing the budget's room
/// allows — not thinned to the floor with a gap of the whole run (leaf `kYkKWX`: the decimation
/// re-measured what it kept as the plain sum of full states, so the first thinning threw almost
/// every checkpoint away and every instant re-walked the rest).
#[test]
fn shared_data_still_counts_once_after_the_first_decimation() {
    const SHARED: &str = r#"bench 1
pub builder B { }
record State { n: int = 0, data: Bytes = Bytes(count: 0), hist: [int] = [0] }
pub language B {
  fn clock(p: B) -> Clock { return .tick(seconds: 0.25) }
  fn init(p: B) -> State { return State(n: 0, data: Bytes(List(1048576, (i) => u8(i % 251))), hist: [0]) }
  fn step(st: inout State, p: B) {
    st.n += 1
    st.hist = List(100, (i) => i * st.n)
  }
}
pub let b = B()
"#;
    let ck = check("main.bench", SHARED, &MemorySources::new());
    assert!(ck.ok(), "the program checks: {:?}", ck.diagnostics);
    let at = |n, d| Seconds::new(n, d).expect("seconds");
    let options = RunOptions {
        checkpoint_every: Seconds::ZERO,
        ..RunOptions::default()
    };
    let mut run = Run::start(&ck, "b", options).expect("starts");
    let one = super::timeline::state_bytes(&run.state());
    assert!(one >= 1 << 20, "a state's size counts its Bytes: {one}");
    // room for the shared Bytes and half a MiB of what the checkpoints add: the union passes it
    // about 300 checkpoints in (around 75 s of play), and the run goes well past that
    run.checkpoint_budget = one + one / 2;
    run.run_until(at(120, 1)).expect("runs");
    let cps = run.checkpoints();
    assert!(
        cps.len() >= 100,
        "the budget's room past the shared Bytes is hundreds of checkpoints, not the floor: {}",
        cps.len()
    );
    let times: Vec<Seconds> = cps.iter().map(|c| c.unwrap_or(Seconds::ZERO)).collect();
    let mut worst = Seconds::ZERO;
    for w in times.iter().zip(times.iter().skip(1)) {
        let gap = w.1.minus(*w.0).expect("later");
        worst = worst.max(gap);
    }
    assert!(
        worst <= Seconds::new(1, 1).expect("seconds"),
        "the widest gap is {worst:?} of play: the decimation must spread the kept ones over \nthe run, not leave one stretch of it"
    );
}

/// A state's size counts a list's elements once: the container charges its node, the elements
/// charge themselves (the first count charged a list's scalars twice, leaf `kYkKWX`).
#[test]
fn a_states_size_counts_list_elements_once() {
    let xs: Vec<Val> = (0..1000).map(Val::Int).collect();
    let v = Val::List(Rc::new(xs));
    let n = super::timeline::state_bytes(&v);
    assert!(
        n < 1000 * std::mem::size_of::<Val>() + 256,
        "1000 ints cost their buffer and their node, not twice the buffer: {n}"
    );
    let b = Val::Bytes(Rc::new(vec![7u8; 4096]));
    assert!(
        super::timeline::state_bytes(&b) >= 4096,
        "Bytes are counted as their bytes"
    );
}

/// A `checkpoint_every` past what `Seconds` can add keeps no checkpoint after the one at the last
/// instant: the next instant of such an interval is past the end of time, not due at every instant
/// (leaf `kYkKWX`: an interval that overflows read as "due" checked point at every instant).
#[test]
fn a_checkpoint_interval_past_time_keeps_only_the_checkpoints_it_reaches() {
    const DEMAND: &str = r#"bench 1
pub builder B { }
record Poke { n: int }
record State { n: int = 0 }
pub language B {
  fn clock(p: B) -> Clock { return .demand }
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, poke: [Poke max 4]) { for k in poke { st.n += k.n } }
}
pub let b = B()
"#;
    let ck = check("main.bench", DEMAND, &MemorySources::new());
    assert!(ck.ok(), "the program checks: {:?}", ck.diagnostics);
    let at = |n, d| Seconds::new(n, d).expect("seconds");
    let mut run = Run::start(
        &ck,
        "b",
        RunOptions {
            checkpoint_every: Seconds::new(i64::MAX, 1).expect("seconds"),
            ..RunOptions::default()
        },
    )
    .expect("starts");
    for n in [5, 7, 9] {
        run.input(Input::event(
            at(n, 1),
            "poke",
            wb_base::parse(r#"{"n": 1}"#).expect("json"),
        ))
        .expect("logs");
        run.run_until(at(n, 1)).expect("runs");
    }
    assert_eq!(
        run.checkpoints(),
        vec![None, Some(at(5, 1))],
        "the start's and the first instant's; the interval's next instant is past time"
    );
}

/// A budget under one checkpoint keeps the start's and the newest anyway: a rewind can always
/// reach some state to replay from (leaf `kYkKWX`).
#[test]
fn a_budget_under_one_checkpoint_keeps_the_start_and_the_newest() {
    let ck = check("main.bench", BIG, &MemorySources::new());
    assert!(ck.ok(), "the program checks: {:?}", ck.diagnostics);
    let at = |n, d| Seconds::new(n, d).expect("seconds");
    let mut run = Run::start(
        &ck,
        "b",
        RunOptions {
            checkpoint_every: Seconds::ZERO,
            ..RunOptions::default()
        },
    )
    .expect("starts");
    run.checkpoint_budget = 1;
    run.run_until(at(1, 1)).expect("runs");
    assert_eq!(run.checkpoints(), vec![None, Some(at(1, 1))]);
    // a rewind to 1/4 lands on the start's checkpoint (the middles are gone) and replays the run to 1/4
    run.rewind(at(1, 4), Later::Drop).expect("rewinds");
    assert_eq!(
        run.state_json().get("n"),
        Some(&wb_base::Value::Number(2.0)),
        "the replay steps at 0 and 1/4, from the start's checkpoint"
    );
}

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
    fn set_builder(&mut self, p: &Val) -> bool {
        self.inner().set_builder(p)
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
    fn set_builder(&mut self, p: &Val) -> bool {
        self.inner().set_builder(p)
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
    fn set_builder(&mut self, p: &Val) -> bool {
        self.inner.as_mut().expect("an engine").set_builder(p)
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

/// A trap's stop names the source line its span sits at (`TrapAt` and the message, q93trap); a trap
/// whose span is past the text it was checked from names no line, and reads as it always did.
#[test]
fn a_trap_names_its_source_line_and_a_placeless_one_reads_as_before() {
    let ck = check("main.bench", TICKS, &MemorySources::new());
    assert!(ck.ok());
    let off = TICKS.find("st.n += 1").expect("the marker");
    let at_off = bench_check::FileId(0);
    let inside = eval_error(
        &ck,
        EvalError::Trap(Trap::new(
            bench_rt::TrapKind::Index,
            at_off,
            wb_base::Span::new(off, off + 4),
        )),
        None,
        "`step`",
    );
    assert_eq!(inside.code, N015);
    let line_start = TICKS[..off].rfind('\n').map_or(0, |i| i + 1);
    assert_eq!(
        inside.at,
        Some(TrapAt {
            path: "main.bench".into(),
            line: 7,
            column: (off - line_start) as u32 + 1
        }),
        "{inside:?}"
    );
    assert!(
        inside
            .message
            .ends_with(&format!(" at {}", inside.at.as_ref().unwrap().text())),
        "{}",
        inside.message
    );
    let past = eval_error(
        &ck,
        EvalError::Trap(Trap::new(
            bench_rt::TrapKind::Index,
            at_off,
            wb_base::Span::new(usize::MAX, usize::MAX),
        )),
        None,
        "`step`",
    );
    assert_eq!(past.at, None, "{past:?}");
    assert_eq!(
        past.message, "`step` trapped: index (an index is out of range)",
        "{}",
        past.message
    );
}
