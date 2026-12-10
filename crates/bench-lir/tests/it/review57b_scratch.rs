//! rev57b: the claims `Bridge::scratch`'s SAFETY note rests on, checked as facts of the lowered
//! program and the type (Miri is not installed here, so the argument is pinned structurally).

use bench_lir::bridge::Bridge;
use bench_lir::lir::{Callee, RT_PRIM, Stmt};
use std::collections::BTreeSet;

/// "A `Bridge` is `!Sync`": a type that is `Sync` makes the second impl ambiguous.
trait AmbiguousIfSync<A> {
    fn probe() {}
}
impl<T: ?Sized> AmbiguousIfSync<()> for T {}
impl<T: ?Sized + Sync> AmbiguousIfSync<u8> for T {}

#[test]
fn a_bridge_is_not_sync_so_the_scratch_has_one_thread() {
    bench_lir::lower::force_bridge(true);
    // Compiles only while `Bridge` is not `Sync`; the call is ambiguous (an error) otherwise.
    let _ = <Bridge as AmbiguousIfSync<_>>::probe;
}

/// What the result's `alloc` (the one thing `Bridge::run` calls back into the module for) can
/// reach: no function of it calls `rt_prim`, so it cannot re-enter `run` while the scratch is
/// borrowed.
#[test]
fn the_modules_alloc_never_reaches_rt_prim() {
    bench_lir::lower::force_bridge(true);
    let src = "bench 1\nfn f(s: String) -> String { return s.repeat(3) }\n";
    let c = bench_check::check_source(src);
    assert!(c.ok());
    let ir = bench_ir::lower(&c, &["f"]).expect("lowers");
    let lir = bench_lir::lower::lower(&ir, &["f"]).expect("compiles");
    assert!(!lir.prims.is_empty(), "the program bridges a primitive");
    let rt = lir.runtime.clone().expect("a runtime");
    let prim_import = |i: usize| lir.imports.get(i).is_some_and(|m| m.name == RT_PRIM);
    for (what, root) in [
        ("alloc", rt.alloc),
        ("free", rt.free),
        ("drop", rt.drop),
        ("alloc_raw", rt.alloc_raw),
    ] {
        let mut seen = BTreeSet::new();
        let mut todo = vec![root];
        while let Some(f) = todo.pop() {
            if !seen.insert(f.0) {
                continue;
            }
            let func = lir.func(f).expect("a function");
            for s in func.blocks.iter().flatten() {
                if let Stmt::Call { callee, .. } = s {
                    match callee {
                        Callee::Func(g) => todo.push(*g),
                        Callee::Import(i) => {
                            assert!(!prim_import(i.0 as usize), "{what} reaches rt_prim via {}", func.name)
                        }
                    }
                }
            }
        }
        assert!(!seen.is_empty());
    }
}
