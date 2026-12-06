//! `<rng>.next()` advances the `Rng` it is called on (`[decide.rng]`): a step's `inout Rng` comes
//! back with the state its draws left, on the IR interpreter as on bench-eval, and two draws in
//! one call differ.

#[path = "package_common/mod.rs"]
mod package_common;

use bench_check::TyKind;
use bench_rt::Val;
use package_common::*;
use std::rc::Rc;

const SRC: &str = r#"
pub builder B { }
record State { a: f64 = 0.0, b: f64 = 0.0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B, rng: inout Rng) {
    st.a = rng.next()
    st.b = rng.next()
  }
}
pub let b = B()
"#;

#[test]
fn next_advances_the_rng_it_is_called_on() {
    let mut rig = Rig::source(SRC, &[]);
    let p = rig.p();
    let rng_ty = rig.param_ty("step", 2);
    let TyKind::Record(d) = rig.ck.types.kind(rng_ty) else {
        panic!("Rng is a record")
    };
    let rng = Val::Record(Rc::new(bench_rt::value::Rec {
        decl: *d,
        index: 0,
        fields: vec![Val::Int(2026)],
    }));
    let init = rig.run("init", vec![p.clone()]);
    let bench_rt::Outcome::Value(st) = init.outcome else {
        panic!("init")
    };
    // `run` compares the state and the `Rng` both engines give back.
    let r = rig.run("step", vec![st, p, rng]);
    let [Val::Record(st), Val::Record(after)] = r.inouts.as_slice() else {
        panic!("{:?}", r.inouts)
    };
    assert_ne!(format!("{:?}", after.fields[0]), "Int(2026)", "the Rng moved on");
    assert_ne!(
        format!("{:?}", st.fields[0]),
        format!("{:?}", st.fields[1]),
        "two draws differ"
    );
}
