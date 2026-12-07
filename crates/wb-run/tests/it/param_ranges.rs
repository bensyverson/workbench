//! A param's declared range as `Run::params` reports it: read by `bench_eval::Program::param_call_bounds`, the one
//! reading of an `in:` range, so a form it takes here is a form the page's sliders take too.

use crate::common;
use wb_run::{Run, RunOptions};

const PARAMS: &str = r#"
let TOP: f64 = 120.0
let FLOOR: f64 = 3.0
let literal = param(1.0, in: 0.0...5.0)
let negated = param(0.0, in: -60.0...120.0)
let constant = param(5.0, in: 0.0...TOP)
let both = param(4.0, in: FLOOR...TOP)
let held = param(4.0, in: (2.0)...(9.0))
let negated_constant = param(4.0, in: -TOP...200.0)
pub builder B { x: int = 0 }
record State { v: f64 = 0.0 }
pub language B {
  fn init(p: B) -> State { return State() }
  fn step(st: inout State, p: B) { st.v = literal.value + negated.value + constant.value }
}
pub let b = B()
"#;

#[test]
fn each_form_of_an_in_range_reads_as_the_one_reading_of_it_does() {
    let ck = common::checked(PARAMS);
    let run = Run::start(ck, "b", RunOptions::default()).unwrap();
    let ranges: Vec<_> = run.params().iter().map(|p| (p.name.clone(), p.range)).collect();
    let said = |n: &str| ranges.iter().find(|(name, _)| name == n).map(|(_, r)| *r);
    assert_eq!(said("literal"), Some(Some((0.0, 5.0))));
    assert_eq!(said("negated"), Some(Some((-60.0, 120.0))), "a negated literal bound");
    assert_eq!(said("constant"), Some(Some((0.0, 120.0))), "a constant bound");
    assert_eq!(said("both"), Some(Some((3.0, 120.0))), "two constant bounds");
    assert_eq!(said("held"), Some(Some((2.0, 9.0))), "a parenthesized literal bound");
    // (reviewed 2026-12-06: this once pinned `Some(None)`, a param with no range, so write-back wrote any value
    // past the `in:` the text declares)
    assert_eq!(
        said("negated_constant"),
        Some(Some((-120.0, 200.0))),
        "a negated constant bound"
    );
}
