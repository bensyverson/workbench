//! A lowered program carried over to an IR program of the same shape (`bench_lir::lower::rebase`):
//! a param's literal edited moves the sites' spans and changes the build-time value, and the
//! carried program is the one a fresh lowering of the edited program makes, byte for byte, unless
//! its code holds the build-time value (`param_immediates`), when it is refused.

use crate::live_params_common::{ENTRIES, SRC, checked};
use bench_lir::lower::{lower_at, rebase};

const BASE: u32 = 4096;

/// `SRC` with references to `boost` held in the image (a constant list of records) and read at
/// a place that can trap (an index), so the program has sites after the literal.
fn source(boost: &str) -> String {
    let src = SRC.replace("param(10, in: 0...100)", &format!("param({boost}, in: 0...10000)"));
    format!(
        "{src}let cfgs: [Cfg] = [Cfg(speed: boost), Cfg(speed: boost, k: 2)]\n\
         fn imaged(i: int) -> int {{ return cfgs[i].speed.value + cfgs[i].k }}\n\
         fn same(i: int) -> bool {{ return cfgs[i] == Cfg(speed: boost) }}\n"
    )
}

fn entries() -> Vec<&'static str> {
    ENTRIES
        .iter()
        .copied()
        .filter(|e| *e != "built")
        .chain(["imaged", "same"])
        .collect()
}

fn ir(src: &str) -> bench_ir::Program {
    let c = checked(src);
    bench_ir::lower(&c, &entries()).unwrap()
}

#[test]
fn a_param_edit_carried_over_is_the_fresh_lowering_of_the_edited_program() {
    let (a, b) = (ir(&source("10")), ir(&source("1000")));
    let (mut carried, mut held) = (0, 0);
    for entry in entries() {
        let e = [entry];
        let (sa, sb) = (bench_ir::print_shape(&a, &e), bench_ir::print_shape(&b, &e));
        assert_eq!(sa.text, sb.text, "{entry}: one shape");
        let (Ok(la), Ok(lb)) = (lower_at(&a, &e, BASE), lower_at(&b, &e, BASE)) else {
            continue;
        };
        assert_ne!(la.params, lb.params, "{entry}: the build-time values differ");
        let got = rebase(&la, &sa.spans, &sb.spans, &b);
        if la.param_immediates {
            assert!(got.is_none(), "{entry}: the code holds the old value");
            held += 1;
            continue;
        }
        let got = got.unwrap_or_else(|| panic!("{entry}: carried over"));
        assert!(got == lb, "{entry}: the carried program is the fresh one");
        if la.sites != lb.sites {
            carried += 1;
        }
    }
    assert!(carried >= 3, "entries whose sites moved were carried over: {carried}");
    assert!(
        held >= 1,
        "a flat constant holding a reference puts its copy in the code: {held}"
    );
}

#[test]
fn a_reference_held_in_the_image_has_its_copy_listed_and_carried() {
    let (a, b) = (ir(&source("10")), ir(&source("1000")));
    let e = ["imaged"];
    let (la, lb) = (lower_at(&a, &e, BASE).unwrap(), lower_at(&b, &e, BASE).unwrap());
    assert!(
        la.param_copies.len() >= 2,
        "both records' copies: {:?}",
        la.param_copies
    );
    assert!(!la.param_immediates);
    assert_ne!(la.data, lb.data, "the copies hold the build-time value");
    let (sa, sb) = (bench_ir::print_shape(&a, &e), bench_ir::print_shape(&b, &e));
    assert_eq!(rebase(&la, &sa.spans, &sb.spans, &b).map(|p| p.data), Some(lb.data));
}

#[test]
fn spans_that_do_not_correspond_are_refused() {
    let a = ir(&source("10"));
    let e = ["imaged"];
    let la = lower_at(&a, &e, BASE).unwrap();
    let s = bench_ir::print_shape(&a, &e).spans;
    assert!(
        rebase(&la, &s, &s, &a).is_some_and(|p| p == la),
        "the same spans carry nothing over"
    );
    assert!(rebase(&la, &s, &s[1..], &a).is_none(), "a shorter list");
    let mut merged = s.clone();
    let i = (1..merged.len()).find(|&i| merged[i] != merged[0]).unwrap();
    merged[i] = merged[0];
    assert!(rebase(&la, &s, &merged, &a).is_none(), "two spans sent to one");
}
