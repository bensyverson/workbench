//! Live params on the IR interpreter (`[param.id]`): a top-level `<param>.value` read and a Param
//! held in a field, a local, an argument or a result read what the host's `set_param` last set, as
//! bench-eval does; constants computed from a param keep its build-time value.

use crate::live_params_common;
use live_params_common::*;

fn ir_engine<'p>(c: &'p bench_check::Checked, p: &'p bench_ir::Program) -> bench_ir::interp::Interp<'p> {
    bench_ir::interp::Interp::new(p).unwrap().with_checked(c)
}

#[test]
fn every_read_of_a_param_sees_the_value_set_on_the_ir() {
    let c = checked(SRC);
    let p = bench_ir::lower(&c, ENTRIES).unwrap();
    assert!(bench_ir::verify(&p).is_empty(), "{:?}", bench_ir::verify(&p));
    for (entry, before, after) in EXPECTED {
        let mut e = ir_engine(&c, &p);
        assert_eq!(value(&mut e, entry, args(&c, entry)), *before, "{entry} before a set");
        set_all(&c, &mut e);
        assert_eq!(value(&mut e, entry, args(&c, entry)), *after, "{entry} after a set");
    }
}

#[test]
fn the_ir_agrees_with_bench_eval_after_a_set() {
    let c = checked(SRC);
    let p = bench_ir::lower(&c, ENTRIES).unwrap();
    for entry in ENTRIES {
        let mut tree = bench_eval::Program::new(&c, bench_rt::Budget::default()).unwrap();
        let mut ir = ir_engine(&c, &p);
        set_all(&c, &mut tree);
        set_all(&c, &mut ir);
        let a = run(&mut tree, entry, args(&c, entry));
        let b = run(&mut ir, entry, args(&c, entry));
        assert_eq!(a, b, "{entry}");
    }
}

#[test]
fn a_param_set_on_the_ir_refuses_a_value_of_another_kind() {
    let c = checked(SRC);
    let p = bench_ir::lower(&c, ENTRIES).unwrap();
    let mut e = ir_engine(&c, &p);
    let f = param_record(&c, 1, bench_rt::Val::F64(0.25));
    assert!(
        !bench_rt::Engine::set_param(&mut e, pid(&c, "boost"), f),
        "an f64 param record for an int param"
    );
    assert!(
        !bench_rt::Engine::set_param(&mut e, pid(&c, "cfg"), bench_rt::Val::Int(3)),
        "not a param"
    );
    assert_eq!(value(&mut e, "top", Vec::new()), "10", "nothing changed");
}

#[test]
fn a_constant_computed_from_a_params_value_keeps_its_build_value() {
    let c = checked(SRC);
    let p = bench_ir::lower(&c, ENTRIES).unwrap();
    let mut e = ir_engine(&c, &p);
    set_all(&c, &mut e);
    assert_eq!(value(&mut e, "built", Vec::new()), "11");
}
