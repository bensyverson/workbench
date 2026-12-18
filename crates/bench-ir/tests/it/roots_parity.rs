//! One case of the kit's `roots` package through the IR interpreter beside the tree walker,
//! the two agreeing to the bit (the package's own tests in bench-eval hold the numbers).

use crate::run_common;
use bench_rt::Budget;
use run_common::*;

#[test]
fn solve_quadratic_agrees_on_both_engines() {
    let src = "use roots { solveQuadratic, solveCubic }\nfn main() -> ([f64 max 2], [f64 max 3]) { return (solveQuadratic(1.0, -3.0, 2.0), solveCubic(1.0, -6.0, 11.0, -6.0)) }";
    let (tree, ir) = both(src, "main", Budget::default()).expect("lowers");
    assert!(agree(&tree, &ir), "tree {} vs ir {}", account(&tree), account(&ir));
}

#[test]
fn multiple_roots_and_extreme_scales_agree_on_both_engines() {
    // a cubic double root, a quartic with a near-double pair, and the overflow and tiny-root cases
    let src = "use roots { solveQuadratic, solveCubic, solveQuartic }
fn main() -> ([f64 max 3], [f64 max 4], [f64 max 2], [f64 max 2], [f64 max 3]) {
  return (solveCubic(1.0, -4.0, -11.0, -6.0),
    solveQuartic(1.0, 1000.0042, 4.2000056, 0.0056000024, 2.4e-06),
    solveQuadratic(1.0, -4e-12, 3e-24),
    solveQuadratic(1.0, 1e200, 1.0),
    solveCubic(1.0, 0.0, 0.0, -1e300))
}";
    let (tree, ir) = both(src, "main", Budget::default()).expect("lowers");
    assert!(agree(&tree, &ir), "tree {} vs ir {}", account(&tree), account(&ir));
}
