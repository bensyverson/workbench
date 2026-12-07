//! A param's range as a typed fact (`Program::param_range`): read from the `in:` argument of the
//! `param(…)` call the address names, never from the text around it, so a comment or a constant bound
//! changes nothing. The Grip and the render check both read it.

use bench_check::{Checked, check_source};
use bench_eval::{Budget, Program, WriteRefusal};

const LENS: &str = "name Op
record State { n: int }
pub builder Lens {
  title: String,
  gap: f64 in 0...5 = 1.0,
  speed: Param<f64>,
  counts: [Param<int>],
  ps: [Param<f64>],
}
pub language Lens {
  fn init(p: Lens) -> State { return State(n: 0) }
  fn text(st: State, p: Lens) -> String { return p.title }
}
";

fn range(program: &str, address: &str) -> Result<Option<(f64, f64)>, WriteRefusal> {
    let text = format!("bench 1\n{LENS}{program}");
    let c: Checked = check_source(&text);
    assert!(c.ok(), "{:?}", c.diagnostics);
    let mut p = Program::build(&c, Budget::default())
        .unwrap_or_else(|e| panic!("{e:?}"))
        .program;
    p.param_range(address)
}

#[test]
fn an_inline_params_in_literals_are_its_range() {
    let p = "pub let a = Lens().title(\"a\").speed(param(1.0, in: 0...2)).counts(param(3, in: 1...8))\n";
    assert_eq!(range(p, "a.speed.value"), Ok(Some((0.0, 2.0))));
    assert_eq!(range(p, "a.counts[0].value"), Ok(Some((1.0, 8.0))));
}

#[test]
fn a_comment_or_a_string_that_looks_like_a_range_is_not_one() {
    let p = "pub let a = Lens().title(\"in: 5...6\").speed(param(1.0, // in: 5...6\n in: -1.5...2.5))\n";
    assert_eq!(range(p, "a.speed.value"), Ok(Some((-1.5, 2.5))));
}

#[test]
fn a_bound_that_is_a_constant_is_read_from_the_built_program() {
    let p = "let top: f64 = 4.0\npub let a = Lens().title(\"a\").speed(param(1.0, in: 0.0...top))\n";
    assert_eq!(range(p, "a.speed.value"), Ok(Some((0.0, 4.0))));
}

#[test]
fn a_param_held_by_a_top_level_let_has_the_lets_range() {
    let p = "let s = param(1.0, in: 0.25...2.0)\npub let a = Lens().title(\"a\").speed(s)\n";
    assert_eq!(range(p, "a.speed.value"), Ok(Some((0.25, 2.0))));
}

#[test]
fn a_list_item_param_has_its_own_range() {
    let p = "pub let a = Lens().title(\"a\").speed(param(1.0, in: 0...2)).ps(param(1.0, in: 0...2)).ps(param(0.5, in: -1...1))\n";
    assert_eq!(range(p, "a.ps[1].value"), Ok(Some((-1.0, 1.0))));
}

#[test]
fn what_is_no_param_has_no_range_and_a_missing_place_is_refused() {
    let p = "pub let a = Lens().title(\"a\").gap(1.5).speed(param(1.0, in: 0...2))\n";
    assert_eq!(
        range(p, "a.gap"),
        Ok(None),
        "a plain field's range is the type's, not a param's"
    );
    assert_eq!(range(p, "a.nowhere.value"), Err(WriteRefusal::NoPlace));
}
