//! rev57b: values the host shares (one `Rc` in several argument slots) written by the codec's
//! identity-sharing, then changed by the program: a change through one reference must not show
//! through another, and the compiled run must agree with bench-eval and free every block.

mod lir_common;
#[path = "../../bench-ir/tests/run_common/mod.rs"]
mod run_common;

use bench_rt::{Budget, Engine, Val};
use lir_common::*;
use run_common::*;

fn budget() -> Budget {
    Budget {
        steps: 1_000_000,
        depth: 60,
        cells: 1_000_000,
    }
}

fn agree_on(src: &str, entry: &str, args: impl Fn() -> Vec<Val>) {
    let c = bench_check::check_source(&format!("bench 1\n{src}\n"));
    assert!(c.ok(), "{src}");
    let p = lowered(&c, entry).expect("lowers");
    let t = tree(&c, entry, args(), budget());
    let r = lir_run(&c, &p, entry, args(), budget()).expect("compiled");
    assert!(agree_n(&t, &r), "tree {}\n  lir  {}", account_n(&t), account_n(&r));
    // The same engine again (the sharing is per write, not per engine).
    let mut e = bench_lir::lower::LirEngine::new(&p, &[entry]).unwrap().with_checked(&c);
    for _ in 0..2 {
        let r = e.execute(entry, args(), budget());
        assert!(
            agree_n(&t, &r),
            "repeat: tree {}\n  lir  {}",
            account_n(&t),
            account_n(&r)
        );
        assert_eq!(e.live_blocks(), Some(0));
    }
}

#[test]
fn a_list_shared_by_two_arguments_is_copied_on_write() {
    let src = "fn main(a: [int], b: [int]) -> int { var x = a\nx[0] = 99\nreturn b[0] * 1000 + x[0] + a[0] * 100000 }";
    agree_on(src, "main", || {
        let xs = Val::list(vec![Val::Int(1), Val::Int(2)]);
        vec![xs.clone(), xs]
    });
}

#[test]
fn a_list_of_one_shared_list_is_copied_on_write_per_element() {
    let src = "fn main(a: [[int]]) -> int { var x = a\nx[0][0] = 99\nreturn a[1][0] * 1000 + x[0][0] + x[1][0] * 100000 + a[0][0] * 10000000 }";
    agree_on(src, "main", || {
        let inner = Val::list(vec![Val::Int(1), Val::Int(2)]);
        vec![Val::list(vec![inner.clone(), inner.clone(), inner])]
    });
}

#[test]
fn a_string_shared_by_two_arguments_survives_appending_to_one() {
    let src = "fn main(a: String, b: String) -> String { var x = a\nx += \"!\"\nreturn x + b + a }";
    agree_on(src, "main", || {
        let s = Val::str("hey");
        vec![s.clone(), s]
    });
}
