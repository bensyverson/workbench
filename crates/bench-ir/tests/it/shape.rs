//! A program's shape (`print_shape`): the compiled engine's cache key. A param's literal edited
//! (its build-time value changed, every later span moved) leaves the shape of entries that read
//! the param only through its table alone; a constant computed from the param, or a change to a
//! function the entries reach, changes it; a change the entries cannot reach does not.

use crate::live_params_common::{SRC, checked};
use bench_ir::{Program, print_shape};

fn ir(src: &str, entries: &[&str]) -> Program {
    let c = checked(src);
    let p = bench_ir::lower(&c, entries).unwrap();
    assert!(bench_ir::verify(&p).is_empty(), "{:?}", bench_ir::verify(&p));
    p
}

/// `boost`'s literal (10) made `1000`: its build-time value changes, and every span after it moves
/// two bytes.
fn edited() -> String {
    let s = SRC.replace("param(10, in: 0...100)", "param(1000, in: 0...10000)");
    assert_ne!(s, SRC);
    s
}

const THROUGH_TABLE: &[&str] = &["top", "topf", "held", "local", "hold", "read", "listed", "mutated"];

#[test]
fn a_params_literal_edited_leaves_the_shape_and_moves_its_spans() {
    let (a, b) = (
        print_shape(&ir(SRC, THROUGH_TABLE), THROUGH_TABLE),
        print_shape(&ir(&edited(), THROUGH_TABLE), THROUGH_TABLE),
    );
    assert_eq!(a.text, b.text);
    assert_eq!(a.spans.len(), b.spans.len(), "the spans correspond one for one");
    assert!(
        a.spans.len() > 20,
        "the functions' spans are kept aside: {}",
        a.spans.len()
    );
    let moved = a.spans.iter().zip(&b.spans).filter(|(x, y)| x != y).count();
    assert!(moved > 0, "the spans after the literal moved");
    assert!(
        a.spans
            .iter()
            .zip(&b.spans)
            .all(|(x, y)| x.file != y.file || y.range.start >= x.range.start),
        "a span moves later or stays"
    );
    assert!(!a.text.contains("@0:"), "no span in the text");
}

#[test]
fn a_constant_computed_from_the_param_is_in_the_shape() {
    // `start` is `boost.value + 1`, a value fixed at build time: a module of `built` holds it.
    let e = ["built"];
    let (a, b) = (print_shape(&ir(SRC, &e), &e), print_shape(&ir(&edited(), &e), &e));
    assert_ne!(a.text, b.text);
}

#[test]
fn a_change_the_entries_reach_is_in_the_shape_and_one_they_do_not_is_not() {
    let changed = SRC.replace(
        "fn built() -> int { return start }",
        "fn built() -> int { return start + 1 }",
    );
    assert_ne!(changed, SRC);
    let all = ["top", "built"];
    let (a, b) = (ir(SRC, &all), ir(&changed, &all));
    assert_ne!(print_shape(&a, &["built"]).text, print_shape(&b, &["built"]).text);
    assert_eq!(print_shape(&a, &["top"]).text, print_shape(&b, &["top"]).text);
}

#[test]
fn the_entries_named_are_in_the_shape() {
    let p = ir(SRC, THROUGH_TABLE);
    assert_ne!(print_shape(&p, &["top"]).text, print_shape(&p, &["topf"]).text);
    assert_ne!(print_shape(&p, &["top"]).text, print_shape(&p, &["top", "topf"]).text);
}
