//! The memory a run needs at least (`bench_lir::footprint`), read off the lowering, held to what a
//! resident session on the interpreter really takes; and the region's small chunks, which let a
//! small Program fit a small device (project/2026-12-10-esp32-c3-spike-findings.md: the 64 KB chunk
//! made every allocating run need 131,296 bytes of an ESP32-C3's 155,648).

use crate::run_common::{checked, lowered};
use bench_lir::footprint::footprint;
use bench_lir::interp::NoImports;
use bench_lir::region::{DATA_BASE, MIN_CHUNK};
use bench_lir::{LirSession, Machine};
use bench_rt::Budget;
use std::rc::Rc;

/// A Program whose hooks allocate nothing: its state is two integers.
const IDLE: &str = "record State { n: int, m: int }\n\
pub builder Idle { x: int = 1 }\n\
pub language Idle {\n\
  fn init(p: Idle) -> State { return State(n: 0, m: p.x) }\n\
  fn step(st: inout State, p: Idle) { st.n = st.n +% p.x }\n\
}\n\
pub let idle = Idle()\n";

/// A sensor logger: samples on a timer, keeps a bounded list of readings, labels them with text.
const LOGGER: &str = "record State { n: int, readings: [f64], label: String }\n\
pub builder Logger { every: int in 1...10 = 1 }\n\
pub language Logger {\n\
  fn init(p: Logger) -> State { return State(n: 0, readings: [f64](), label: \"sensor\") }\n\
  fn step(st: inout State, p: Logger) {\n\
    st.n = st.n +% p.every\n\
    if st.readings.count < 64 { st.readings.push(f64(st.n) * 0.5) }\n\
  }\n\
}\n\
pub let logger = Logger()\n";

const HOOKS: [&str; 2] = ["init", "step"];

fn session_after_steps(src: &str, name: &str, steps: usize) -> (u64, bench_lir::footprint::Footprint) {
    let c = checked(src);
    let ir = bench_ir::lower_program(&c, name, &HOOKS).expect("the hooks lower");
    let lir = bench_lir::lower::lower(&ir, &HOOKS).expect("the LIR lowers");
    let fp = footprint(&ir, &lir, &HOOKS).expect("a footprint");
    let mut s = LirSession::open(Rc::new(ir), &HOOKS).unwrap_or_else(|e| panic!("opens: {e}"));
    assert!(s.call("init", vec![], Budget::default(), Some(&c)).result.is_ok());
    for _ in 0..steps {
        assert!(s.call("step", vec![], Budget::default(), Some(&c)).result.is_ok());
    }
    (u64::from(s.memory_len()), fp)
}

#[test]
fn a_program_whose_hooks_allocate_nothing_needs_what_its_session_holds_once_open() {
    // its value holds its name (a `String`), so opening allocates once even here
    let (held, fp) = session_after_steps(IDLE, "idle", 10);
    assert_eq!(fp.run_block, DATA_BASE);
    assert_eq!(fp.heap, MIN_CHUNK, "{fp:?}");
    assert_eq!(fp.total(), held, "{fp:?}");
    // a few kilobytes, not two desktop chunks
    assert!(fp.total() <= 10 << 10, "{fp:?}");
}

#[test]
fn a_program_that_allocates_needs_its_footprint_and_more_as_its_list_grows() {
    let (held, fp) = session_after_steps(LOGGER, "logger", 2);
    assert!(fp.constants > 0, "the label is a constant: {fp:?}");
    assert_eq!(fp.total(), held, "{fp:?}");
    assert!(fp.total() <= 16 << 10, "{fp:?}");
    // 64 readings of 8 bytes outgrow the first chunk's room: the run takes more, never less
    let (grown, _) = session_after_steps(LOGGER, "logger", 200);
    assert!(grown >= held, "{grown} < {held}");
}

#[test]
fn a_function_that_builds_a_small_list_runs_in_16_kb() {
    let c =
        checked("fn main() -> int {\n  var xs = [int]()\n  for i in 0 ..< 100 { xs.push(i) }\n  return xs.count\n}\n");
    let ir = lowered(&c, "main").expect("lowers");
    let lir = bench_lir::lower::lower(&ir, &["main"]).expect("the LIR lowers");
    let f = lir.find_func("main#0").expect("main");
    let r = Machine::new(&lir)
        .with_memory_limit(16 << 10)
        .run(f, &[], Budget::default(), &mut NoImports);
    assert!(r.result.is_ok(), "{:?}", r.result);
}
