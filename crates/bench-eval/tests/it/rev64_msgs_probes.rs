//! Review probe for msgs63 (bfd32920): a `Path<T>` parameter passed on to a generic `Path<T>` place
//! runs, and carries the address it was given.

use bench_check::check_source;
use bench_eval::{Budget, Outcome, Program};

const TEXT: &str = "bench 1
record State { n: int }
pub builder Lens { gap: f64 in 0...5 = 1.0, count: int = 2, }
pub language Lens { fn init(p: Lens) -> State { return State(n: 0) } }
fn id<T>(t: Path<T>) -> Path<T> { return t }
fn mid(t: Path<f64>) -> Path<f64> { return id(t) }
fn addr(p: Lens) -> String {
  let t: Path<f64> = mid(p.gap)
  return \"{t}\"
}
pub let a = Lens().gap(2.0)
";

#[test]
fn a_path_passed_through_a_generic_function_keeps_its_address() {
    let c = check_source(TEXT);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::build(&c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    let a = p.program_value("a").cloned().unwrap();
    match p.call("addr", vec![a]) {
        Ok(Outcome::Value(v)) => assert_eq!(v.show().trim_matches('"'), "a.gap"),
        other => panic!("{other:?}"),
    }
}
