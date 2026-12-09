//! `HeldProgram` (issue AwBTjS): a Program that owns its `Checked`, so dropping it frees the `Checked`.

use bench_check::check_source;
use bench_eval::{Budget, CheckedRef, HeldProgram, Outcome, Program, Val};
use std::rc::Rc;

const SOURCE: &str = "bench 1
let base: int = 40
pub fn main(n: int) -> int { return base + n }
";

fn value(o: Result<Outcome, bench_eval::RunError>) -> Val {
    match o {
        Ok(Outcome::Value(v)) => v,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_held_program_runs_calls_and_keeps_its_state_between_them() {
    let held = HeldProgram::new(check_source(SOURCE), Budget::default()).expect("builds");
    assert_eq!(value(held.with(|p| p.call("main", vec![Val::Int(2)]))).show(), "42");
    assert_eq!(value(held.with(|p| p.call("main", vec![Val::Int(3)]))).show(), "43");
    assert!(held.checked().ok());
}

#[test]
fn dropping_the_last_holder_frees_the_checked() {
    let ck = Rc::new(check_source(SOURCE));
    let weak = Rc::downgrade(&ck);
    let held = HeldProgram::new(ck, Budget::default()).expect("builds");
    let second = HeldProgram::new(held.checked().clone(), Budget::default()).expect("builds");
    drop(held);
    assert!(weak.upgrade().is_some(), "the second holder still shares it");
    assert_eq!(value(second.with(|p| p.call("main", vec![Val::Int(0)]))).show(), "40");
    drop(second);
    assert!(weak.upgrade().is_none(), "no holder is left, so the Checked is freed");
}

#[test]
fn a_borrowed_checked_is_held_as_a_borrow() {
    let ck = check_source(SOURCE);
    let held = HeldProgram::new(&ck, Budget::default()).expect("builds");
    assert!(held.checked().same(&CheckedRef::Borrowed(&ck)));
    assert_eq!(value(held.with(|p| p.call("main", vec![Val::Int(1)]))).show(), "41");
}

#[test]
fn hold_takes_any_constructor_and_passes_on_what_it_gives() {
    let (held, programs) = HeldProgram::hold(check_source(SOURCE), |ck| {
        Program::build(ck, Budget::default()).map(|b| {
            let names = b.program.programs();
            (b.program, names)
        })
    })
    .expect("builds");
    assert!(programs.is_empty(), "the source declares no Program");
    assert_eq!(value(held.with(|p| p.call("main", vec![Val::Int(2)]))).show(), "42");
    let refused = HeldProgram::new(check_source("bench 1\nlet x: int = \"a\"\n"), Budget::default());
    assert!(refused.is_err(), "a text that does not check builds nothing");
}

/// `with_params`: a param the build's constants read takes the number given, so a constant computed
/// from it (and the calls reading it) show the played value, not the source's (`[param.slider]`).
#[test]
fn with_params_builds_the_constants_with_the_values_given() {
    let source = "bench 1\nlet gain = param(0.5, in: 0.0...2.0)\nlet doubled: f64 = gain.value * 2.0\npub fn main() -> f64 { return doubled }\n";
    let ck = check_source(source);
    let plain = HeldProgram::new(&ck, Budget::default()).expect("builds");
    assert_eq!(value(plain.with(|p| p.call("main", vec![]))).show(), "1");
    let gain = ck
        .const_order
        .iter()
        .copied()
        .find(|d| {
            ck.file(d.file)
                .parsed
                .file
                .decls
                .get(d.index as usize)
                .is_some_and(|decl| decl.head().name == "gain")
        })
        .expect("the gain let");
    let held = HeldProgram::with_params(&ck, Budget::default(), &[(gain, Val::F64(1.5))]).expect("builds");
    assert_eq!(value(held.with(|p| p.call("main", vec![]))).show(), "3");
}
