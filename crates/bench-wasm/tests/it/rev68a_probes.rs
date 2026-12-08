//! rev68a: probes of the shape cache (883d5323).

use crate::cache_shape::Plain;
use bench_rt::{Budget, RunError};
use bench_wasm::engine::Compiler;
use std::cell::Cell;
use std::rc::Rc;

fn compiler() -> Compiler {
    Compiler::new(Box::new(Plain {
        mem: vec![0; 1 << 20],
        next: 64,
        block: 0,
        trap: Rc::new(Cell::new((0, 0))),
        instantiated: Rc::new(Cell::new(0)),
    }))
}

fn run(k: &mut Compiler, src: &str) -> Result<bench_rt::Outcome, RunError> {
    let c = bench_check::check_source(src);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let ir = bench_ir::lower(&c, &["pick"]).expect("lowers");
    k.run(&c, &ir, "pick", vec![bench_rt::Val::Int(0)], Budget::default())
        .execution
        .result
}

/// The initializers of constants the entry never reads are not in a shape, yet the module's
/// initializer memo (per budget) answers for them: two programs that differ only in such a
/// constant share a module and so share what the initializers gave the first.
#[test]
fn an_unread_constants_initializer_is_not_stale_on_a_hit() {
    let entry = "bench 1\nfn pick(i: int) -> int {\n  return i\n}\n";
    let ok = format!("{entry}fn zero() -> int {{ return 1 }}\nlet junk: int = 1 / zero()\n");
    let bad = format!("{entry}fn zero() -> int {{ return 0 }}\nlet junk: int = 1 / zero()\n");
    let mut k = compiler();
    let a = run(&mut k, &ok);
    let b = run(&mut k, &bad);
    assert_eq!(k.stats().hits, 1, "the two share a module");
    // The tree walker refuses `bad` with a division by zero in `junk`'s initializer.
    assert!(
        matches!(&a, Err(RunError::Internal(_))),
        "A ran (the stub traps in code): {a:?}"
    );
    assert!(
        matches!(&b, Err(RunError::Trap(t)) if t.function == "junk"),
        "B's trapping constant was skipped: {b:?}"
    );
}
