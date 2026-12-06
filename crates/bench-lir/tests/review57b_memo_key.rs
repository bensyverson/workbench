//! rev57b: what `InitMemo`'s key leaves out. The key is the budget alone, because the engine fixes
//! the program; `with_checked` is the one thing an engine can change after a call, and the trap an
//! initializer gives is named through it.

mod lir_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_lir::lower::LirEngine;
use bench_rt::{Budget, Engine};
use lir_common::*;
use run_common::*;

const SRC: &str = "bench 1\nfn heavy(n: int) -> int { var s = 0\nfor i in 0 ..< n { s += i }\nreturn s }\nlet K: int = heavy(50)\nfn main() -> int { return K }\n";

/// A deep recursion inside an initializer, under a depth budget far past what the native stack
/// holds: bench-eval and the IR interpreter that now runs the initializers must answer alike.
#[test]
fn a_deep_initializer_under_a_huge_depth_budget_agrees_with_bench_eval() {
    let src = "bench 1\nfn down(n: int) -> int { if n == 0 { return 0 }\nreturn down(n - 1) + 1 }\nlet R: int = down(60)\nfn main() -> int { return R }\n";
    let c = bench_check::check_source(src);
    assert!(c.ok());
    let p = lowered(&c, "main").expect("lowers");
    for depth in [50, 60, 61, 62, 100, 3_000_000, u32::MAX] {
        let b = Budget {
            steps: 1_000_000_000,
            depth,
            cells: 1_000_000_000,
        };
        let want = tree(&c, "main", Vec::new(), b);
        let got = lir_run(&c, &p, "main", Vec::new(), b).expect("compiled");
        assert!(
            agree_n(&want, &got),
            "depth {depth}: tree {}\n  lir  {}",
            account_n(&want),
            account_n(&got)
        );
    }
}

#[test]
fn an_init_trap_memoized_before_with_checked_is_named_after_it() {
    let c = bench_check::check_source(SRC);
    assert!(c.ok());
    let p = lowered(&c, "main").expect("lowers");
    let tiny = Budget {
        steps: 10,
        depth: 50,
        cells: 1000,
    };
    let want = tree(&c, "main", Vec::new(), tiny);
    assert!(account(&want).starts_with("trap"), "{}", account_n(&want));
    // A call before `with_checked` (the engine as the host first made it), then the same budget after.
    let e = LirEngine::new(&p, &["main"]).expect("compiles");
    let mut e = e;
    let _ = e.execute("main", Vec::new(), tiny);
    let mut e = e.with_checked(&c);
    let got = e.execute("main", Vec::new(), tiny);
    assert!(
        agree_n(&want, &got),
        "tree {}\n  lir  {}",
        account_n(&want),
        account_n(&got)
    );
}
