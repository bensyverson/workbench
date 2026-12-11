//! A resident session whose host writes do not fit the memory limit: the allocation is the host's,
//! made before any Bench operation, so the `memory` trap is reported at the hook's declaration.

use bench_lir::session::CallError;
use bench_rt::{Budget, RunError, TrapKind, Val};
use bench_wasmi::Limits;
use std::rc::Rc;

const SRC: &str = "bench 1
record State { n: int }
pub builder B { k: int = 1 }
pub language B {
  fn init(p: B) -> State { return State(n: 0) }
  fn step(st: inout State, p: B, name: String) { st.n += name.chars.count }
}
pub let b = B()
";

/// The error of a `step` whose `name` is far past the memory limit, after `first` good steps.
fn too_big_a_port(first: usize) -> (CallError, usize) {
    let c = bench_check::check_source(SRC);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let eval = bench_eval::Program::new(&c, Budget::default()).expect("builds");
    let hooks = ["init", "step"];
    let ir = Rc::new(bench_ir::lower_program_with(&c, "b", &hooks, &eval).expect("lowers"));
    let mut k = bench_wasmi::compiler_with(Limits {
        memory_bytes: 2 << 20,
        ..Limits::default()
    });
    let budget = Budget::default();
    let id = k
        .session_open(ir, &hooks, budget.depth)
        .unwrap_or_else(|why| panic!("{why}"));
    assert!(k.session_call(id, "init", vec![], budget, Some(&c)).result.is_ok());
    for _ in 0..first {
        let ran = k.session_call(id, "step", vec![Val::str("ab")], budget, Some(&c));
        assert!(ran.result.is_ok(), "{:?}", ran.result.err());
    }
    let huge = "x".repeat(4 << 20);
    let ran = k.session_call(id, "step", vec![Val::str(&huge)], budget, Some(&c));
    let at = SRC.find("fn step").expect("the hook");
    (ran.result.expect_err("the port does not fit"), at)
}

#[test]
fn a_port_the_host_cannot_write_traps_memory_at_the_hook() {
    // On the first step no operation has set a site; after one, the last site is an earlier step's.
    for first in [0, 2] {
        let (err, at) = too_big_a_port(first);
        let CallError::Run(RunError::Trap(t)) = err else {
            panic!("after {first} steps: {err:?}");
        };
        assert_eq!(
            (t.kind, t.span.start, t.function.as_str()),
            (TrapKind::Memory, at, "step"),
            "after {first} steps"
        );
    }
}
